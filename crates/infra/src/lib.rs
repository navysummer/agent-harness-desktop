//! Infrastructure: implementations of the `ah-ports` traits.

pub mod config_store;
pub mod logging;
pub mod secret_store;

pub use config_store::FsConfigStore;
pub use logging::init_tracing;
pub use secret_store::InMemorySecretStore;

/// Re-export so the composition root can initialize logging through infra
/// without depending on tracing-subscriber directly.
pub use tracing_subscriber::EnvFilter;
