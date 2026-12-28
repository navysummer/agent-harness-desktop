//! Domain error type, shared as the base vocabulary across layers.

/// Errors produced by domain rules themselves; every other layer defines its
/// own error enum and maps into UI-presentable messages at the app layer.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("kernel `{0}` is not registered")]
    UnknownKernel(String),

    #[error("provider profile `{0}` does not exist for kernel `{1}`")]
    UnknownProvider(String, String),

    #[error("invalid profile: {0}")]
    InvalidProfile(String),

    #[error("invalid orchestration plan: {0}")]
    InvalidPlan(String),

    #[error("storage error: {0}")]
    Storage(String),
}

pub type Result<T> = std::result::Result<T, Error>;
