//! Git domain types (status / diff / history via the git CLI, ADR-0004).

/// One changed path from `git status --porcelain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitChange {
    /// Two-char porcelain status, e.g. `M `, `??`, `MM`.
    pub status: String,
    pub path: String,
}

impl GitChange {
    #[must_use]
    pub fn staged(&self) -> bool {
        let mut chars = self.status.chars();
        let first = chars.next().unwrap_or(' ');
        first != ' ' && first != '?'
    }
}

/// One commit from `git log`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitInfo {
    pub hash: String,
    pub summary: String,
    pub author: String,
    pub date: String,
    /// Parent commit hashes (first is the main-line parent), for graph layout.
    pub parents: Vec<String>,
    /// Decoration refs, e.g. `["HEAD -> main", "tag: v0.1.0"]`.
    pub refs: Vec<String>,
}
