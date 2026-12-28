//! Multi-kernel parallel session orchestration (P2-13).
//!
//! A *plan* is a set of tasks; each task names its own kernel and prompt, so
//! one plan can fan out across several kernels at once. Tasks can request
//! worktree isolation: the service layer then runs the task inside its own
//! `git worktree` on a dedicated branch, so parallel edits never collide in
//! the shared checkout. A task may also declare upstream tasks
//! ([`OrchestrationTask::depends_on`]): it then waits for them and gets their
//! outputs injected into its prompt (a DAG — cycles are rejected here).
//!
//! Everything here is pure: validation, dependency checks, branch naming and
//! status roll-up are unit-tested without touching git or any kernel.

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
    /// Ids of tasks that must finish before this one starts (DAG edges).
    /// Their outputs are injected into this task's prompt.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub depends_on: Vec<String>,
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
        for dep in &self.depends_on {
            if !is_valid_task_id(dep) {
                return Err(format!(
                    "task `{}` depends on `{dep}`, which is not a valid task id",
                    self.id
                ));
            }
            if dep == &self.id {
                return Err(format!("task `{}` cannot depend on itself", self.id));
            }
        }
        Ok(())
    }
}

/// Returns the dependency graph in a runnable order (upstream first), or the
/// cycle that makes the plan unrunnable. Unknown ids are reported too.
pub fn dependency_order(plan: &OrchestrationPlan) -> Result<Vec<String>, String> {
    let ids: std::collections::BTreeSet<&str> =
        plan.tasks.iter().map(|task| task.id.as_str()).collect();
    for task in &plan.tasks {
        for dep in &task.depends_on {
            if !ids.contains(dep.as_str()) {
                return Err(format!(
                    "task `{}` depends on unknown task `{dep}`",
                    task.id
                ));
            }
        }
    }
    // Kahn's algorithm: repeatedly emit tasks whose upstreams are all emitted.
    let mut remaining: Vec<&OrchestrationTask> = plan.tasks.iter().collect();
    let mut done: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    let mut order: Vec<String> = Vec::with_capacity(plan.tasks.len());
    while !remaining.is_empty() {
        let before = remaining.len();
        remaining.retain(|task| {
            let ready = task
                .depends_on
                .iter()
                .all(|dep| done.contains(dep.as_str()));
            if ready {
                done.insert(task.id.as_str());
                order.push(task.id.clone());
            }
            !ready
        });
        if remaining.len() == before {
            let stuck: Vec<&str> = remaining.iter().map(|task| task.id.as_str()).collect();
            return Err(format!(
                "dependency cycle between tasks: {}",
                stuck.join(", ")
            ));
        }
    }
    Ok(order)
}

/// Builds the prompt a task sends: its own prompt, prefixed with the outputs
/// of its upstream tasks (empty when the task has no dependencies).
#[must_use]
pub fn task_prompt_with_upstream(
    task: &OrchestrationTask,
    upstream: &[(String, String)],
) -> String {
    use std::fmt::Write as _;
    if upstream.is_empty() {
        return task.prompt.clone();
    }
    let mut prompt = String::from("以下是上游任务的结果，供你参考：\n");
    for (title, output) in upstream {
        let _ = write!(prompt, "\n## {title}\n{}\n", output.trim());
    }
    prompt.push_str("\n---\n\n");
    prompt.push_str(&task.prompt);
    prompt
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

/// Outcome of merging one task branch back into the checked-out branch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MergeStatus {
    /// The branch was merged (a merge commit or a fast-forward).
    Merged,
    /// The branch had nothing the target branch lacked.
    UpToDate,
    /// The merge stopped on conflicts; the repository was restored.
    Conflict,
}

impl MergeStatus {
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::Merged => "merged",
            Self::UpToDate => "up-to-date",
            Self::Conflict => "conflict",
        }
    }
}

/// Result of [`merge_task_branch`]: what happened to one task's branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MergeOutcome {
    pub branch: String,
    pub status: MergeStatus,
    /// Paths git reported as conflicted (only for [`MergeStatus::Conflict`]).
    pub files: Vec<String>,
    /// Human-readable detail from git (empty for a clean merge).
    pub detail: String,
}

