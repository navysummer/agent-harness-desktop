//! RPC session: spawns `pi --mode rpc` and bridges the JSONL protocol to the
//! unified event model.
//!
//! Threading model (see architecture.md): the kernel process runs on the
//! injected tokio runtime; the control side is synchronous and non-blocking;
//! events cross to the UI world over `std::sync::mpsc` receivers.

use std::process::Stdio;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use ah_domain::KernelEvent;
use ah_ports::{KernelSession, SessionError, SessionResult};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::process::Command;
use tokio::sync::mpsc;
use tracing::{instrument, warn};

use crate::protocol::{map_event, parse_line};

enum Outbound {
    /// One raw JSONL command line.
    Raw(String),
    /// Close stdin for an orderly shutdown.
    Close,
}

type Subs = Arc<std::sync::Mutex<Vec<mpsc::UnboundedSender<KernelEvent>>>>;
type ChildSlot = Arc<tokio::sync::Mutex<tokio::process::Child>>;

const SHUTDOWN_GRACE: Duration = Duration::from_secs(5);

pub struct RpcSession {
    runtime: tokio::runtime::Handle,
    tx: mpsc::UnboundedSender<Outbound>,
    subs: Subs,
    child: ChildSlot,
    closed: Arc<AtomicBool>,
}

impl RpcSession {
    /// Spawns the kernel process on `runtime`. The adapter calls this from a
    /// non-async context; the returned session is usable from any thread.
    pub(crate) fn spawn(
        runtime: tokio::runtime::Handle,
        executable: &str,
        args: &[String],
        cwd: &std::path::Path,
        extra_env: &[(String, String)],
    ) -> ah_domain::Result<RpcSession> {
        let mut command = build_command(executable, args, cwd, extra_env);
        let mut child = runtime
            .block_on(async { command.spawn() })
            .map_err(|e| ah_domain::Error::Storage(format!("spawning `{executable}`: {e}")))?;
        tracing::info!(pid = child.id(), executable, "kernel process spawned");

        let stdin = child.stdin.take().ok_or_else(|| missing_pipe("stdin"))?;
        let stdout = child.stdout.take().ok_or_else(|| missing_pipe("stdout"))?;
        let stderr = child.stderr.take().ok_or_else(|| missing_pipe("stderr"))?;

        let (tx, rx) = mpsc::unbounded_channel::<Outbound>();
        let (event_tx, event_rx) = mpsc::unbounded_channel::<KernelEvent>();
        let (exit_tx, exit_rx) = mpsc::unbounded_channel::<KernelEvent>();
        let subs: Subs = Arc::new(std::sync::Mutex::new(Vec::new()));
        let child: ChildSlot = Arc::new(tokio::sync::Mutex::new(child));

        spawn_stdin_writer(&runtime, stdin, rx, event_tx.clone());
        spawn_stdout_reader(
            &runtime,
            stdout,
            Arc::clone(&subs),
            Arc::clone(&child),
            event_tx,
            exit_tx,
        );
        spawn_stderr_logger(&runtime, stderr);

        let session = Self {
            runtime,
            tx,
            subs,
            child,
            closed: Arc::new(AtomicBool::new(false)),
        };
        // Reader-side and exit events fan out to whoever subscribes.
        session.fanout(event_rx);
        session.fanout(exit_rx);
        Ok(session)
    }

    /// Bridges one tokio event source into the subscriber list.
    fn fanout(&self, mut rx: mpsc::UnboundedReceiver<KernelEvent>) {
        let subs = Arc::clone(&self.subs);
        self.runtime.spawn(async move {
            while let Some(event) = rx.recv().await {
                broadcast(&subs, &event);
            }
        });
    }

    fn send_line(&self, line: String) -> SessionResult<()> {
        if self.closed.load(Ordering::SeqCst) {
            return Err(SessionError::Closed);
        }
        self.tx
            .send(Outbound::Raw(line))
            .map_err(|_| SessionError::Closed)
    }
}

fn build_command(
    executable: &str,
    args: &[String],
    cwd: &std::path::Path,
    extra_env: &[(String, String)],
) -> Command {
    let mut command = Command::new(executable);
    command
        .args(args)
        .current_dir(cwd)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true);
    for (key, value) in extra_env {
        command.env(key, value);
    }
    command
}

fn missing_pipe(what: &str) -> ah_domain::Error {
    ah_domain::Error::Storage(format!("kernel {what} unavailable"))
}

fn spawn_stdin_writer(
    runtime: &tokio::runtime::Handle,
    mut stdin: tokio::process::ChildStdin,
    mut rx: mpsc::UnboundedReceiver<Outbound>,
    event_tx: mpsc::UnboundedSender<KernelEvent>,
) {
    // Commands are fire-and-forget; failures surface as Error events (the
    // response record carries them).
    runtime.spawn(async move {
        while let Some(outbound) = rx.recv().await {
            match outbound {
                Outbound::Raw(line) => {
                    if let Err(e) = write_line(&mut stdin, &line).await {
                        warn!("kernel stdin write failed: {e}");
                        let _ = event_tx.send(KernelEvent::Error {
                            message: format!("failed to send command: {e}"),
                        });
                    }
                }
                Outbound::Close => break,
            }
        }
        let _ = stdin.shutdown().await;
    });
}

