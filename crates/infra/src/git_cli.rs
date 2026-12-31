//! [`ah_ports::GitRunner`] backed by the `git` CLI (ADR-0004: no libgit2 C
//! dependency, keeps arm32 cross builds clean).

use std::path::Path;
use std::process::Command;

use ah_domain::{CommitInfo, Error, GitChange, Result};
use ah_ports::GitRunner;
use tracing::instrument;

/// Formats an ISO-8601 author date (`2026-12-30T…`) as `YY/MM/DD`, matching
/// the pi-harness commit-graph date column.
fn format_short_date(iso: &str) -> String {
    let date_part = iso.split('T').next().unwrap_or(iso);
    let mut it = date_part.split('-');
    let y = it.next().unwrap_or("");
    let m = it.next().unwrap_or("");
    let d = it.next().unwrap_or("");
    let yy = y.get(2..).unwrap_or(y);
    format!("{yy}/{m}/{d}")
}

pub struct GitCli;

impl GitCli {
    #[must_use]
    pub fn new() -> Self {
        Self
    }

    fn run(repo: &Path, args: &[&str]) -> Result<String> {
        let output = Command::new("git")
            .args(args)
            .current_dir(repo)
            .output()
            .map_err(|e| Error::Storage(format!("running git: {e}")))?;
        if !output.status.success() {
            let stderr = String::from_utf8_lossy(&output.stderr);
            return Err(Error::Storage(format!(
                "git {}: {}",
                args.first().unwrap_or(&""),
                stderr.trim()
            )));
        }
        Ok(String::from_utf8_lossy(&output.stdout).into_owned())
    }
}

impl Default for GitCli {
    fn default() -> Self {
        Self::new()
    }
}

impl GitRunner for GitCli {
    #[instrument(skip(self), name = "git.status")]
    fn status(&self, repo: &Path) -> Result<Vec<GitChange>> {
        let out = Self::run(repo, &["status", "--porcelain", "-z"])?;
        let mut changes = Vec::new();
        for record in out.split('\0').filter(|r| !r.is_empty()) {
            if record.len() < 4 {
                continue;
            }
            changes.push(GitChange {
                status: record[..2].to_owned(),
                path: record[3..].to_owned(),
            });
        }
        Ok(changes)
    }

    #[instrument(skip(self), name = "git.diff")]
    fn diff(&self, repo: &Path, path: Option<&str>) -> Result<String> {
        let mut args = vec!["diff", "HEAD", "--"];
        if let Some(p) = path {
            args.push(p);
        }
        Self::run(repo, &args)
    }

    #[instrument(skip(self), name = "git.log")]
    fn log(&self, repo: &Path, limit: usize) -> Result<Vec<CommitInfo>> {
        let limit = limit.to_string();
        // Mirrors pi-harness git-service log format: hash | parents | author
        // | email | iso-date | decorations | subject, records split by \x1e.
        let out = Self::run(
            repo,
            &[
                "log",
                "--all",
                "--topo-order",
                "--decorate=short",
                "--max-count",
                &limit,
                "--format=%H%x1f%P%x1f%an%x1f%ae%x1f%aI%x1f%D%x1f%s%x1e",
            ],
        )?;
        Ok(out
            .split('\u{1e}')
            .map(str::trim)
            .filter(|r| !r.is_empty())
            .filter_map(|record| {
                let mut parts = record.split('\u{1f}');
                let hash = parts.next()?;
                if hash.is_empty() {
                    return None;
                }
                let parents = parts.next().unwrap_or_default();
                let author = parts.next().unwrap_or_default();
                let _email = parts.next().unwrap_or_default();
                let iso_date = parts.next().unwrap_or_default();
                let refs = parts.next().unwrap_or_default();
                let summary = parts.next().unwrap_or_default();
                Some(CommitInfo {
                    hash: hash.to_owned(),
                    summary: summary.to_owned(),
                    author: author.to_owned(),
                    date: format_short_date(iso_date),
                    parents: parents.split(' ').filter(|p| !p.is_empty()).map(str::to_owned).collect(),
                    refs: refs.split(',').map(str::trim).filter(|r| !r.is_empty()).map(str::to_owned).collect(),
                })
            })
            .collect())
    }

    #[instrument(skip(self), name = "git.stage")]
    fn stage(&self, repo: &Path, paths: &[&str]) -> Result<()> {
        let mut args = vec!["add", "--"];
        args.extend_from_slice(paths);
        Self::run(repo, &args).map(|_| ())
    }

    #[instrument(skip(self, message), name = "git.commit")]
    fn commit(&self, repo: &Path, message: &str) -> Result<String> {
        let out = Self::run(repo, &["commit", "-m", message])?;
        let hash = out
            .lines()
            .find_map(|l| l.strip_prefix("["))
            .and_then(|l| l.split(']').next())
            .and_then(|l| l.split(' ').next_back())
            .unwrap_or_default()
            .to_owned();
        Ok(hash)
    }

