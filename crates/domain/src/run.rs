//! Run history records (M4): one JSONL line per recorded run.

use serde::{Deserialize, Serialize};

use crate::kernel::FileChangeKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    Ok,
    Failed,
    Interrupted,
}

/// One file the agent touched during a run (artifacts view).
///
/// Journal entries written before kinds were recorded are plain paths; the
/// untagged representation keeps both readable.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Artifact {
    Path(String),
    Entry { path: String, kind: FileChangeKind },
}

impl Artifact {
    #[must_use]
    pub fn path(&self) -> &str {
        match self {
            Self::Path(path) | Self::Entry { path, .. } => path,
        }
    }

    /// Change kind; legacy path-only entries default to `Modified`.
    #[must_use]
    pub fn kind(&self) -> FileChangeKind {
        match self {
            Self::Path(_) => FileChangeKind::Modified,
            Self::Entry { kind, .. } => *kind,
        }
    }
}

/// One tool invocation observed during a run (waterfall source data).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolSpan {
    pub name: String,
    /// Milliseconds after run start when the tool call began.
    pub start_offset_ms: u64,
    /// Wall duration of the call; 0 while still open.
    pub duration_ms: u64,
    pub ok: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunRecord {
    /// Millisecond epoch id; unique enough for a single-machine journal.
    pub id: u64,
    pub started_at: u64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub finished_at: Option<u64>,
    pub kernel: String,
    pub cwd: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub session_file: Option<String>,
    pub status: RunStatus,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
    /// Short human-readable trace: the prompt and the reply excerpt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub trace: Vec<String>,
    /// Actual cost reported by the kernel for this run, if any.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cost_usd: Option<f64>,
    /// Tool call spans for the waterfall view.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_spans: Vec<ToolSpan>,
    /// Files created/modified/deleted during the run (artifacts view).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub artifacts: Vec<Artifact>,
}

impl RunRecord {
    #[must_use]
    pub fn status_label(&self) -> &'static str {
        match self.status {
            RunStatus::Running => "运行中",
            RunStatus::Ok => "完成",
            RunStatus::Failed => "失败",
            RunStatus::Interrupted => "中断",
        }
    }
}
