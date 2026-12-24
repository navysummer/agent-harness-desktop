//! Domain layer: pure types and rules. No I/O of any kind lives here.

pub mod error;
pub mod kernel;
pub mod provider;

pub use error::{Error, Result};
pub use kernel::{FileChangeKind, KernelDetection, KernelEvent, KernelId};
pub use provider::{KernelProviders, ProviderProfile};
