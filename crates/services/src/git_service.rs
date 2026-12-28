//! Git use cases over the CLI runner (ADR-0004).

use std::path::Path;
use std::sync::Arc;

use ah_domain::{CommitInfo, GitChange, Result};
use ah_ports::GitRunner;
use tracing::instrument;

pub struct GitService {
    runner: Arc<dyn GitRunner>,
}

impl GitService {
    #[must_use]
    pub fn new(runner: Arc<dyn GitRunner>) -> Self {
        Self { runner }
    }

    /// Name of the checked-out branch.
    pub fn current_branch(&self, repo: &Path) -> Result<String> {
        self.runner.current_branch(repo)
    }

    /// Creates a branch at HEAD and switches to it.
    pub fn create_branch(&self, repo: &Path, name: &str) -> Result<()> {
        self.runner.create_branch(repo, name)
    }

    /// Creates a worktree at `path` on a new branch `branch` (task isolation).
    pub fn worktree_add(&self, repo: &Path, path: &Path, branch: &str) -> Result<()> {
        self.runner.worktree_add(repo, path, branch)
    }

    /// Removes a worktree created by [`Self::worktree_add`].
    pub fn worktree_remove(&self, repo: &Path, path: &Path) -> Result<()> {
        self.runner.worktree_remove(repo, path)
    }

    /// Lists the worktree paths attached to `repo`.
    pub fn worktree_list(&self, repo: &Path) -> Result<Vec<std::path::PathBuf>> {
        self.runner.worktree_list(repo)
    }

    /// Merges `branch` into the checked-out branch (conflicts are reported,
    /// the repository is restored).
    pub fn merge_branch(
        &self,
        repo: &Path,
        branch: &str,
        message: &str,
    ) -> Result<ah_domain::MergeOutcome> {
        self.runner.merge_branch(repo, branch, message)
    }

    #[must_use]
    pub fn is_repo(&self, repo: &Path) -> bool {
        self.runner.is_repo(repo)
    }

    #[instrument(skip(self), name = "gitsvc.status")]
    pub fn status(&self, repo: &Path) -> Result<Vec<GitChange>> {
        self.runner.status(repo)
    }

    #[instrument(skip(self), name = "gitsvc.diff")]
    pub fn diff(&self, repo: &Path, path: Option<&str>) -> Result<String> {
        self.runner.diff(repo, path)
    }

    #[instrument(skip(self), name = "gitsvc.log")]
    pub fn log(&self, repo: &Path, limit: usize) -> Result<Vec<CommitInfo>> {
        self.runner.log(repo, limit)
    }

    #[instrument(skip(self), name = "gitsvc.stage")]
    pub fn stage(&self, repo: &Path, paths: &[&str]) -> Result<()> {
        self.runner.stage(repo, paths)
    }

    #[instrument(skip(self, message), name = "gitsvc.commit")]
    pub fn commit(&self, repo: &Path, message: &str) -> Result<String> {
        self.runner.commit(repo, message)
    }
}
