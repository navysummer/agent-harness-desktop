//! Domain layer: pure types and rules. No I/O of any kind lives here.

pub mod agent_def;
pub mod capability;
pub mod checkpoint;
pub mod error;
pub mod fs;
pub mod git;
pub mod kernel;
pub mod market;
pub mod mcp;
pub mod pet;
pub mod prompt;
pub mod provider;
pub mod run;
pub mod theme;

pub use agent_def::{AgentDef, parse_agent_markdown};
pub use capability::{KernelCapabilities, capabilities_for};
pub use checkpoint::{Checkpoint, checkpoint_label};
pub use error::{Error, Result};
pub use fs::FileEntry;
pub use git::{CommitInfo, GitChange};
pub use kernel::{
    FileChangeKind, ImageAttachment, KernelDetection, KernelEvent, KernelId, KernelState,
    ModelInfo, ModelSpec, SessionSummary, TranscriptEntry,
};
pub use market::{MarketItem, MarketKind};
pub use mcp::{McpScope, McpServer, ScannedMcp};
pub use pet::{
    PetFrames, PetManifest, PetPack, PetState, PetWindow, is_valid_pet_id, png_size,
    validate_manifest, validate_sheet,
};
pub use prompt::PromptTemplate;
pub use provider::{KernelProviders, ProviderBook, ProviderProfile};
pub use run::{Artifact, RunRecord, RunStatus, ToolSpan};
pub use theme::{
    ThemeAccent, ThemeColors, ThemeFonts, ThemeMode, ThemeModes, ThemeRadius, ThemeSpec,
    is_hex_color, is_valid_pack_id, validate_theme,
};
