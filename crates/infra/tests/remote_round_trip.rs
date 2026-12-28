//! End-to-end tests of the remote-host protocol: the real HTTP client
//! (`ah_infra::HttpRemoteClient`) talking to the real in-repo server
//! (`ah_remote_server`) over a loopback socket.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use ah_domain::{KernelId, Result, SessionSummary};
use ah_infra::HttpRemoteClient;
use ah_ports::{RemoteClient, RemoteKernelHost};
use ah_remote_server::{RemoteServerHandle, ServerConfig};

const TOKEN: &str = "0123456789abcdef0123456789abcdef";

/// Stand-in for the machine's kernels and files.
struct FakeHost {
    cwd: PathBuf,
}

impl FakeHost {
    /// The server canonicalizes paths, so compare them canonicalized too.
    fn assert_cwd(&self, cwd: &Path) {
        assert_eq!(
            std::fs::canonicalize(cwd).expect("canonical cwd"),
            std::fs::canonicalize(&self.cwd).expect("canonical cwd")
        );
    }
}

impl RemoteKernelHost for FakeHost {
    fn kernels(&self) -> Vec<KernelId> {
        vec![KernelId::new("pi"), KernelId::new("codex")]
    }

    fn sessions(&self, kernel: &KernelId, cwd: &Path) -> Result<Vec<SessionSummary>> {
        assert_eq!(kernel.0, "pi");
        self.assert_cwd(cwd);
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
        self.assert_cwd(cwd);
        Ok((Some("sess-1".into()), format!("echo: {prompt}")))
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
        self.assert_cwd(cwd);
        on_delta("echo: ");
        on_delta(prompt);
        Ok((Some("sess-1".into()), format!("echo: {prompt}")))
    }

    fn list_dir(&self, dir: &Path) -> Result<Vec<ah_domain::FileEntry>> {
        self.assert_cwd(dir);
        let mut entries: Vec<ah_domain::FileEntry> = std::fs::read_dir(dir)
            .map_err(|e| ah_domain::Error::Storage(e.to_string()))?
            .filter_map(std::result::Result::ok)
            .map(|entry| ah_domain::FileEntry {
                name: entry.file_name().to_string_lossy().into_owned(),
                is_dir: entry.path().is_dir(),
                path: entry.path(),
            })
            .collect();
        entries.sort_by(|a, b| b.is_dir.cmp(&a.is_dir).then(a.name.cmp(&b.name)));
        Ok(entries)
    }

    fn read_text(&self, path: &Path) -> Result<String> {
        std::fs::read_to_string(path).map_err(|e| ah_domain::Error::Storage(e.to_string()))
    }

    fn write_text(&self, path: &Path, text: &str) -> Result<u64> {
        std::fs::write(path, text).map_err(|e| ah_domain::Error::Storage(e.to_string()))?;
        Ok(u64::try_from(text.len()).unwrap_or(u64::MAX))
    }

    fn read_bytes(&self, path: &Path, limit: u64) -> Result<Vec<u8>> {
        let meta = std::fs::metadata(path).map_err(|e| ah_domain::Error::Storage(e.to_string()))?;
        if meta.len() > limit {
            return Err(ah_domain::Error::Storage("too large".into()));
        }
        std::fs::read(path).map_err(|e| ah_domain::Error::Storage(e.to_string()))
    }

    fn write_bytes(&self, path: &Path, bytes: &[u8]) -> Result<u64> {
        std::fs::write(path, bytes).map_err(|e| ah_domain::Error::Storage(e.to_string()))?;
        Ok(u64::try_from(bytes.len()).unwrap_or(u64::MAX))
    }
}

