//! Application layer: use cases orchestrating ports. No concrete adapter or
//! storage implementation is referenced here — only traits (ports).

pub mod backup_service;
pub mod checkpoint_service;
pub mod file_service;
pub mod git_service;
pub mod kernel_registry;
pub mod kernel_service;
pub mod market_service;
pub mod orchestration_service;
pub mod pet_service;
pub mod prompt_service;
pub mod provider_service;
pub mod remote_host_bridge;
pub mod remote_service;
pub mod run_service;
pub mod theme_service;
pub mod update_service;
pub mod voice_input_service;

pub use backup_service::BackupService;
pub use checkpoint_service::CheckpointService;
pub use file_service::FileService;
pub use git_service::GitService;
pub use kernel_registry::KernelRegistry;
pub use kernel_service::KernelService;
pub use market_service::MarketService;
pub use orchestration_service::{
    FixOutcome, OrchestrationRun, OrchestrationService, OrchestrationSnapshot,
};
pub use pet_service::PetService;
pub use prompt_service::PromptService;
pub use provider_service::ProviderService;
pub use remote_host_bridge::KernelHostBridge;
pub use remote_service::RemoteService;
pub use run_service::RunService;
pub use theme_service::ThemeService;
pub use update_service::{UpdateService, UpdateStatus};
pub use voice_input_service::{VoiceInputService, VoiceSession};
