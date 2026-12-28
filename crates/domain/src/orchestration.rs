//! Multi-kernel parallel session orchestration (P2-13).
//!
//! A *plan* is a set of independent tasks; each task names its own kernel and
//! prompt, so one plan can fan out across several kernels at once. Tasks can
//! request worktree isolation: the service layer then runs the task inside
//! its own `git worktree` on a dedicated branch, so parallel edits never
//! collide in the shared checkout.
//!
//! Everything here is pure: validation, branch naming and status roll-up
//! are unit-tested without touching git or any kernel.

use serde::{Deserialize, Serialize};

use crate::kernel::KernelId;

/// One task of a plan: one prompt, on one kernel.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrchestrationTask {
    /// Stable id inside the plan (`a`, `b`, … or a slug).
    pub id: String,
    /// Short human-readable title.
    pub title: String,
    /// Kernel the task runs on (multi-kernel: tasks may differ).
    pub kernel: KernelId,
    /// Prompt sent to that kernel.
    pub prompt: String,
    /// Run inside a dedicated git worktree (requires a git repo cwd).
    #[serde(default)]
    pub isolate: bool,
}

impl OrchestrationTask {
    pub fn validate(&self) -> Result<(), String> {
        if !is_valid_task_id(&self.id) {
            return Err(format!(
                "task id `{}` must be ascii letters/digits/`-`/`_`",
                self.id
            ));
        }
        if self.title.trim().is_empty() {
            return Err(format!("task `{}` needs a title", self.id));
        }
        if self.kernel.0.trim().is_empty() {
            return Err(format!("task `{}` needs a kernel", self.id));
        }
        if self.prompt.trim().is_empty() {
            return Err(format!("task `{}` needs a prompt", self.id));
        }
        Ok(())
    }
}

/// A named set of parallel tasks sharing one working directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct OrchestrationPlan {
    /// Stable id (slug), unique across plans.
    pub id: String,
    pub name: String,
    /// Project directory the tasks run in (worktrees are created from here).
    pub cwd: std::path::PathBuf,
    pub tasks: Vec<OrchestrationTask>,
    /// Millisecond epoch of creation.
    #[serde(default)]
    pub created_at: u64,
}

/// Lifecycle of one task run.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TaskStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
    /// Stopped before finishing (user abort or plan cancel).
    Aborted,
}

impl TaskStatus {
    /// Short label for the UI (language-neutral fallback).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Pending => "pending",
            Self::Running => "running",
            Self::Succeeded => "succeeded",
            Self::Failed => "failed",
            Self::Aborted => "aborted",
        }
    }

    #[must_use]
    pub fn is_terminal(self) -> bool {
        matches!(self, Self::Succeeded | Self::Failed | Self::Aborted)
    }
}

/// Observable state of one task inside a run.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskRun {
    pub task_id: String,
    pub title: String,
    pub kernel: KernelId,
    pub status: Option<TaskStatus>,
    /// Accumulated assistant text (streamed deltas joined).
    pub output: String,
    /// First error reported by the kernel, if any.
    pub error: String,
    /// Branch the task ran on (worktree isolation only).
    pub branch: String,
    /// Worktree path (worktree isolation only).
    pub worktree: String,
}

impl TaskRun {
    /// Starts as pending with no output.
    #[must_use]
    pub fn pending(task: &OrchestrationTask) -> Self {
        Self {
            task_id: task.id.clone(),
            title: task.title.clone(),
            kernel: task.kernel.clone(),
            status: Some(TaskStatus::Pending),
            output: String::new(),
            error: String::new(),
            branch: String::new(),
            worktree: String::new(),
        }
    }

    #[must_use]
    pub fn status(&self) -> TaskStatus {
        self.status.unwrap_or(TaskStatus::Pending)
    }
}

/// Roll-up of a whole run, derived from the task statuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlanStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
}

/// Roll-up rule: any running task → running; any failure → failed; any
/// pending task → pending; otherwise succeeded.
#[must_use]
pub fn plan_status(tasks: &[TaskRun]) -> PlanStatus {
    if tasks.is_empty() {
        return PlanStatus::Pending;
    }
    let any = |f: fn(TaskStatus) -> bool| tasks.iter().any(|t| f(t.status()));
    if any(|s| s == TaskStatus::Running) {
        return PlanStatus::Running;
    }
    if any(|s| matches!(s, TaskStatus::Failed | TaskStatus::Aborted)) {
        return PlanStatus::Failed;
    }
    if any(|s| s == TaskStatus::Pending) {
        return PlanStatus::Pending;
    }
    PlanStatus::Succeeded
}

