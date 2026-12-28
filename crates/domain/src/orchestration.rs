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
    /// Role of this task (see [`ROLE_TEMPLATES`]); empty = plain task. The
    /// role's prompt prefix is prepended to the task's prompt.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub role: String,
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
        if !self.role.is_empty() && role_template(&self.role).is_none() {
            let known: Vec<&str> = ROLE_TEMPLATES.iter().map(|role| role.id).collect();
            return Err(format!(
                "task `{}` has unknown role `{}` (known: {})",
                self.id,
                self.role,
                known.join(", ")
            ));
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
    let base = with_role_prompt(&task.prompt, &task.role);
    if upstream.is_empty() {
        return base;
    }
    let mut prompt = String::from("以下是上游任务的结果，供你参考：\n");
    for (title, output) in upstream {
        let _ = write!(prompt, "\n## {title}\n{}\n", output.trim());
    }
    prompt.push_str("\n---\n\n");
    prompt.push_str(&base);
    prompt
}

/// One built-in role of a task (Agent Teams / P2-13): a prompt prefix that
/// tells the kernel what part of the work it owns.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RoleTemplate {
    pub id: &'static str,
    /// Human-readable name shown in the UI.
    pub name: &'static str,
    /// One-line explanation of the role.
    pub hint: &'static str,
    /// Instructions prepended to the task's prompt.
    pub prompt_prefix: &'static str,
}

/// The built-in roles of a team plan.
pub const ROLE_TEMPLATES: &[RoleTemplate] = &[
    RoleTemplate {
        id: "planner",
        name: "规划",
        hint: "把目标拆成可执行的步骤与验收标准",
        prompt_prefix: "You are the planner. Break the goal into a short, ordered list of concrete steps with acceptance criteria. Do not change any files; only produce the plan.",
    },
    RoleTemplate {
        id: "coder",
        name: "实现",
        hint: "按上游拆解完成代码改动",
        prompt_prefix: "You are the implementer. Follow the upstream plan, make the smallest correct change that satisfies it, and report what you changed.",
    },
    RoleTemplate {
        id: "reviewer",
        name: "审查",
        hint: "审查上游改动，指出风险与改进点",
        prompt_prefix: "You are the reviewer. Review the upstream work: correctness, edge cases, security and clarity. List concrete issues with file and line. End your reply with a line `VERDICT: PASS` when the work is acceptable, or `VERDICT: FAIL` when it must be fixed.",
    },
    RoleTemplate {
        id: "tester",
        name: "测试",
        hint: "为上游改动补充并运行测试",
        prompt_prefix: "You are the tester. Add or extend tests for the upstream change, run them, and report the result (pass/fail with output).",
    },
];

/// Looks up a built-in role by id.
#[must_use]
pub fn role_template(id: &str) -> Option<&'static RoleTemplate> {
    ROLE_TEMPLATES.iter().find(|role| role.id == id)
}

/// Prepends the role's prompt prefix (no-op for an empty or unknown role).
#[must_use]
pub fn with_role_prompt(prompt: &str, role: &str) -> String {
    match role_template(role) {
        Some(template) => format!("{}\n\n{prompt}", template.prompt_prefix),
        None => prompt.to_owned(),
    }
}

/// What a reviewer task concluded (`VERDICT: PASS` / `VERDICT: FAIL`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    Pass,
    Fail,
}

/// Reads the reviewer's verdict out of a task output. The last `VERDICT:`
/// line wins, so an early draft verdict cannot override the final one.
#[must_use]
pub fn verdict(output: &str) -> Option<Verdict> {
    let mut found = None;
    for line in output.lines() {
        let line = line.trim();
        let Some(rest) = line
            .strip_prefix("VERDICT:")
            .or_else(|| line.strip_prefix("Verdict:"))
            .or_else(|| line.strip_prefix("verdict:"))
        else {
            continue;
        };
        match rest.trim().to_ascii_uppercase().as_str() {
            "PASS" => found = Some(Verdict::Pass),
            "FAIL" => found = Some(Verdict::Fail),
            _ => {}
        }
    }
    found
}

/// Appends review feedback to an implementer prompt (used by fix rounds).
#[must_use]
pub fn with_feedback(prompt: &str, feedback: &str) -> String {
    format!(
        "{prompt}\n\n以下是审查意见，请据此修复：\n{}",
        feedback.trim()
    )
}