async fn write_line(stdin: &mut tokio::process::ChildStdin, line: &str) -> std::io::Result<()> {
    stdin.write_all(line.as_bytes()).await?;
    stdin.write_all(b"\n").await?;
    stdin.flush().await
}

fn spawn_stdout_reader(
    runtime: &tokio::runtime::Handle,
    stdout: tokio::process::ChildStdout,
    subs: Subs,
    child: ChildSlot,
    fallback: mpsc::UnboundedSender<KernelEvent>,
    exit_tx: mpsc::UnboundedSender<KernelEvent>,
) {
    runtime.spawn(async move {
        let reader = BufReader::new(stdout);
        let mut lines = reader.lines();
        let mut exit_code: Option<i32> = None;
        loop {
            tokio::select! {
                line = lines.next_line() => {
                    match line {
                        Ok(Some(line)) => handle_line(&line, &subs, &fallback),
                        Ok(None) => break,
                        Err(e) => {
                            warn!("kernel stdout read error: {e}");
                            break;
                        }
                    }
                }
                status = wait_child(&child) => {
                    exit_code = status.ok().and_then(|s| s.code());
                    break;
                }
            }
        }
        let _ = exit_tx.send(KernelEvent::Exited {
            code: exit_code,
            message: String::new(),
        });
    });
}

async fn wait_child(child: &ChildSlot) -> std::io::Result<std::process::ExitStatus> {
    let mut guard = child.lock().await;
    guard.wait().await
}

fn spawn_stderr_logger(runtime: &tokio::runtime::Handle, stderr: tokio::process::ChildStderr) {
    // stderr → tracing only (never protocol data, per Pi RPC docs).
    runtime.spawn(async move {
        let reader = BufReader::new(stderr);
        let mut lines = reader.lines();
        while let Ok(Some(line)) = lines.next_line().await {
            tracing::debug!(target: "kernel_stderr", "{line}");
        }
    });
}

fn handle_line(line: &str, subs: &Subs, fallback: &mpsc::UnboundedSender<KernelEvent>) {
    let Some(record) = parse_line(line) else {
        tracing::trace!(target: "kernel_rpc", "skipped record: {line}");
        return;
    };
    match record {
        crate::protocol::RpcRecord::Response {
            command,
            success,
            error,
            ..
        } => {
            if !success {
                let message = error.unwrap_or_else(|| format!("command `{command}` failed"));
                broadcast(subs, &KernelEvent::Error { message });
            }
        }
        crate::protocol::RpcRecord::Session(event) => {
            for event in map_event(&event) {
                if !broadcast(subs, &event) {
                    let _ = fallback.send(event);
                }
            }
        }
    }
}

/// Sends `event` to all live subscribers; returns whether any remains.
fn broadcast(subs: &Subs, event: &KernelEvent) -> bool {
    let mut subs = subs.lock().expect("poisoned subs");
    subs.retain(|tx| tx.send(event.clone()).is_ok());
    !subs.is_empty()
}

impl KernelSession for RpcSession {
    #[instrument(skip(self, message), name = "session.prompt")]
    fn prompt(&self, message: String) -> SessionResult<()> {
        let command = serde_json::json!({
            "id": format!("req-{}", next_request_id()),
            "type": "prompt",
            "message": message,
        });
        self.send_line(command.to_string())
    }

    #[instrument(skip(self), name = "session.abort")]
    fn abort(&self) -> SessionResult<()> {
        self.send_line(r#"{"type":"abort"}"#.to_owned())
    }

    #[instrument(skip(self), name = "session.set_model")]
    fn set_model(&self, provider: &str, model_id: &str) -> SessionResult<()> {
        let command = serde_json::json!({
            "type": "set_model",
            "provider": provider,
            "modelId": model_id,
        });
        self.send_line(command.to_string())
    }

    fn subscribe(&self) -> SessionResult<std::sync::mpsc::Receiver<KernelEvent>> {
        let (tx, mut rx) = mpsc::unbounded_channel::<KernelEvent>();
        self.subs.lock().expect("poisoned subs").push(tx);
        let (std_tx, std_rx) = std::sync::mpsc::channel::<KernelEvent>();
        self.runtime.spawn(async move {
            while let Some(event) = rx.recv().await {
                if std_tx.send(event).is_err() {
                    break; // consumer dropped the receiver
                }
            }
        });
        Ok(std_rx)
    }

    fn shutdown(&mut self) {
        if self.closed.swap(true, Ordering::SeqCst) {
            return;
        }
        let _ = self.tx.send(Outbound::Close);
        let child = Arc::clone(&self.child);
        self.runtime.spawn(async move {
            tokio::time::sleep(SHUTDOWN_GRACE).await;
            let mut guard = child.lock().await;
            if let Ok(Some(_)) = guard.try_wait() {
                return; // exited in time
            }
            tracing::warn!("kernel did not exit within grace period; killing");
            let _ = guard.kill().await;
        });
    }
}

fn next_request_id() -> u64 {
    use std::sync::atomic::AtomicU64;
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    COUNTER.fetch_add(1, Ordering::SeqCst)
}
