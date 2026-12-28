//! Ports layer: traits only, no implementations.
//!
//! Implementations live in `ah-infra` (generic stores) and per-kernel adapter
//! crates (`ah-kernel-pi`, …). The application layer depends on these traits,
//! never on concrete implementations.

pub mod adapter;
pub mod backup;
pub mod checkpoints;
pub mod fs;
pub mod git;
pub mod market;
pub mod orchestration;
pub mod pet;
pub mod probe;
pub mod prompts;
pub mod remote;
pub mod run;
pub mod session;
pub mod settings;
pub mod store;
pub mod theme;
pub mod update;
pub mod voice;

pub use adapter::{KernelAdapter, SessionOptions};
pub use backup::BackupStore;
pub use checkpoints::CheckpointStore;
pub use fs::{FileStore, MAX_BLOB_BYTES, MAX_TEXT_BYTES, read_error};
pub use git::GitRunner;
pub use market::MarketStore;
pub use orchestration::{OrchestrationRunStore, OrchestrationStore};
pub use pet::PetStore;
pub use probe::{ProbeOutcome, ProviderProbe};
pub use prompts::PromptStore;
pub use remote::{RemoteClient, RemoteHostStore, RemoteKernelHost};
pub use run::RunJournal;
pub use session::{KernelSession, SessionError, SessionResult};
pub use settings::UiSettingsStore;
pub use store::{ConfigStore, ProviderBookStore, SecretStore};
pub use theme::ThemeStore;
pub use update::{ReleaseInfo, UpdateSource};
pub use voice::{AudioCapture, AudioChunk, CaptureHandle, OnAudio, RealtimeVoice};
