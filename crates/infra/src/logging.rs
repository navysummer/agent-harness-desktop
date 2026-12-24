//! The single place tracing is initialized (architecture.md §3).

use tracing_subscriber::EnvFilter;

/// Initialize stderr JSON-less compact logging. Level comes from
/// `RUST_LOG`, defaulting to `info`.
pub fn init_tracing() {
    let filter = EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new("info"));
    tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .compact()
        .init();
}