/// Builds the plan of the next fix round: same tasks and dependencies, with
/// the implementer tasks' prompts extended by the review feedback.
#[must_use]
pub fn fix_round_plan(
    plan: &OrchestrationPlan,
    round: u32,
    feedback: &str,
    taken_ids: &[String],
) -> OrchestrationPlan {
    let mut tasks = plan.tasks.clone();
    for task in &mut tasks {
        if task.role == "coder" {
            task.prompt = with_feedback(&task.prompt, feedback);
        }
    }
    OrchestrationPlan {
        id: slug_id(&format!("{}-fix{round}", plan.id), taken_ids),
        name: format!("{}（修复 {round}）", plan.name),
        cwd: plan.cwd.clone(),
        tasks,
        created_at: 0,
        max_cost_usd: plan.max_cost_usd,
        fix_rounds: plan.fix_rounds,
    }
}

/// A named set of parallel tasks sharing one working directory.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Spend ceiling for the whole plan in USD (`0` = no limit). Once the
    /// accumulated cost of the finished tasks exceeds it, remaining tasks are
    /// aborted instead of started.
    #[serde(default)]
    pub max_cost_usd: f64,
    /// How many fix rounds a `VERDICT: FAIL` review may trigger (`0` = off).
    #[serde(default)]
    pub fix_rounds: u32,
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
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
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
    /// Spend reported by the kernel for this task (USD).
    pub cost_usd: f64,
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
            cost_usd: 0.0,
        }
    }

    #[must_use]
    pub fn status(&self) -> TaskStatus {
        self.status.unwrap_or(TaskStatus::Pending)
    }
}

/// One finished orchestration run, as persisted in the run journal so results
/// survive a restart.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlanRunRecord {
    pub plan_id: String,
    pub plan_name: String,
    /// Millisecond epoch when the run finished.
    pub finished_at: u64,
    pub status: PlanStatus,
    pub tasks: Vec<TaskRun>,
}

impl PlanRunRecord {
    /// Total spend of the run (USD).
    #[must_use]
    pub fn cost_usd(&self) -> f64 {
        plan_cost(&self.tasks)
    }
}

/// Roll-up of a whole run, derived from the task statuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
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

/// Total spend of a run (USD).
#[must_use]
pub fn plan_cost(tasks: &[TaskRun]) -> f64 {
    tasks.iter().map(|task| task.cost_usd).sum()
}

