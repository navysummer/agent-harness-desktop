//! Ports layer: traits only, no implementations.
//!
//! Implementations live in `ah-infra` (generic stores) and per-kernel adapter
//! crates (`ah-kernel-pi`, …). The application layer depends on these traits,
//! never on concrete implementations.

pub mod adapter;
pub mod checkpoints;
pub mod fs;
pub mod git;
pub mod probe;
pub mod pet;
pub mod prompts;
pub mod run;
pub mod session;
pub mod theme;
pub mod settings;
pub mod store;

pub use adapter::{KernelAdapter, SessionOptions};
pub use checkpoints::CheckpointStore;
pub use fs::{FileStore, MAX_TEXT_BYTES, read_error};
pub use git::GitRunner;
pub use probe::{ProbeOutcome, ProviderProbe};
pub use pet::PetStore;
pub use prompts::PromptStore;
pub use run::RunJournal;
pub use session::{KernelSession, SessionError, SessionResult};
pub use settings::UiSettingsStore;
pub use theme::ThemeStore;
pub use store::{ConfigStore, SecretStore};
