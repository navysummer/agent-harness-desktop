//! Port: git operations through the git CLI (ADR-0004).

use ah_domain::{CommitInfo, GitChange, Result};
use std::path::Path;

pub trait GitRunner: Send + Sync {
    /// `git status --porcelain` entries.
    fn status(&self, repo: &Path) -> Result<Vec<GitChange>>;

    /// Unified diff; `None` paths diff the whole worktree.
    fn diff(&self, repo: &Path, path: Option<&str>) -> Result<String>;

    /// Recent commits, newest first.
    fn log(&self, repo: &Path, limit: usize) -> Result<Vec<CommitInfo>>;

    /// Stages the given paths (`.` for everything).
    fn stage(&self, repo: &Path, paths: &[&str]) -> Result<()>;

    /// Commits staged changes; returns the new short hash.
    fn commit(&self, repo: &Path, message: &str) -> Result<String>;

    /// Name of the checked-out branch ("HEAD" when detached).
    fn current_branch(&self, repo: &Path) -> Result<String> {
        let _ = repo;
        Err(ah_domain::Error::Storage(
            "branch lookup unsupported".into(),
        ))
    }

    /// Creates a branch at HEAD and switches to it.
    fn create_branch(&self, repo: &Path, name: &str) -> Result<()> {
        let _ = (repo, name);
        Err(ah_domain::Error::Storage(
            "branch creation unsupported".into(),
        ))
    }

    /// Creates a worktree at `path` on a new branch `branch` (P2-13 task
    /// isolation). The branch is created at `HEAD` of `repo`.
    fn worktree_add(&self, repo: &Path, path: &Path, branch: &str) -> Result<()> {
        let _ = (repo, path, branch);
        Err(ah_domain::Error::Storage("worktrees unsupported".into()))
    }

    /// Removes a worktree created by [`GitRunner::worktree_add`].
    fn worktree_remove(&self, repo: &Path, path: &Path) -> Result<()> {
        let _ = (repo, path);
        Err(ah_domain::Error::Storage("worktrees unsupported".into()))
    }

    /// Lists the worktree paths attached to `repo`.
    fn worktree_list(&self, repo: &Path) -> Result<Vec<std::path::PathBuf>> {
        let _ = repo;
        Ok(Vec::new())
    }

    /// Merges `branch` into the checked-out branch of `repo` (a merge commit
    /// is created even when a fast-forward would do, so the merge is
    /// recorded). Conflicts are reported as [`ah_domain::MergeStatus::Conflict`]
    /// with the repository restored to its pre-merge state.
    fn merge_branch(
        &self,
        repo: &Path,
        branch: &str,
        message: &str,
    ) -> Result<ah_domain::MergeOutcome> {
        let _ = (repo, branch, message);
        Err(ah_domain::Error::Storage("branch merge unsupported".into()))
    }

    #[must_use]
    fn is_repo(&self, repo: &Path) -> bool;
}