/// Whether a run has spent more than `limit` USD (`0` = no limit).
#[must_use]
pub fn over_budget(tasks: &[TaskRun], limit: f64) -> bool {
    limit > 0.0 && plan_cost(tasks) > limit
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

/// Builds a team plan for `goal`: planner → implementer → reviewer + tester,
/// wired as a DAG (reviewer and tester run in parallel after the implementer).
/// The plan is validated; ids are `plan` / `build` / `review` / `test`.
#[must_use]
pub fn team_plan(
    name: &str,
    cwd: std::path::PathBuf,
    goal: &str,
    kernel: &KernelId,
    taken_ids: &[String],
) -> OrchestrationPlan {
    let goal = goal.trim();
    let task =
        |id: &str, title: &str, role: &str, prompt: String, deps: &[&str]| OrchestrationTask {
            id: id.to_owned(),
            title: title.to_owned(),
            kernel: kernel.clone(),
            prompt,
            isolate: false,
            depends_on: deps.iter().map(|dep| (*dep).to_owned()).collect(),
            role: role.to_owned(),
        };
    OrchestrationPlan {
        id: slug_id(name, taken_ids),
        name: name.trim().to_owned(),
        cwd,
        tasks: vec![
            task("plan", "拆解任务", "planner", goal.to_owned(), &[]),
            task(
                "build",
                "实现",
                "coder",
                format!("按上游的拆解实现目标：{goal}"),
                &["plan"],
            ),
            task(
                "review",
                "审查",
                "reviewer",
                format!("审查上游的实现（目标：{goal}）"),
                &["build"],
            ),
            task(
                "test",
                "测试",
                "tester",
                format!("为上游的实现补充并运行测试（目标：{goal}）"),
                &["build"],
            ),
        ],
        created_at: 0,
        max_cost_usd: 0.0,
        fix_rounds: 0,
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
    if !plan.max_cost_usd.is_finite() || plan.max_cost_usd < 0.0 {
        return Err("plan budget must be a non-negative number".into());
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
            role: String::new(),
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
            max_cost_usd: 0.0,
            fix_rounds: 0,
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
    fn roles_prefix_prompts_and_unknown_roles_are_rejected() {
        let mut task = task("a", false);
        assert_eq!(with_role_prompt("hello", ""), "hello");
        assert_eq!(with_role_prompt("hello", "nope"), "hello");
        task.role = "reviewer".into();
        let prompt = task_prompt_with_upstream(&task, &[]);
        assert!(prompt.starts_with("You are the reviewer."));
        assert!(prompt.ends_with("do the thing"));
        // A role on a task with upstreams keeps the upstream context.
        let prompt = task_prompt_with_upstream(&task, &[("p".into(), "PLAN".into())]);
        assert!(prompt.contains("PLAN"));
        assert!(prompt.contains("You are the reviewer."));
        // Unknown role ids are rejected at validation time.
        task.role = "boss".into();
        assert!(validate_plan(&plan(vec![task])).is_err());
        assert_eq!(role_template("planner").map(|r| r.name), Some("规划"));
    }

    #[test]
    fn team_plan_is_a_valid_dag_with_four_roles() {
        let kernel = KernelId::new("pi");
        let plan = team_plan(
            "修复登录",
            std::path::PathBuf::from("/tmp/repo"),
            "修好登录",
            &kernel,
            &[],
        );
        assert!(validate_plan(&plan).is_ok(), "{:?}", validate_plan(&plan));
        let roles: Vec<&str> = plan.tasks.iter().map(|t| t.role.as_str()).collect();
        assert_eq!(roles, vec!["planner", "coder", "reviewer", "tester"]);
        assert_eq!(plan.tasks[0].depends_on, Vec::<String>::new());
        assert_eq!(plan.tasks[1].depends_on, vec!["plan".to_owned()]);
        assert_eq!(plan.tasks[2].depends_on, vec!["build".to_owned()]);
        assert_eq!(plan.tasks[3].depends_on, vec!["build".to_owned()]);
        assert_eq!(dependency_order(&plan).unwrap().len(), 4);
        // A name clash gets a fresh id.
        let second = team_plan(
            "修复登录",
            std::path::PathBuf::from("/tmp/repo"),
            "g",
            &kernel,
            std::slice::from_ref(&plan.id),
        );
        assert_ne!(second.id, plan.id);
    }

    #[test]
    fn verdicts_are_read_from_the_last_verdict_line() {
        assert_eq!(verdict("looks fine"), None);
        assert_eq!(verdict("VERDICT: PASS"), Some(Verdict::Pass));
        assert_eq!(verdict("notes\nverdict: fail\n"), Some(Verdict::Fail));
        // The last line wins.
        assert_eq!(
            verdict("VERDICT: FAIL\n...\nVERDICT: PASS"),
            Some(Verdict::Pass)
        );
        assert_eq!(verdict("VERDICT: maybe"), None);
    }

    #[test]
    fn fix_round_extends_coder_prompts_and_keeps_the_dag() {
        let kernel = KernelId::new("pi");
        let mut plan = team_plan(
            "修复登录",
            std::path::PathBuf::from("/tmp/repo"),
            "修好登录",
            &kernel,
            &[],
        );
        plan.fix_rounds = 2;
        let fixed = fix_round_plan(&plan, 1, "VERDICT: FAIL\n- 缺少测试", &[]);
        assert_ne!(fixed.id, plan.id);
        assert!(fixed.name.contains("修复 1"));
        assert_eq!(fixed.fix_rounds, 2);
        // The implementer got the feedback, the others did not.
        let coder = fixed
            .tasks
            .iter()
            .find(|task| task.role == "coder")
            .expect("coder task");
        assert!(coder.prompt.contains("以下是审查意见"));
        assert!(coder.prompt.contains("缺少测试"));
        let planner = fixed
            .tasks
            .iter()
            .find(|task| task.role == "planner")
            .expect("planner task");
        assert!(!planner.prompt.contains("审查意见"));
        // Dependencies are unchanged.
        assert_eq!(coder.depends_on, vec!["plan".to_owned()]);
        assert!(validate_plan(&fixed).is_ok());
        // A name clash gets a fresh id.
        let second = fix_round_plan(&plan, 1, "again", std::slice::from_ref(&fixed.id));
        assert_ne!(second.id, fixed.id);
    }

    #[test]
    fn budget_helpers_sum_task_costs() {
        let mut runs = vec![
            TaskRun::pending(&task("a", false)),
            TaskRun::pending(&task("b", false)),
        ];
        assert!((plan_cost(&runs) - 0.0).abs() < 1e-9);
        assert!(!over_budget(&runs, 0.0), "0 means no limit");
        runs[0].cost_usd = 0.6;
        runs[1].cost_usd = 0.5;
        assert!((plan_cost(&runs) - 1.1).abs() < 1e-9);
        assert!(over_budget(&runs, 1.0));
        assert!(!over_budget(&runs, 1.5));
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
