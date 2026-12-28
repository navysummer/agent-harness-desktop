//! Kernel identity and the unified event model adapters emit.

use serde::{Deserialize, Serialize};

/// Stable identifier of a kernel, e.g. `pi`, `claude-code`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct KernelId(pub String);

impl KernelId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }
}

impl std::fmt::Display for KernelId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Lifecycle and streaming events a kernel adapter emits to the UI.
///
/// The model covers the *intersection* of supported kernels; per-kernel
/// capabilities outside this set surface only when that kernel is active.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum KernelEvent {
    /// A session started (or was resumed) with the given session id.
    SessionStarted(String),
    /// Incremental assistant text.
    TextDelta(String),
    /// Incremental thinking/reasoning output.
    ThinkingDelta(String),
    /// A tool invocation started.
    ToolCallStarted {
        id: String,
        name: String,
        summary: String,
    },
    /// A tool invocation finished, success or not.
    ToolCallFinished {
        id: String,
        ok: bool,
        output_summary: String,
    },
    /// A file was created/modified/deleted by the agent.
    FileChange { path: String, kind: FileChangeKind },
    /// The kernel started compacting the conversation context.
    CompactionStarted,
    /// Compaction finished (`ok` = false when it was aborted or failed).
    CompactionFinished { ok: bool },
    /// The turn finished (end of one assistant response cycle).
    TurnFinished,
    /// A command was rejected or a stream error occurred; UI-presentable.
    Error { message: String },
    /// Token usage and cost reported at the end of one agent run.
    UsageReported {
        cost_usd: f64,
        total_tokens: u64,
        input_tokens: u64,
        output_tokens: u64,
    },
    /// The kernel process exited or errored.
    Exited { code: Option<i32>, message: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FileChangeKind {
    Created,
    Modified,
    Deleted,
}

/// A persisted session of this kernel (app-facing summary).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionSummary {
    pub id: String,
    pub file: std::path::PathBuf,
    pub started_at: String,
    /// First user message text, truncated; empty when unavailable.
    pub title: String,
}

/// Snapshot of the live session state (RPC `get_state`).
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct KernelState {
    pub session_id: Option<String>,
    pub session_file: Option<String>,
    pub model: Option<String>,
    pub thinking_level: Option<String>,
    pub is_streaming: bool,
}

/// One selectable model of the current kernel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelInfo {
    pub provider: String,
    pub model_id: String,
    pub name: String,
    /// Wire API family reported by the kernel (e.g. `openai-completions`).
    pub api: Option<String>,
    /// The model can stream reasoning/thinking tokens.
    pub reasoning: bool,
    /// The model accepts image input.
    pub vision: bool,
    /// Context window in tokens, when the kernel reports it.
    pub context_window: Option<u64>,
}

/// One message of a persisted session, for the read-only "完整历史" view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TranscriptEntry {
    /// `user` / `assistant` / `tool`.
    pub role: String,
    pub text: String,
}

/// One image attached to a prompt (base64 + MIME type, as the kernels'
/// wire protocols expect).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ImageAttachment {
    /// Base64-encoded image bytes (no data: prefix).
    pub data: String,
    /// e.g. `image/png`, `image/jpeg`.
    pub mime_type: String,
}

/// One editable model entry in a kernel's own config (the model editor).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModelSpec {
    pub provider: String,
    pub id: String,
    pub name: String,
    pub api: Option<String>,
    pub reasoning: bool,
    pub vision: bool,
    pub context_window: Option<u64>,
    pub max_tokens: Option<u64>,
}

impl ModelSpec {
    /// Minimal validation before writing to a kernel config.
    pub fn validate(&self) -> Result<(), String> {
        if self.provider.trim().is_empty() || self.id.trim().is_empty() {
            return Err("provider and model id are required".into());
        }
        if self.id.contains('/') || self.id.contains('\n') {
            return Err("model id must not contain `/` or newlines".into());
        }
        Ok(())
    }
}

/// Result of probing whether a kernel is installed and usable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KernelDetection {
    pub id: KernelId,
    pub installed: bool,
    pub version: Option<String>,
    pub executable: Option<String>,
    /// True when the kernel is known to work well on this platform/arch.
    pub fully_supported: bool,
}

impl KernelDetection {
    pub fn not_installed(id: KernelId) -> Self {
        Self {
            id,
            installed: false,
            version: None,
            executable: None,
            fully_supported: false,
        }
    }
}
