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
pub mod orchestration;
pub mod pet;
pub mod prompt;
pub mod provider;
pub mod remote;
pub mod run;
pub mod theme;
pub mod voice;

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
pub use market::{builtin_skins, MarketItem, MarketKind, SkinScene, SkinTheme, VisualSkin};
pub use mcp::{McpScope, McpServer, ScannedMcp};
pub use orchestration::{
    MergeOutcome, MergeStatus, OrchestrationPlan, OrchestrationTask, PlanRunRecord, PlanStatus,
    ROLE_TEMPLATES, RoleTemplate, TaskRun, TaskStatus, Verdict, classify_merge, dependency_order,
    fix_round_plan, is_valid_plan_id, is_valid_task_id, merge_message, over_budget, plan_cost,
    plan_status, role_template, slug_id, task_branch, task_prompt_with_upstream, team_plan,
    validate_plan, verdict, with_feedback, with_role_prompt,
};
pub use pet::{
    PetFrames, PetManifest, PetPack, PetState, PetWindow, is_valid_pet_id, png_size,
    validate_manifest, validate_sheet,
};
pub use prompt::PromptTemplate;
pub use provider::{KernelProviders, ProviderBook, ProviderProfile};
pub use remote::{
    RemoteEntry, RemoteHealth, RemoteHost, RemoteReply, RemoteSession, host_id, is_valid_host_id,
    normalize_address, parse_roots, path_allowed, path_within_root, validate_token,
};
pub use run::{Artifact, RunRecord, RunStatus, ToolSpan};
pub use theme::{
    ThemeAccent, ThemeColors, ThemeFonts, ThemeMode, ThemeModes, ThemeRadius, ThemeSpec,
    is_hex_color, is_valid_pack_id, validate_theme,
};
pub use voice::{
    VOICE_ADAPTERS, VOICE_PROFILES, VoiceAdapter, VoiceProfile, VoiceSettings, voice_adapter,
    voice_profile,
};
