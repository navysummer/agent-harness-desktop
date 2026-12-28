//! [`ah_ports::GitRunner`] backed by the `git` CLI (ADR-0004: no libgit2 C
//! dependency, keeps arm32 cross builds clean).

use std::path::Path;
use std::process::Command;

use ah_domain::{CommitInfo, Error, GitChange, Result};
use ah_ports::GitRunner;
use tracing::instrument;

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
        let out = Self::run(
            repo,
            &["log", "--pretty=%h%x1f%s%x1f%an%x1f%cs", "-n", &limit],
        )?;
        Ok(out
            .lines()
            .filter_map(|line| {
                let mut parts = line.split('\u{1f}');
                Some(CommitInfo {
                    hash: parts.next()?.to_owned(),
                    summary: parts.next().unwrap_or_default().to_owned(),
                    author: parts.next().unwrap_or_default().to_owned(),
                    date: parts.next().unwrap_or_default().to_owned(),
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
}