/// Creates a real directory (the file routes canonicalize paths, so the
/// files must exist), starts a server on it and returns both.
fn setup(name: &str) -> (PathBuf, RemoteServerHandle) {
    let cwd = std::env::temp_dir().join(format!("ah-remote-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&cwd);
    std::fs::create_dir_all(cwd.join("src")).expect("create test dir");
    std::fs::write(cwd.join("notes.txt"), "hello remote notes\n").expect("write notes");
    let server = ah_remote_server::start(
        &ServerConfig::new(TOKEN).with_bind("127.0.0.1:0"),
        Arc::new(FakeHost { cwd: cwd.clone() }),
    )
    .expect("server starts");
    (cwd, server)
}

#[test]
fn pair_health_sessions_prompt_and_stream() {
    let (cwd, server) = setup("main");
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

    // Streaming without the token is refused.
    assert!(
        client
            .prompt_stream(
                &base,
                "wrong-token-0123456789",
                "pi",
                &cwd_text,
                "streamed",
                &|_| {}
            )
            .is_err()
    );

    // A directory that does not exist is rejected, not silently accepted.
    assert!(
        client
            .prompt(&base, TOKEN, "pi", "/definitely/not/here", "hi")
            .is_err()
    );

    server.shutdown();
    let _ = std::fs::remove_dir_all(&cwd);
}

#[test]
fn file_routes_round_trip_text_and_binary() {
    let (cwd, server) = setup("files");
    let base = server.base_url();
    let cwd_text = cwd.to_string_lossy().into_owned();
    let client = HttpRemoteClient::new(Duration::from_secs(5));

    // Listing: directories first, then files (the host's ordering).
    let entries = client.list_dir(&base, TOKEN, &cwd_text).expect("list dir");
    assert_eq!(entries.len(), 2);
    assert_eq!(entries[0].name, "src");
    assert!(entries[0].is_dir);
    assert_eq!(entries[1].name, "notes.txt");
    assert!(!entries[1].is_dir);
    assert_eq!(entries[1].size, 19);

    // Text read and write.
    let text = client
        .read_file(&base, TOKEN, &format!("{cwd_text}/notes.txt"))
        .expect("read file");
    assert_eq!(text, "hello remote notes\n");
    let target = cwd.join("written.txt");
    let size = client
        .write_file(&base, TOKEN, &target.to_string_lossy(), "hello remote\n")
        .expect("write file");
    assert_eq!(size, 13);
    assert_eq!(
        std::fs::read_to_string(&target).expect("written file"),
        "hello remote\n"
    );

    // Binary transfer: raw bytes (not valid UTF-8) round-trip unchanged.
    let binary: Vec<u8> = vec![0, 159, 146, 150, 255, 10, 13];
    let bin_path = cwd.join("image.bin");
    let written = client
        .write_blob(&base, TOKEN, &bin_path.to_string_lossy(), &binary)
        .expect("write blob");
    assert_eq!(written, binary.len() as u64);
    let downloaded = client
        .read_blob(&base, TOKEN, &bin_path.to_string_lossy())
        .expect("read blob");
    assert_eq!(downloaded, binary);
    // The text route refuses binary content instead of mangling it.
    assert!(
        client
            .read_file(&base, TOKEN, &bin_path.to_string_lossy())
            .is_err()
    );

    // Every file route is token-gated.
    let wrong = "wrong-token-0123456789";
    assert!(client.list_dir(&base, wrong, &cwd_text).is_err());
    assert!(
        client
            .read_file(&base, wrong, &format!("{cwd_text}/notes.txt"))
            .is_err()
    );
    assert!(client.write_file(&base, wrong, &cwd_text, "nope").is_err());
    assert!(
        client
            .read_blob(&base, wrong, &bin_path.to_string_lossy())
            .is_err()
    );

    server.shutdown();
    let _ = std::fs::remove_dir_all(&cwd);
}

#[test]
fn allowed_roots_refuse_paths_outside_them() {
    let allowed = std::env::temp_dir().join(format!("ah-roots-ok-{}", std::process::id()));
    let denied = std::env::temp_dir().join(format!("ah-roots-no-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&allowed);
    let _ = std::fs::remove_dir_all(&denied);
    std::fs::create_dir_all(&allowed).expect("allowed dir");
    std::fs::create_dir_all(&denied).expect("denied dir");
    std::fs::write(allowed.join("ok.txt"), "fine\n").expect("file");
    std::fs::write(denied.join("secret.txt"), "nope\n").expect("file");

    let server = ah_remote_server::start(
        &ServerConfig::new(TOKEN)
            .with_bind("127.0.0.1:0")
            .with_roots(vec![allowed.clone()]),
        Arc::new(FakeHost {
            cwd: allowed.clone(),
        }),
    )
    .expect("server starts");
    let base = server.base_url();
    let client = HttpRemoteClient::new(Duration::from_secs(5));

    // Inside the allowed root: works.
    let entries = client
        .list_dir(&base, TOKEN, &allowed.to_string_lossy())
        .expect("list allowed");
    assert_eq!(entries.len(), 1);

    // Outside it: refused, for listing, reading, writing and downloads.
    let outside = denied.to_string_lossy().into_owned();
    assert!(client.list_dir(&base, TOKEN, &outside).is_err());
    assert!(
        client
            .read_file(&base, TOKEN, &format!("{outside}/secret.txt"))
            .is_err()
    );
    assert!(
        client
            .write_file(&base, TOKEN, &format!("{outside}/new.txt"), "x")
            .is_err()
    );
    assert!(
        client
            .read_blob(&base, TOKEN, &format!("{outside}/secret.txt"))
            .is_err()
    );

    // Kernel sessions are bound by the same roots: starting one outside them
    // is refused, and a session listing needs an explicit cwd.
    assert!(client.prompt(&base, TOKEN, "pi", &outside, "hi").is_err());
    assert!(client.sessions(&base, TOKEN, "pi", Some(&outside)).is_err());
    assert!(client.sessions(&base, TOKEN, "pi", None).is_err());

    server.shutdown();
    let _ = std::fs::remove_dir_all(&allowed);
    let _ = std::fs::remove_dir_all(&denied);
}