/// Commit message used when a task branch is merged back.
#[must_use]
pub fn merge_message(plan_id: &str, task_id: &str) -> String {
    format!("orchestrate({plan_id}): merge task {task_id}")
}

/// Interprets a finished merge: `output` is git's combined stdout+stderr,
/// `status_ok` is whether the command succeeded, `conflicted` the paths git
/// left unmerged. Pure so it can be unit-tested.
#[must_use]
pub fn classify_merge(
    branch: &str,
    status_ok: bool,
    output: &str,
    conflicted: Vec<String>,
) -> MergeOutcome {
    let detail = output.trim().to_owned();
    if status_ok {
        // git prints "Already up to date." when the target already contains
        // everything the branch has.
        let up_to_date = detail.to_ascii_lowercase().contains("already up to date");
        return MergeOutcome {
            branch: branch.to_owned(),
            status: if up_to_date {
                MergeStatus::UpToDate
            } else {
                MergeStatus::Merged
            },
            files: Vec::new(),
            detail: String::new(),
        };
    }
    MergeOutcome {
        branch: branch.to_owned(),
        status: MergeStatus::Conflict,
        files: conflicted,
        detail,
    }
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
    // Unknown ids and cycles are rejected before anything is stored or run.
    dependency_order(plan)?;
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
            depends_on: Vec::new(),
        }
    }

    /// A task that waits for the given upstream tasks.
    fn dependent(id: &str, deps: &[&str]) -> OrchestrationTask {
        let mut task = task(id, false);
        task.depends_on = deps.iter().map(|dep| (*dep).to_owned()).collect();
        task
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
    fn dependencies_must_reference_existing_tasks_and_stay_acyclic() {
        // A chain a → b → c is fine and runs upstream-first.
        let chain = plan(vec![
            dependent("c", &["b"]),
            dependent("b", &["a"]),
            task("a", false),
        ]);
        assert!(validate_plan(&chain).is_ok());
        assert_eq!(
            dependency_order(&chain).unwrap(),
            vec!["a".to_owned(), "b".to_owned(), "c".to_owned()]
        );
        // Unknown upstream.
        assert!(validate_plan(&plan(vec![dependent("b", &["nope"])])).is_err());
        // Self dependency.
        assert!(validate_plan(&plan(vec![dependent("a", &["a"])])).is_err());
        // Cycle.
        let cycle = plan(vec![dependent("a", &["b"]), dependent("b", &["a"])]);
        assert!(validate_plan(&cycle).is_err());
        assert!(dependency_order(&cycle).unwrap_err().contains("cycle"));
        // Bad id inside depends_on.
        assert!(validate_plan(&plan(vec![dependent("a", &["../x"])])).is_err());
    }

    #[test]
    fn dependent_tasks_get_upstream_outputs_injected() {
        let mut task = dependent("b", &["a"]);
        task.prompt = "继续".into();
        assert_eq!(task_prompt_with_upstream(&task, &[]), "继续");
        let prompt =
            task_prompt_with_upstream(&task, &[("task a".to_owned(), "done A".to_owned())]);
        assert!(prompt.contains("## task a"));
        assert!(prompt.contains("done A"));
        assert!(prompt.ends_with("继续"));
    }

    #[test]
    fn merge_outcomes_are_classified() {
        let clean = classify_merge(
            "ah/demo/a",
            true,
            "Merge made by the 'ort' strategy.",
            vec![],
        );
        assert_eq!(clean.status, MergeStatus::Merged);
        assert_eq!(clean.files.len(), 0);
        let up_to_date = classify_merge("ah/demo/a", true, "Already up to date.\n", vec![]);
        assert_eq!(up_to_date.status, MergeStatus::UpToDate);
        let conflict = classify_merge(
            "ah/demo/b",
            false,
            "CONFLICT (content): Merge conflict in src/main.rs",
            vec!["src/main.rs".into()],
        );
        assert_eq!(conflict.status, MergeStatus::Conflict);
        assert_eq!(conflict.files, vec!["src/main.rs".to_owned()]);
        assert!(conflict.detail.contains("CONFLICT"));
        assert_eq!(
            merge_message("demo", "a"),
            "orchestrate(demo): merge task a"
        );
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
