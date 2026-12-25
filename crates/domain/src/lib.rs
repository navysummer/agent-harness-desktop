//! Domain layer: pure types and rules. No I/O of any kind lives here.

pub mod agent_def;
pub mod checkpoint;
pub mod error;
pub mod fs;
pub mod git;
pub mod kernel;
pub mod mcp;
pub mod prompt;
pub mod provider;
pub mod run;

pub use agent_def::{AgentDef, parse_agent_markdown};
pub use checkpoint::{Checkpoint, checkpoint_label};
pub use error::{Error, Result};
pub use fs::FileEntry;
pub use git::{CommitInfo, GitChange};
pub use kernel::{
    FileChangeKind, KernelDetection, KernelEvent, KernelId, KernelState, ModelInfo, SessionSummary,
};
pub use mcp::McpServer;
pub use prompt::PromptTemplate;
pub use provider::{KernelProviders, ProviderProfile};
pub use run::{RunRecord, RunStatus, ToolSpan};
