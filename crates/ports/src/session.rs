//! Port: one live kernel session — the control side of an adapter's process.

use ah_domain::KernelEvent;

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

    /// Abort the current operation.
    fn abort(&self) -> SessionResult<()>;

    /// Switch the model inside the running session.
    fn set_model(&self, provider: &str, model_id: &str) -> SessionResult<()>;

    /// Receive the event stream. Multiple subscriptions receive all events
    /// (fan-out), enabling a trace recorder to run beside the UI.
    fn subscribe(&self) -> SessionResult<std::sync::mpsc::Receiver<KernelEvent>>;

    /// Request an orderly shutdown (kernel-specific: stdin EOF, SIGTERM, …)
    /// and release resources. Idempotent.
    fn shutdown(&mut self);
}
