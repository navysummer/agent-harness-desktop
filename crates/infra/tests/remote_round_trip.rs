//! End-to-end test of the remote-host protocol: the real HTTP client
//! (`ah_infra::HttpRemoteClient`) talking to the real in-repo server
//! (`ah_remote_server`) over a loopback socket.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ah_domain::{KernelId, Result, SessionSummary};
use ah_infra::HttpRemoteClient;
use ah_ports::{RemoteClient, RemoteKernelHost};
use ah_remote_server::ServerConfig;

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// Stand-in for the machine's kernels: records what the server asked for.
struct FakeHost {
    cwd: PathBuf,
}

impl RemoteKernelHost for FakeHost {
    fn kernels(&self) -> Vec<KernelId> {
        vec![KernelId::new("pi"), KernelId::new("codex")]
    }

    fn sessions(&self, kernel: &KernelId, cwd: &Path) -> Result<Vec<SessionSummary>> {
        assert_eq!(kernel.0, "pi");
        assert_eq!(cwd, self.cwd);
        Ok(vec![SessionSummary {
            id: "sess-1".into(),
            file: cwd.join("sess-1.jsonl"),
            started_at: "2026-12-28T10:00:00".into(),
            title: "修复登录".into(),
        }])
    }

    fn prompt(
        &self,
        kernel: &KernelId,
        cwd: &Path,
        prompt: &str,
        _timeout: Duration,
    ) -> Result<(Option<String>, String)> {
        assert_eq!(kernel.0, "pi");
        assert_eq!(cwd, self.cwd);
        Ok((Some("sess-1".into()), format!("echo: {prompt}")))
    }

    fn list_dir(&self, dir: &Path) -> Result<Vec<ah_domain::FileEntry>> {
        assert_eq!(dir, self.cwd);
        Ok(vec![
            ah_domain::FileEntry {
                name: "notes.txt".into(),
                path: dir.join("notes.txt"),
                is_dir: false,
            },
            ah_domain::FileEntry {
                name: "src".into(),
                path: dir.join("src"),
                is_dir: true,
            },
        ])
    }

    fn read_text(&self, path: &Path) -> Result<String> {
        Ok(format!("contents of {}", path.display()))
    }

    fn write_text(&self, path: &Path, text: &str) -> Result<u64> {
        std::fs::write(path, text).map_err(|e| ah_domain::Error::Storage(e.to_string()))?;
        Ok(u64::try_from(text.len()).unwrap_or(u64::MAX))
    }

    fn prompt_stream(
        &self,
        kernel: &KernelId,
        cwd: &Path,
        prompt: &str,
        _timeout: Duration,
        on_delta: &(dyn Fn(&str) + Send),
    ) -> Result<(Option<String>, String)> {
        assert_eq!(kernel.0, "pi");
        assert_eq!(cwd, self.cwd);
        on_delta("echo: ");
        on_delta(prompt);
        Ok((Some("sess-1".into()), format!("echo: {prompt}")))
    }
}

#[test]
fn pair_health_sessions_and_prompt_round_trip() {
    let cwd = std::env::temp_dir();
    let server = ah_remote_server::start(
        &ServerConfig::new(TOKEN).with_bind("127.0.0.1:0"),
        Arc::new(FakeHost { cwd: cwd.clone() }),
    )
    .expect("server starts");
    let base = server.base_url();
    let cwd_text = cwd.to_string_lossy().into_owned();
    let client = HttpRemoteClient::new(Duration::from_secs(5));

    // Wrong token: every authenticated route refuses.
    assert!(client.health(&base, "wrong-token-0123456789").is_err());
    assert!(
        client
            .pair(&base, "wrong-token-0123456789", "laptop")
            .is_err()
    );

    // Pairing with the right token returns the machine's host id.
    let host_id = client.pair(&base, TOKEN, "laptop").expect("pair");
    assert_ne!(host_id, "");

    let health = client.health(&base, TOKEN).expect("health");
    assert_eq!(health.kernels, vec!["pi".to_owned(), "codex".to_owned()]);
    assert!(health.platform.contains('/'));

    let sessions = client
        .sessions(&base, TOKEN, "pi", Some(&cwd_text))
        .expect("sessions");
    assert_eq!(sessions.len(), 1);
    assert_eq!(sessions[0].title, "修复登录");

    let reply = client
        .prompt(&base, TOKEN, "pi", &cwd_text, "hello")
        .expect("prompt");
    assert_eq!(reply.session_id, "sess-1");
    assert_eq!(reply.output, "echo: hello");

    // Streaming prompt: deltas arrive incrementally and the final reply
    // carries the same full output.
    let chunks: Arc<std::sync::Mutex<Vec<String>>> = Arc::default();
    let sink = Arc::clone(&chunks);
    let streamed = client
        .prompt_stream(&base, TOKEN, "pi", &cwd_text, "streamed", &move |delta| {
            sink.lock().expect("chunks").push(delta.to_owned());
        })
        .expect("streaming prompt");
    assert_eq!(streamed.session_id, "sess-1");
    assert_eq!(streamed.output, "echo: streamed");
    let chunks = chunks.lock().expect("chunks").clone();
    assert_eq!(chunks, vec!["echo: ".to_owned(), "streamed".to_owned()]);

    // Streaming without the token is refused, and nothing is streamed.
    let refused = client.prompt_stream(
        &base,
        "wrong-token-0123456789",
        "pi",
        &cwd_text,
        "streamed",
        &|_| {},
    );
    assert!(refused.is_err());

    // Remote files: list, read, write (round trip through the server).
    let entries = client.list_dir(&base, TOKEN, &cwd_text).expect("list dir");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].name, "notes.txt");
    assert!(!entries[0].is_dir);
    assert!(entries[1].is_dir);

    let text = client
        .read_file(&base, TOKEN, &format!("{cwd_text}/notes.txt"))
        .expect("read file");
    assert!(text.contains("notes.txt"), "{text}");

    let target = cwd.join("ah-remote-written.txt");
    let size = client
        .write_file(&base, TOKEN, &target.to_string_lossy(), "hello remote\n")
        .expect("write file");
    assert_eq!(size, 13);
    assert_eq!(
        std::fs::read_to_string(&target).expect("written file"),
        "hello remote\n"
    );
    let _ = std::fs::remove_file(&target);

    // File routes are token-gated too.
    assert!(
        client
            .list_dir(&base, "wrong-token-0123456789", &cwd_text)
            .is_err()
    );
    assert!(
        client
            .read_file(&base, "wrong-token-0123456789", &cwd_text)
            .is_err()
    );
    assert!(
        client
            .write_file(&base, "wrong-token-0123456789", &cwd_text, "nope")
            .is_err()
    );

    // A directory that does not exist is rejected, not silently accepted.
    assert!(
        client
            .prompt(&base, TOKEN, "pi", "/definitely/not/here", "hi")
            .is_err()
    );

    server.shutdown();
}