/// Task ids are ascii alnum plus `-`/`_` (they become branch/path segments).
#[must_use]
pub fn is_valid_task_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Plan ids follow the same rule as task ids (path/branch safe).
#[must_use]
pub fn is_valid_plan_id(id: &str) -> bool {
    is_valid_task_id(id)
}

/// Derives a unique, branch-safe plan id from a display name.
#[must_use]
pub fn slug_id(name: &str, taken: &[String]) -> String {
    let mut base = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            base.push(ch.to_ascii_lowercase());
        } else if (ch.is_whitespace() || ch == '-' || ch == '_' || ch == '/')
            && !base.ends_with('-')
        {
            base.push('-');
        }
        if base.len() >= 32 {
            break;
        }
    }
    let base = base.trim_matches('-').to_owned();
    let base = if base.is_empty() {
        "plan".to_owned()
    } else {
        base
    };
    if !taken.contains(&base) {
        return base;
    }
    for n in 2.. {
        let candidate = format!("{base}-{n}");
        if !taken.contains(&candidate) {
            return candidate;
        }
    }
    base
}

/// Branch a worktree-isolated task runs on: `ah/<plan>/<task>`.
#[must_use]
pub fn task_branch(plan_id: &str, task_id: &str) -> String {
    format!("ah/{plan_id}/{task_id}")
}

/// Validates a whole plan before it is stored or run.
pub fn validate_plan(plan: &OrchestrationPlan) -> Result<(), String> {
    if !is_valid_plan_id(&plan.id) {
        return Err(format!(
            "plan id `{}` must be ascii letters/digits/`-`/`_`",
            plan.id
        ));
    }
    if plan.name.trim().is_empty() {
        return Err("plan name is required".into());
    }
    if plan.cwd.as_os_str().is_empty() {
        return Err("plan needs a working directory".into());
    }
    if plan.tasks.is_empty() {
        return Err("a plan needs at least one task".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    for task in &plan.tasks {
        task.validate()?;
        if !seen.insert(task.id.as_str()) {
            return Err(format!("duplicate task id `{}`", task.id));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(id: &str, isolate: bool) -> OrchestrationTask {
        OrchestrationTask {
            id: id.into(),
            title: format!("task {id}"),
            kernel: KernelId::new("pi"),
            prompt: "do the thing".into(),
            isolate,
        }
    }

    fn plan(tasks: Vec<OrchestrationTask>) -> OrchestrationPlan {
        OrchestrationPlan {
            id: "demo".into(),
            name: "Demo".into(),
            cwd: std::path::PathBuf::from("/tmp/repo"),
            tasks,
            created_at: 0,
        }
    }

    #[test]
    fn valid_plan_passes() {
        assert!(validate_plan(&plan(vec![task("a", false), task("b", true)])).is_ok());
    }

    #[test]
    fn empty_plan_and_duplicate_ids_are_rejected() {
        assert!(validate_plan(&plan(Vec::new())).is_err());
        assert!(validate_plan(&plan(vec![task("a", false), task("a", true)])).is_err());
    }

    #[test]
    fn path_hostile_task_ids_are_rejected() {
        for bad in ["../x", "a/b", "a b", "", "a.b"] {
            assert!(!is_valid_task_id(bad), "`{bad}` must be rejected");
        }
        assert!(is_valid_task_id("task-1_a"));
    }

    #[test]
    fn slug_ids_are_unique_and_safe() {
        assert_eq!(slug_id("Review PR / fix", &[]), "review-pr-fix");
        assert_eq!(slug_id("Review", &["review".into()]), "review-2");
        assert_eq!(
            slug_id("Review", &["review".into(), "review-2".into()]),
            "review-3"
        );
        assert_eq!(slug_id("///", &[]), "plan");
        assert!(is_valid_plan_id(&slug_id("多内核并行", &[])));
    }

    #[test]
    fn branch_names_are_derived_from_ids() {
        assert_eq!(task_branch("demo", "a"), "ah/demo/a");
    }

    #[test]
    fn plan_status_rolls_up_task_statuses() {
        let mut runs: Vec<TaskRun> = ["a", "b"]
            .iter()
            .map(|id| TaskRun::pending(&task(id, false)))
            .collect();
        assert_eq!(plan_status(&runs), PlanStatus::Pending);
        runs[0].status = Some(TaskStatus::Running);
        assert_eq!(plan_status(&runs), PlanStatus::Running);
        runs[0].status = Some(TaskStatus::Succeeded);
        runs[1].status = Some(TaskStatus::Failed);
        assert_eq!(plan_status(&runs), PlanStatus::Failed);
        runs[1].status = Some(TaskStatus::Succeeded);
        assert_eq!(plan_status(&runs), PlanStatus::Succeeded);
        runs[1].status = Some(TaskStatus::Aborted);
        assert_eq!(plan_status(&runs), PlanStatus::Failed);
    }
}