    fn current_branch(&self, repo: &Path) -> Result<String> {
        let out = Self::run(repo, &["rev-parse", "--abbrev-ref", "HEAD"])?;
        Ok(out.trim().to_owned())
    }

    fn create_branch(&self, repo: &Path, name: &str) -> Result<()> {
        let name = name.trim();
        if name.is_empty() || name.contains(char::is_whitespace) || name.starts_with('-') {
            return Err(ah_domain::Error::Storage(format!(
                "invalid branch name `{name}`"
            )));
        }
        Self::run(repo, &["checkout", "-b", name]).map(|_| ())
    }

    fn is_repo(&self, repo: &Path) -> bool {
        repo.join(".git").exists()
    }

    fn worktree_add(&self, repo: &Path, path: &Path, branch: &str) -> Result<()> {
        let branch = branch.trim();
        if branch.is_empty() || branch.contains(char::is_whitespace) || branch.starts_with('-') {
            return Err(ah_domain::Error::Storage(format!(
                "invalid worktree branch `{branch}`"
            )));
        }
        let target = path.to_string_lossy().into_owned();
        if target.trim().is_empty() {
            return Err(ah_domain::Error::Storage(
                "worktree path is required".into(),
            ));
        }
        // A re-run of the same task reuses its branch when it already exists
        // (created at HEAD the first time), so the add never fails on a
        // leftover branch from an earlier run.
        let branch_ref = format!("refs/heads/{branch}");
        let branch_exists =
            Self::run(repo, &["rev-parse", "--verify", "--quiet", &branch_ref]).is_ok();
        if branch_exists {
            Self::run(repo, &["worktree", "add", &target, branch]).map(|_| ())
        } else {
            Self::run(repo, &["worktree", "add", "-b", branch, &target]).map(|_| ())
        }
    }

    fn worktree_remove(&self, repo: &Path, path: &Path) -> Result<()> {
        let target = path.to_string_lossy().into_owned();
        Self::run(repo, &["worktree", "remove", "--force", &target]).map(|_| ())
    }

    fn merge_branch(
        &self,
        repo: &Path,
        branch: &str,
        message: &str,
    ) -> Result<ah_domain::MergeOutcome> {
        let branch = branch.trim();
        if branch.is_empty() || branch.contains(char::is_whitespace) || branch.starts_with('-') {
            return Err(ah_domain::Error::Storage(format!(
                "invalid branch name `{branch}`"
            )));
        }
        let output = Command::new("git")
            .args(["merge", "--no-ff", "-m", message, branch])
            .current_dir(repo)
            .output()
            .map_err(|e| Error::Storage(format!("running git: {e}")))?;
        let mut text = String::from_utf8_lossy(&output.stdout).into_owned();
        text.push_str(&String::from_utf8_lossy(&output.stderr));
        if output.status.success() {
            return Ok(ah_domain::classify_merge(branch, true, &text, Vec::new()));
        }
        // Conflict: list the unmerged paths, then put the worktree back the
        // way it was so the caller (and the user) is not left mid-merge.
        let conflicted = Self::run(repo, &["diff", "--name-only", "--diff-filter=U"]).map_or_else(
            |_| Vec::new(),
            |out| {
                out.lines()
                    .map(str::trim)
                    .filter(|line| !line.is_empty())
                    .map(str::to_owned)
                    .collect::<Vec<_>>()
            },
        );
        let _ = Self::run(repo, &["merge", "--abort"]);
        Ok(ah_domain::classify_merge(branch, false, &text, conflicted))
    }

    fn worktree_list(&self, repo: &Path) -> Result<Vec<std::path::PathBuf>> {
        let out = Self::run(repo, &["worktree", "list", "--porcelain"])?;
        Ok(out
            .lines()
            .filter_map(|line| line.strip_prefix("worktree "))
            .map(std::path::PathBuf::from)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn branch_names_are_validated_before_running_git() {
        let git = GitCli::new();
        let repo = Path::new(".");
        for bad in ["", "  ", "feat branch", "-b", "--force"] {
            assert!(
                git.create_branch(repo, bad).is_err(),
                "`{bad}` must be rejected without touching git"
            );
        }
    }

    #[test]
    fn worktree_arguments_are_validated_before_running_git() {
        let git = GitCli::new();
        let repo = Path::new(".");
        let path = Path::new("/tmp/ah-wt-check");
        for bad in ["", "  ", "ah/demo a", "-b", "--orphan"] {
            assert!(
                git.worktree_add(repo, path, bad).is_err(),
                "`{bad}` must be rejected without touching git"
            );
        }
        assert!(git.worktree_add(repo, Path::new(""), "ah/demo/a").is_err());
    }
}
