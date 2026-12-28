//! Port: one live kernel session — the control side of an adapter's process.

use ah_domain::{KernelEvent, KernelState, ModelInfo};

/// Errors surfaced by the control side of a session. Transport failures are
/// reported here; agent-level failures arrive as [`KernelEvent::Exited`] and
/// event-stream errors.
#[derive(Debug, thiserror::Error)]
pub enum SessionError {
    #[error("session is closed")]
    Closed,

    #[error("kernel rejected command: {0}")]
    CommandRejected(String),

    #[error("session transport failure: {0}")]
    Transport(String),
}

pub type SessionResult<T> = std::result::Result<T, SessionError>;

/// Control side of one running kernel session.
///
/// Implementations bridge the kernel's wire protocol; all methods are
/// synchronous and non-blocking: they enqueue commands and return
/// immediately. Outcomes arrive as events on the subscribed receiver.
pub trait KernelSession: Send {
    /// Send a user prompt. Acceptance (not completion) is confirmed by the
    /// return value; completion arrives as [`KernelEvent::TurnFinished`].
    fn prompt(&self, message: String) -> SessionResult<()>;

    /// Send a prompt with attached images. Kernels that cannot take images
    /// reject the call instead of silently dropping them.
    fn prompt_with_images(
        &self,
        message: String,
        images: Vec<ah_domain::ImageAttachment>,
    ) -> SessionResult<()> {
        if images.is_empty() {
            return self.prompt(message);
        }
        let _ = message;
        Err(SessionError::Transport(
            "this kernel does not support image input".into(),
        ))
    }

    /// Abort the current operation.
    fn abort(&self) -> SessionResult<()>;

    /// Switch the model inside the running session.
    fn set_model(&self, provider: &str, model_id: &str) -> SessionResult<()>;

    /// Query the live session state. **Blocking** (waits up to a few seconds
    /// for the kernel's response): call from a non-UI thread.
    fn request_state(&self) -> SessionResult<KernelState>;

    /// List the models the kernel currently offers. **Blocking**.
    fn available_models(&self) -> SessionResult<Vec<ModelInfo>>;

    /// Ask the kernel to compact the conversation context (manual
    /// compaction). Fire-and-forget: progress arrives as
    /// [`KernelEvent::CompactionStarted`] / [`KernelEvent::CompactionFinished`].
    fn compact(&self) -> SessionResult<()> {
        Err(SessionError::Transport(
            "this kernel does not support compaction".into(),
        ))
    }

    /// Set the thinking level inside the running session. **Blocking**.
    fn set_thinking_level(&self, level: &str) -> SessionResult<()>;

    /// Start a fresh session in the running process. **Blocking**.
    fn new_session(&self) -> SessionResult<()>;

    /// Receive the event stream. Multiple subscriptions receive all events
    /// (fan-out), enabling a trace recorder to run beside the UI.
    fn subscribe(&self) -> SessionResult<std::sync::mpsc::Receiver<KernelEvent>>;

    /// Request an orderly shutdown (kernel-specific: stdin EOF, SIGTERM, …)
    /// and release resources. Idempotent.
    fn shutdown(&mut self);
}
