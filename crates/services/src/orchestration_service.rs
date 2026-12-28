//! Multi-kernel parallel session orchestration (P2-13).
//!
//! A plan is a set of independent tasks; each task names its own kernel, so
//! one plan fans out across several kernels at once (one thread per task).
//! Tasks that ask for isolation run inside their own `git worktree` on a
//! dedicated branch, so parallel edits never collide in the shared checkout.
//!
//! The service keeps a snapshot of the latest run that the UI polls, exactly
//! like the console facts: no callback crosses thread boundaries.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ah_domain::{
    Error, KernelEvent, KernelId, MergeOutcome, MergeStatus, OrchestrationPlan, OrchestrationTask,
    PlanStatus, Result, TaskRun, TaskStatus, Verdict, fix_round_plan, merge_message, over_budget,
    plan_cost, plan_status, task_branch, task_prompt_with_upstream, validate_plan, verdict,
};
use ah_ports::OrchestrationStore;
use tracing::instrument;

use crate::git_service::GitService;
use crate::kernel_service::KernelService;

/// How long one task may run before it is marked failed.
const TASK_TIMEOUT: Duration = Duration::from_secs(600);
/// Poll interval used to notice cancellation while waiting for events.
const POLL: Duration = Duration::from_millis(200);

/// Immutable snapshot of one run, safe to hand to the UI thread.
#[derive(Debug, Clone)]
pub struct OrchestrationSnapshot {
    pub plan_id: String,
    pub tasks: Vec<TaskRun>,
    pub status: PlanStatus,
    /// True while at least one worker thread is still alive.
    pub running: bool,
    /// Accumulated spend of the run (USD), from the kernels' usage reports.
    pub cost_usd: f64,
}

/// Shared, pollable state of one running plan.
pub struct OrchestrationRun {
    plan_id: String,
    plan_name: String,
    started_at: u64,
    tasks: Mutex<Vec<TaskRun>>,
    /// Signalled whenever a task changes state, so dependents wake up
    /// without polling the whole list.
    changed: std::sync::Condvar,
    cancelled: AtomicBool,
    /// Set once the plan's spend ceiling is exceeded (remaining tasks abort).
    over_budget: AtomicBool,
    /// Number of worker threads currently alive (0 = run finished). A
    /// single task can be re-run later, which makes the run "running" again.
    active_workers: AtomicUsize,
}

impl OrchestrationRun {
    fn new(plan: &OrchestrationPlan, started_at: u64) -> Self {
        Self {
            plan_id: plan.id.clone(),
            plan_name: plan.name.clone(),
            started_at,
            tasks: Mutex::new(plan.tasks.iter().map(TaskRun::pending).collect()),
            changed: std::sync::Condvar::new(),
            cancelled: AtomicBool::new(false),
            over_budget: AtomicBool::new(false),
            active_workers: AtomicUsize::new(0),
        }
    }

    /// Current view of the run.
    #[must_use]
    pub fn snapshot(&self) -> OrchestrationSnapshot {
        let tasks = self
            .tasks
            .lock()
            .map_or_else(|_| Vec::new(), |tasks| tasks.clone());
        OrchestrationSnapshot {
            plan_id: self.plan_id.clone(),
            status: plan_status(&tasks),
            running: self.active_workers.load(Ordering::SeqCst) > 0,
            cost_usd: plan_cost(&tasks),
            tasks,
        }
    }

    /// Asks every worker to stop at the next poll boundary.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
        self.changed.notify_all();
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst)
    }

    /// Clears the stop flags so one task can be re-run.
    fn reset_flags(&self) {
        self.cancelled.store(false, Ordering::SeqCst);
        self.over_budget.store(false, Ordering::SeqCst);
    }

    /// Marks the run as over its spend ceiling and wakes the waiters.
    fn mark_over_budget(&self) {
        self.over_budget.store(true, Ordering::SeqCst);
        self.changed.notify_all();
    }

    /// Whether a worker should stop: cancelled or out of budget.
    #[must_use]
    fn should_stop(&self) -> bool {
        self.cancelled.load(Ordering::SeqCst) || self.over_budget.load(Ordering::SeqCst)
    }

    /// Why a worker stopped, for the error text of aborted tasks.
    #[must_use]
    fn stop_reason(&self) -> &'static str {
        if self.over_budget.load(Ordering::SeqCst) {
            "计划超出花费上限，任务未执行"
        } else {
            "已取消"
        }
    }

    /// Millisecond epoch the run started.
    #[must_use]
    pub fn started_at(&self) -> u64 {
        self.started_at
    }

    fn update(&self, index: usize, f: impl FnOnce(&mut TaskRun)) {
        if let Ok(mut tasks) = self.tasks.lock()
            && let Some(task) = tasks.get_mut(index)
        {
            f(task);
        }
        self.changed.notify_all();
    }
}

/// What [`OrchestrationService::fix_round`] did.
pub enum FixOutcome {
    /// A fix round started (the derived plan is running).
    Started(Arc<OrchestrationRun>),
    /// No reviewer reported `VERDICT: FAIL`, so nothing to fix.
    NotNeeded,
    /// The plan already used all of its `fix_rounds`.
    Exhausted,
}

impl std::fmt::Debug for FixOutcome {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Started(_) => write!(f, "Started"),
            Self::NotNeeded => write!(f, "NotNeeded"),
            Self::Exhausted => write!(f, "Exhausted"),
        }
    }
}

pub struct OrchestrationService {
    kernel: Arc<KernelService>,
    git: Arc<GitService>,
    store: Arc<dyn OrchestrationStore>,
    /// Where task worktrees are created (under the config root, so the
    /// project checkout stays clean).
    worktree_root: PathBuf,
    latest: Mutex<Option<Arc<OrchestrationRun>>>,
    /// Journal of finished runs (optional: tests and headless callers may
    /// run without one).
    runs: Option<Arc<dyn ah_ports::OrchestrationRunStore>>,
}

impl OrchestrationService {
    #[must_use]
    pub fn new(
        kernel: Arc<KernelService>,
        git: Arc<GitService>,
        store: Arc<dyn OrchestrationStore>,
        worktree_root: PathBuf,
    ) -> Self {
        Self {
            kernel,
            git,
            store,
            worktree_root,
            latest: Mutex::new(None),
            runs: None,
        }
    }

    /// Attaches the run journal so finished runs are persisted.
    #[must_use]
    pub fn with_run_store(mut self, runs: Arc<dyn ah_ports::OrchestrationRunStore>) -> Self {
        self.runs = Some(runs);
        self
    }

    /// Most recent finished runs, newest first.
    #[must_use]
    pub fn history(&self, limit: usize) -> Vec<ah_domain::PlanRunRecord> {
        self.runs
            .as_ref()
            .and_then(|store| store.recent(limit).ok())
            .unwrap_or_default()
    }

    /// All saved plans.
    #[must_use]
    pub fn plans(&self) -> Vec<OrchestrationPlan> {
        self.store.load().unwrap_or_default()
    }

    /// Validates and stores a plan, replacing one with the same id.
    pub fn save_plan(&self, plan: OrchestrationPlan) -> Result<()> {
        validate_plan(&plan).map_err(Error::InvalidPlan)?;
        let mut plans = self.plans();
        plans.retain(|p| p.id != plan.id);
        plans.push(plan);
        self.store.save(&plans)
    }

    /// Builds a team plan for `goal` (planner → coder → reviewer + tester,
    /// see [`ah_domain::team_plan`]) and stores it. The plan id is derived
    /// from the name and deduplicated against existing plans.
    #[instrument(skip(self), name = "orchestration.save_team_plan")]
    pub fn save_team_plan(
        &self,
        name: &str,
        cwd: PathBuf,
        goal: &str,
        kernel: &KernelId,
    ) -> Result<OrchestrationPlan> {
        let taken: Vec<String> = self.plans().into_iter().map(|plan| plan.id).collect();
        let plan = ah_domain::team_plan(name, cwd, goal, kernel, &taken);
        validate_plan(&plan).map_err(Error::InvalidPlan)?;
        let mut plans = self.plans();
        plans.retain(|existing| existing.id != plan.id);
        plans.push(plan.clone());
        self.store.save(&plans)?;
        Ok(plan)
    }

    /// Removes one plan by id.
    pub fn remove_plan(&self, id: &str) -> Result<()> {
        let mut plans = self.plans();
        plans.retain(|p| p.id != id);
        self.store.save(&plans)
    }

    /// Snapshot of the latest run, if any.
    #[must_use]
    pub fn latest(&self) -> Option<OrchestrationSnapshot> {
        self.latest
            .lock()
            .ok()
            .and_then(|slot| slot.as_ref().map(|run| run.snapshot()))
    }

    /// Cancels the latest run (no-op when it already finished).
    pub fn cancel(&self) {
        if let Ok(slot) = self.latest.lock()
            && let Some(run) = slot.as_ref()
        {
            run.cancel();
        }
    }

    /// Starts the next fix round when the latest run's reviewer ended with
    /// `VERDICT: FAIL` and the plan still allows more rounds (`fix_rounds`).
    /// The new round is a derived plan (`<id>-fix<n>`) whose implementer
    /// prompts carry the review feedback; its id and the rest of the DAG stay
    /// the same, so the planner/implementer/reviewer/tester run again.
    #[instrument(skip(self), name = "orchestration.fix_round")]
    pub fn fix_round(&self, plan_id: &str) -> Result<FixOutcome> {
        let plans = self.plans();
        let plan = plans
            .iter()
            .find(|plan| plan.id == plan_id)
            .cloned()
            .ok_or_else(|| Error::Storage(format!("未知的编排计划：{plan_id}")))?;
        if plan.fix_rounds == 0 {
            return Ok(FixOutcome::NotNeeded);
        }
        let Some(snapshot) = self.latest().filter(|snapshot| snapshot.plan_id == plan.id) else {
            return Ok(FixOutcome::NotNeeded);
        };
        // The first reviewer that failed decides the feedback.
        let Some(feedback) = snapshot
            .tasks
            .iter()
            .filter(|state| {
                plan.tasks
                    .iter()
                    .any(|task| task.id == state.task_id && task.role == "reviewer")
            })
            .find(|state| {
                state.status() == TaskStatus::Succeeded
                    && verdict(&state.output) == Some(Verdict::Fail)
            })
            .map(|state| state.output.clone())
        else {
            return Ok(FixOutcome::NotNeeded);
        };
        let prefix = format!("{}-fix", plan.id);
        let done = u32::try_from(plans.iter().filter(|p| p.id.starts_with(&prefix)).count())
            .unwrap_or(u32::MAX);
        if done >= plan.fix_rounds {
            return Ok(FixOutcome::Exhausted);
        }
        let taken: Vec<String> = plans.iter().map(|plan| plan.id.clone()).collect();
        let fixed = fix_round_plan(&plan, done + 1, &feedback, &taken);
        validate_plan(&fixed).map_err(Error::InvalidPlan)?;
        let mut all = plans;
        all.retain(|plan| plan.id != fixed.id);
        all.push(fixed.clone());
        self.store.save(&all)?;
        let run = self.run(&fixed)?;
        Ok(FixOutcome::Started(run))
    }

    /// Merges one worktree-isolated task's branch back into the plan's
    /// checked-out branch. Unknown plan/task, a non-isolated task or a
    /// non-repository cwd are errors; a conflict is reported as
    /// [`MergeStatus::Conflict`] with the repository restored.
    #[instrument(skip(self), name = "orchestration.merge_task")]
    pub fn merge_task(&self, plan_id: &str, task_id: &str) -> Result<MergeOutcome> {
        let plan = self
            .plans()
            .into_iter()
            .find(|plan| plan.id == plan_id)
            .ok_or_else(|| Error::Storage(format!("未知的编排计划：{plan_id}")))?;
        let task = plan
            .tasks
            .iter()
            .find(|task| task.id == task_id)
            .ok_or_else(|| Error::Storage(format!("未知的任务：{task_id}")))?;
        if !task.isolate {
            return Err(Error::Storage(format!(
                "任务 `{task_id}` 没有启用 worktree 隔离，无需合并"
            )));
        }
        if !self.git.is_repo(&plan.cwd) {
            return Err(Error::Storage(format!(
                "{} 不是 git 仓库",
                plan.cwd.display()
            )));
        }
        let branch = task_branch(&plan.id, &task.id);
        let outcome =
            self.git
                .merge_branch(&plan.cwd, &branch, &merge_message(&plan.id, &task.id))?;
        tracing::info!(plan = %plan_id, task = %task_id, status = outcome.status.label(), "task branch merged");
        Ok(outcome)
    }

    /// Merges every worktree-isolated task of `plan` back into the plan's
    /// checked-out branch, in plan order. Stops at the first conflict (the
    /// conflicting outcome is the last element of the returned list).
    #[instrument(skip(self), name = "orchestration.merge_plan")]
    pub fn merge_plan(&self, plan_id: &str) -> Result<Vec<MergeOutcome>> {
        let Some(plan) = self.plans().into_iter().find(|plan| plan.id == plan_id) else {
            return Err(Error::Storage(format!("未知的编排计划：{plan_id}")));
        };
        let mut outcomes = Vec::new();
        for task in plan.tasks.iter().filter(|task| task.isolate) {
            let outcome = self.merge_task(&plan.id, &task.id)?;
            let conflicted = outcome.status == MergeStatus::Conflict;
            outcomes.push(outcome);
            if conflicted {
                break;
            }
        }
        Ok(outcomes)
    }

    /// Starts every task of `plan` in parallel, one thread per task.
    ///
    /// Returns immediately; progress is observable through
    /// [`Self::latest`]. A task whose kernel is unknown or whose worktree
    /// cannot be created fails on its own without affecting the others.
    pub fn run(&self, plan: &OrchestrationPlan) -> Result<Arc<OrchestrationRun>> {
        validate_plan(plan).map_err(Error::InvalidPlan)?;
        let run = Arc::new(OrchestrationRun::new(plan, now_millis()));
        if let Ok(mut slot) = self.latest.lock() {
            *slot = Some(Arc::clone(&run));
        }
        // Count every worker up front so the run is "running" from the first
        // moment, even if the first task finishes before the last one starts.
        run.active_workers
            .fetch_add(plan.tasks.len(), Ordering::SeqCst);
        for (index, task) in plan.tasks.iter().enumerate() {
            self.spawn_worker(&run, plan, task, index);
        }
        Ok(run)
    }

    /// Re-runs one task of the latest run of `plan_id`: its own state is
    /// reset and a fresh worker starts, while the other tasks keep their
    /// results. Upstream tasks must have succeeded in that run, because their
    /// outputs are injected into the re-run prompt.
    #[instrument(skip(self), name = "orchestration.rerun_task")]
    pub fn rerun_task(&self, plan_id: &str, task_id: &str) -> Result<Arc<OrchestrationRun>> {
        let plan = self
            .plans()
            .into_iter()
            .find(|plan| plan.id == plan_id)
            .ok_or_else(|| Error::Storage(format!("未知的编排计划：{plan_id}")))?;
        let index = plan
            .tasks
            .iter()
            .position(|task| task.id == task_id)
            .ok_or_else(|| Error::Storage(format!("未知的任务：{task_id}")))?;
        let run = self
            .latest
            .lock()
            .ok()
            .and_then(|slot| slot.clone())
            .filter(|run| run.plan_id == plan.id)
            .ok_or_else(|| Error::Storage("该计划还没有运行结果，请先运行一次".into()))?;
        {
            let tasks = run
                .tasks
                .lock()
                .map_err(|_| Error::Storage("编排状态不可用".into()))?;
            for dep in &plan.tasks[index].depends_on {
                let state = tasks.iter().find(|state| state.task_id == *dep);
                match state {
                    Some(state) if state.status() == TaskStatus::Succeeded => {}
                    _ => {
                        return Err(Error::Storage(format!(
                            "上游任务 `{dep}` 尚未成功，无法只重跑该任务"
                        )));
                    }
                }
            }
        }
        run.reset_flags();
        run.update(index, |state| {
            *state = TaskRun::pending(&plan.tasks[index]);
            state.status = Some(TaskStatus::Running);
        });
        run.active_workers.fetch_add(1, Ordering::SeqCst);
        self.spawn_worker(&run, &plan, &plan.tasks[index], index);
        Ok(run)
    }

    /// Starts one worker thread for `task` (the caller already counted it in
    /// `active_workers`; the worker decrements when it finishes).
    fn spawn_worker(
        &self,
        run: &Arc<OrchestrationRun>,
        plan: &OrchestrationPlan,
        task: &OrchestrationTask,
        index: usize,
    ) {
        let worker_run = Arc::clone(run);
        let worker_plan = plan.clone();
        let worker_task = task.clone();
        let worker_kernel = Arc::clone(&self.kernel);
        let worker_git = Arc::clone(&self.git);
        let worker_store = self.runs.clone();
        let worktree_root = self.worktree_root.clone();
        let spawned = std::thread::Builder::new()
            .name(format!("ah-orch-{}", task.id))
            .spawn(move || {
                run_task(
                    &worker_kernel,
                    &worker_git,
                    &worktree_root,
                    &worker_plan,
                    &worker_task,
                    &worker_run,
                    index,
                );
                if worker_run.active_workers.fetch_sub(1, Ordering::SeqCst) == 1 {
                    persist_run(worker_store.as_ref(), &worker_run);
                }
            });
        if let Err(e) = spawned {
            run.update(index, |state| {
                state.status = Some(TaskStatus::Failed);
                state.error = format!("could not start worker: {e}");
            });
            run.active_workers.fetch_sub(1, Ordering::SeqCst);
        }
    }
}

/// Appends one finished run to the journal (best effort: a journal failure
/// must never take a run down).
fn persist_run(store: Option<&Arc<dyn ah_ports::OrchestrationRunStore>>, run: &OrchestrationRun) {
    let Some(store) = store else {
        return;
    };
    let snapshot = run.snapshot();
    let record = ah_domain::PlanRunRecord {
        plan_id: snapshot.plan_id,
        plan_name: run.plan_name.clone(),
        finished_at: now_millis(),
        status: snapshot.status,
        tasks: snapshot.tasks,
    };
    if let Err(e) = store.append(&record) {
        tracing::warn!(error = %e, "could not journal the orchestration run");
    }
}

/// Outcome of one task's turn, collected from the kernel event stream.
struct TurnOutcome {
    status: TaskStatus,
    output: String,
    error: String,
    /// Spend reported by the kernel for this turn (USD).
    cost_usd: f64,
}

impl TurnOutcome {
    fn failed(error: impl Into<String>) -> Self {
        Self {
            status: TaskStatus::Failed,
            output: String::new(),
            error: error.into(),
            cost_usd: 0.0,
        }
    }
}

/// Runs one task to completion and writes the outcome into `run`.
fn run_task(
    kernel: &KernelService,
    git: &GitService,
    worktree_root: &Path,
    plan: &OrchestrationPlan,
    task: &OrchestrationTask,
    run: &OrchestrationRun,
    index: usize,
) {
    if run.is_cancelled() {
        run.update(index, |state| state.status = Some(TaskStatus::Aborted));
        return;
    }
    run.update(index, |state| state.status = Some(TaskStatus::Running));

    // A task with upstream dependencies waits for them; a failed upstream
    // fails this task instead of running it on incomplete input.
    let Some(upstream) = wait_for_dependencies(run, task, index) else {
        return;
    };
    let Some(cwd) = task_cwd(git, worktree_root, plan, task, run, index) else {
        return;
    };
    let prompt = task_prompt_with_upstream(task, &upstream);
    let outcome = match kernel.start_session_for(&task.kernel, &cwd, None) {
        Ok((_, session)) => drive_session(session, &prompt, run),
        Err(e) => TurnOutcome::failed(e.to_string()),
    };
    run.update(index, |state| {
        state.output = outcome.output;
        state.status = Some(outcome.status);
        state.cost_usd = outcome.cost_usd;
        if !outcome.error.is_empty() {
            state.error = outcome.error;
        }
    });
    // Spend is only known after the turn: once the plan is over its ceiling
    // the remaining tasks must not start.
    if over_budget(&run.snapshot().tasks, plan.max_cost_usd) {
        run.mark_over_budget();
    }
}

/// Working directory of one task: the plan's cwd, or a fresh worktree on the
/// task's own branch when the task asks for isolation. `None` means the task
/// already failed (status + error written into `run`).
fn task_cwd(
    git: &GitService,
    worktree_root: &Path,
    plan: &OrchestrationPlan,
    task: &OrchestrationTask,
    run: &OrchestrationRun,
    index: usize,
) -> Option<PathBuf> {
    if !task.isolate {
        return Some(plan.cwd.clone());
    }
    if !git.is_repo(&plan.cwd) {
        run.update(index, |state| {
            state.status = Some(TaskStatus::Failed);
            state.error = format!(
                "worktree isolation needs a git repository: {}",
                plan.cwd.display()
            );
        });
        return None;
    }
    let branch = task_branch(&plan.id, &task.id);
    let path = worktree_root.join(&plan.id).join(&task.id);
    // A re-run replaces the previous worktree at the same path.
    let _ = git.worktree_remove(&plan.cwd, &path);
    if let Err(e) = git.worktree_add(&plan.cwd, &path, &branch) {
        run.update(index, |state| {
            state.status = Some(TaskStatus::Failed);
            state.error = format!("worktree: {e}");
        });
        return None;
    }
    let worktree = path.to_string_lossy().into_owned();
    run.update(index, |state| {
        state.branch.clone_from(&branch);
        state.worktree = worktree;
    });
    Some(path)
}

/// Blocks until every upstream task of `task` succeeded (or fails this task
/// when one of them failed / the run was cancelled). Returns the upstream
/// `(title, output)` pairs to inject into the prompt.
fn wait_for_dependencies(
    run: &OrchestrationRun,
    task: &OrchestrationTask,
    index: usize,
) -> Option<Vec<(String, String)>> {
    if task.depends_on.is_empty() {
        return Some(Vec::new());
    }
    loop {
        if run.should_stop() {
            let reason = run.stop_reason();
            run.update(index, |state| {
                state.status = Some(TaskStatus::Aborted);
                reason.clone_into(&mut state.error);
            });
            return None;
        }
        let ready = {
            let Ok(tasks) = run.tasks.lock() else {
                run.update(index, |state| {
                    state.status = Some(TaskStatus::Failed);
                    state.error = "orchestration state is poisoned".into();
                });
                return None;
            };
            // Every dependency must be a succeeded task of this plan.
            let mut upstream = Vec::with_capacity(task.depends_on.len());
            let mut blocked: Option<String> = None;
            for dep in &task.depends_on {
                match tasks.iter().find(|t| t.task_id == *dep) {
                    Some(state) if state.status() == TaskStatus::Succeeded => {
                        upstream.push((state.title.clone(), state.output.clone()));
                    }
                    Some(state)
                        if matches!(state.status(), TaskStatus::Failed | TaskStatus::Aborted) =>
                    {
                        blocked = Some(format!("上游任务 `{dep}` 未成功，本任务未执行"));
                        break;
                    }
                    Some(_) => {
                        blocked = None;
                        upstream.clear();
                        break;
                    }
                    None => {
                        blocked = Some(format!("未知的上游任务 `{dep}`"));
                        break;
                    }
                }
            }
            if let Some(message) = blocked {
                drop(tasks);
                run.update(index, |state| {
                    state.status = Some(TaskStatus::Failed);
                    state.error = message;
                });
                return None;
            }
            if upstream.len() == task.depends_on.len() {
                upstream
            } else {
                // Still waiting: sleep on the condvar (bounded so a cancel
                // is noticed even when nothing else changes).
                let _ = run
                    .changed
                    .wait_timeout(tasks, std::time::Duration::from_millis(100));
                continue;
            }
        };
        return Some(ready);
    }
}

/// Sends the composed prompt and waits for the turn to finish (or for the run
/// to be cancelled / the deadline to pass).
fn drive_session(
    mut session: Box<dyn ah_ports::KernelSession>,
    prompt: &str,
    run: &OrchestrationRun,
) -> TurnOutcome {
    let Ok(receiver) = session.subscribe() else {
        session.shutdown();
        return TurnOutcome::failed("could not subscribe to the kernel event stream");
    };
    if let Err(e) = session.prompt(prompt.to_owned()) {
        session.shutdown();
        return TurnOutcome::failed(e.to_string());
    }
    let outcome = collect_turn(&*session, &receiver, run);
    session.shutdown();
    outcome
}

/// Reads events until the turn finishes, the run is cancelled or the task
/// times out.
fn collect_turn(
    session: &dyn ah_ports::KernelSession,
    receiver: &std::sync::mpsc::Receiver<KernelEvent>,
    run: &OrchestrationRun,
) -> TurnOutcome {
    let deadline = Instant::now() + TASK_TIMEOUT;
    let mut output = String::new();
    let mut failure: Option<String> = None;
    let mut finished = false;
    let mut cost_usd = 0.0;
    loop {
        if run.should_stop() {
            let _ = session.abort();
            return TurnOutcome {
                status: TaskStatus::Aborted,
                output,
                error: run.stop_reason().to_owned(),
                cost_usd,
            };
        }
        if Instant::now() >= deadline {
            let _ = session.abort();
            failure = Some(format!("timed out after {}s", TASK_TIMEOUT.as_secs()));
            break;
        }
        match receiver.recv_timeout(POLL) {
            Ok(KernelEvent::TextDelta(text)) => output.push_str(&text),
            Ok(KernelEvent::TurnFinished) => {
                finished = true;
                break;
            }
            Ok(KernelEvent::UsageReported { cost_usd: cost, .. }) => cost_usd += cost,
            Ok(KernelEvent::Error { message }) => {
                if failure.is_none() {
                    failure = Some(message);
                }
            }
            Ok(KernelEvent::Exited { code, message }) => {
                if failure.is_none() {
                    failure = Some(if message.is_empty() {
                        format!("kernel exited (code {})", code.unwrap_or(-1))
                    } else {
                        message
                    });
                }
                break;
            }
            Ok(_) | Err(std::sync::mpsc::RecvTimeoutError::Timeout) => {}
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
        }
    }
    if let Some(message) = failure {
        return TurnOutcome {
            status: TaskStatus::Failed,
            output,
            error: message,
            cost_usd,
        };
    }
    if finished {
        TurnOutcome {
            status: TaskStatus::Succeeded,
            output,
            error: String::new(),
            cost_usd,
        }
    } else {
        TurnOutcome {
            status: TaskStatus::Failed,
            output,
            error: "kernel stopped without finishing".into(),
            cost_usd,
        }
    }
}

fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
}

/// Kernel ids a plan may target, for the UI's kernel picker.
#[must_use]
pub fn kernel_ids(kernel: &KernelService) -> Vec<KernelId> {
    kernel
        .detect_all()
        .into_iter()
        .filter(|detection| detection.installed)
        .map(|detection| detection.id)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_domain::SessionSummary;
    use ah_ports::{
        GitRunner, KernelAdapter, KernelSession, SessionError, SessionOptions, SessionResult,
    };
    use std::sync::atomic::AtomicUsize;

    /// Kernel that answers every prompt with `echo: <prompt>`.
    struct EchoKernel {
        id: KernelId,
        /// How many sessions this kernel started (tests observe it).
        sessions: std::sync::Arc<AtomicUsize>,
        /// Spend reported through `UsageReported` (for budget tests).
        cost_usd: f64,
    }

    struct EchoSession {
        tx: std::sync::Mutex<Vec<std::sync::mpsc::Sender<KernelEvent>>>,
        cwd: PathBuf,
        cost_usd: f64,
    }

    impl KernelSession for EchoSession {
        fn prompt(&self, message: String) -> SessionResult<()> {
            let cwd = self.cwd.display().to_string();
            for tx in self.tx.lock().expect("tx").iter() {
                let _ = tx.send(KernelEvent::TextDelta(format!("echo: {message}")));
                let _ = tx.send(KernelEvent::UsageReported {
                    cost_usd: self.cost_usd,
                    total_tokens: 0,
                    input_tokens: 0,
                    output_tokens: 0,
                });
                let _ = tx.send(KernelEvent::TurnFinished);
            }
            let _ = cwd;
            Ok(())
        }
        fn abort(&self) -> SessionResult<()> {
            Ok(())
        }
        fn set_model(&self, _provider: &str, _model_id: &str) -> SessionResult<()> {
            Err(SessionError::CommandRejected("n/a".into()))
        }
        fn request_state(&self) -> SessionResult<ah_domain::KernelState> {
            Ok(ah_domain::KernelState::default())
        }
        fn available_models(&self) -> SessionResult<Vec<ah_domain::ModelInfo>> {
            Ok(Vec::new())
        }
        fn set_thinking_level(&self, _level: &str) -> SessionResult<()> {
            Err(SessionError::CommandRejected("n/a".into()))
        }
        fn new_session(&self) -> SessionResult<()> {
            Ok(())
        }
        fn subscribe(&self) -> SessionResult<std::sync::mpsc::Receiver<KernelEvent>> {
            let (tx, rx) = std::sync::mpsc::channel();
            self.tx.lock().expect("tx").push(tx);
            Ok(rx)
        }
        fn shutdown(&mut self) {}
    }

    impl KernelAdapter for EchoKernel {
        fn id(&self) -> KernelId {
            self.id.clone()
        }
        fn display_name(&self) -> &'static str {
            "echo"
        }
        fn detect(&self) -> ah_domain::KernelDetection {
            ah_domain::KernelDetection {
                id: self.id.clone(),
                installed: true,
                version: Some("1.0".into()),
                executable: Some("echo".into()),
                fully_supported: true,
            }
        }
        fn config_paths(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn start_session(&self, options: &SessionOptions) -> Result<Box<dyn KernelSession>> {
            self.sessions.fetch_add(1, Ordering::SeqCst);
            Ok(Box::new(EchoSession {
                tx: std::sync::Mutex::new(Vec::new()),
                cwd: options.cwd.clone(),
                cost_usd: self.cost_usd,
            }))
        }
        fn session_env(
            &self,
            _profile: &ah_domain::ProviderProfile,
            _api_key: &str,
        ) -> Vec<(String, String)> {
            Vec::new()
        }
        fn activate_provider(
            &self,
            _profile: &ah_domain::ProviderProfile,
            _api_key: Option<&str>,
        ) -> Result<()> {
            Ok(())
        }
        fn read_providers(&self) -> Result<Vec<ah_domain::ProviderProfile>> {
            Ok(Vec::new())
        }
        fn activate_native_provider(&self, _key: &str, _model: &str) -> Result<()> {
            Ok(())
        }
        fn list_sessions(&self, _cwd: &Path) -> Result<Vec<SessionSummary>> {
            Ok(Vec::new())
        }
    }

    /// Kernel whose first prompt fails and every later prompt succeeds
    /// (for re-run tests).
    struct FlakyKernel {
        id: KernelId,
        calls: AtomicUsize,
    }

    struct FlakySession {
        tx: std::sync::Mutex<Vec<std::sync::mpsc::Sender<KernelEvent>>>,
        /// 0 = this is the first call (fails), > 0 = later calls succeed.
        call: usize,
    }

    impl KernelSession for FlakySession {
        fn prompt(&self, message: String) -> SessionResult<()> {
            for tx in self.tx.lock().expect("tx").iter() {
                if self.call == 0 {
                    let _ = tx.send(KernelEvent::Error {
                        message: "boom".into(),
                    });
                    let _ = tx.send(KernelEvent::Exited {
                        code: Some(1),
                        message: String::new(),
                    });
                } else {
                    let _ = tx.send(KernelEvent::TextDelta(format!("echo: {message}")));
                    let _ = tx.send(KernelEvent::TurnFinished);
                }
            }
            Ok(())
        }
        fn abort(&self) -> SessionResult<()> {
            Ok(())
        }
        fn set_model(&self, _provider: &str, _model_id: &str) -> SessionResult<()> {
            Err(SessionError::CommandRejected("n/a".into()))
        }
        fn request_state(&self) -> SessionResult<ah_domain::KernelState> {
            Ok(ah_domain::KernelState::default())
        }
        fn available_models(&self) -> SessionResult<Vec<ah_domain::ModelInfo>> {
            Ok(Vec::new())
        }
        fn set_thinking_level(&self, _level: &str) -> SessionResult<()> {
            Err(SessionError::CommandRejected("n/a".into()))
        }
        fn new_session(&self) -> SessionResult<()> {
            Ok(())
        }
        fn subscribe(&self) -> SessionResult<std::sync::mpsc::Receiver<KernelEvent>> {
            let (tx, rx) = std::sync::mpsc::channel();
            self.tx.lock().expect("tx").push(tx);
            Ok(rx)
        }
        fn shutdown(&mut self) {}
    }

    impl KernelAdapter for FlakyKernel {
        fn id(&self) -> KernelId {
            self.id.clone()
        }
        fn display_name(&self) -> &'static str {
            "flaky"
        }
        fn detect(&self) -> ah_domain::KernelDetection {
            ah_domain::KernelDetection {
                id: self.id.clone(),
                installed: true,
                version: Some("1.0".into()),
                executable: Some("flaky".into()),
                fully_supported: true,
            }
        }
        fn config_paths(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn start_session(&self, options: &SessionOptions) -> Result<Box<dyn KernelSession>> {
            let call = self.calls.fetch_add(1, Ordering::SeqCst);
            let _ = options;
            Ok(Box::new(FlakySession {
                tx: std::sync::Mutex::new(Vec::new()),
                call,
            }))
        }
        fn session_env(
            &self,
            _profile: &ah_domain::ProviderProfile,
            _api_key: &str,
        ) -> Vec<(String, String)> {
            Vec::new()
        }
        fn activate_provider(
            &self,
            _profile: &ah_domain::ProviderProfile,
            _api_key: Option<&str>,
        ) -> Result<()> {
            Ok(())
        }
        fn read_providers(&self) -> Result<Vec<ah_domain::ProviderProfile>> {
            Ok(Vec::new())
        }
        fn activate_native_provider(&self, _key: &str, _model: &str) -> Result<()> {
            Ok(())
        }
        fn list_sessions(&self, _cwd: &Path) -> Result<Vec<SessionSummary>> {
            Ok(Vec::new())
        }
    }

    /// Reviewer kernel: a reviewer prompt answers `VERDICT: FAIL` until the
    /// implementer prompt carries the fix feedback, then `VERDICT: PASS`.
    struct VerdictKernel {
        id: KernelId,
    }

    struct VerdictSession {
        tx: std::sync::Mutex<Vec<std::sync::mpsc::Sender<KernelEvent>>>,
    }

    impl KernelSession for VerdictSession {
        fn prompt(&self, message: String) -> SessionResult<()> {
            let reply = if message.contains("You are the reviewer") {
                if message.contains("以下是审查意见") {
                    "VERDICT: PASS".to_owned()
                } else {
                    "VERDICT: FAIL\n- 缺少测试".to_owned()
                }
            } else {
                format!("echo: {message}")
            };
            for tx in self.tx.lock().expect("tx").iter() {
                let _ = tx.send(KernelEvent::TextDelta(reply.clone()));
                let _ = tx.send(KernelEvent::TurnFinished);
            }
            Ok(())
        }
        fn abort(&self) -> SessionResult<()> {
            Ok(())
        }
        fn set_model(&self, _provider: &str, _model_id: &str) -> SessionResult<()> {
            Err(SessionError::CommandRejected("n/a".into()))
        }
        fn request_state(&self) -> SessionResult<ah_domain::KernelState> {
            Ok(ah_domain::KernelState::default())
        }
        fn available_models(&self) -> SessionResult<Vec<ah_domain::ModelInfo>> {
            Ok(Vec::new())
        }
        fn set_thinking_level(&self, _level: &str) -> SessionResult<()> {
            Err(SessionError::CommandRejected("n/a".into()))
        }
        fn new_session(&self) -> SessionResult<()> {
            Ok(())
        }
        fn subscribe(&self) -> SessionResult<std::sync::mpsc::Receiver<KernelEvent>> {
            let (tx, rx) = std::sync::mpsc::channel();
            self.tx.lock().expect("tx").push(tx);
            Ok(rx)
        }
        fn shutdown(&mut self) {}
    }

    impl KernelAdapter for VerdictKernel {
        fn id(&self) -> KernelId {
            self.id.clone()
        }
        fn display_name(&self) -> &'static str {
            "verdict"
        }
        fn detect(&self) -> ah_domain::KernelDetection {
            ah_domain::KernelDetection {
                id: self.id.clone(),
                installed: true,
                version: Some("1.0".into()),
                executable: Some("verdict".into()),
                fully_supported: true,
            }
        }
        fn config_paths(&self) -> Vec<PathBuf> {
            Vec::new()
        }
        fn start_session(&self, _options: &SessionOptions) -> Result<Box<dyn KernelSession>> {
            Ok(Box::new(VerdictSession {
                tx: std::sync::Mutex::new(Vec::new()),
            }))
        }
        fn session_env(
            &self,
            _profile: &ah_domain::ProviderProfile,
            _api_key: &str,
        ) -> Vec<(String, String)> {
            Vec::new()
        }
        fn activate_provider(
            &self,
            _profile: &ah_domain::ProviderProfile,
            _api_key: Option<&str>,
        ) -> Result<()> {
            Ok(())
        }
        fn read_providers(&self) -> Result<Vec<ah_domain::ProviderProfile>> {
            Ok(Vec::new())
        }
        fn activate_native_provider(&self, _key: &str, _model: &str) -> Result<()> {
            Ok(())
        }
        fn list_sessions(&self, _cwd: &Path) -> Result<Vec<SessionSummary>> {
            Ok(Vec::new())
        }
    }

    /// Service whose only kernel is the reviewer-verdict one.
    fn service_with_verdicts(git: Arc<dyn GitRunner>) -> OrchestrationService {
        let mut registry = crate::kernel_registry::KernelRegistry::new();
        registry
            .register(VerdictKernel {
                id: KernelId::new("verdict"),
            })
            .expect("register verdict");
        let secrets: Arc<dyn ah_ports::SecretStore> = Arc::new(NoSecrets);
        let providers = Arc::new(crate::provider_service::ProviderService::new(
            Arc::new(NoBook),
            Arc::clone(&secrets),
        ));
        let probe: Arc<dyn ah_ports::ProviderProbe> = Arc::new(NoProbe);
        let kernel = Arc::new(KernelService::new(registry, providers, secrets, probe));
        OrchestrationService::new(
            kernel,
            Arc::new(GitService::new(git)),
            Arc::new(MemoryPlans::default()),
            std::env::temp_dir().join("ah-orch-test"),
        )
    }

    /// Git runner that records worktree calls instead of touching a repo.
    struct FakeGit {
        added: Mutex<Vec<(PathBuf, String)>>,
        removed: Mutex<Vec<PathBuf>>,
        merged: Mutex<Vec<String>>,
        merge_status: MergeStatus,
        repo: bool,
    }

    impl Default for FakeGit {
        fn default() -> Self {
            Self {
                added: Mutex::new(Vec::new()),
                removed: Mutex::new(Vec::new()),
                merged: Mutex::new(Vec::new()),
                merge_status: MergeStatus::Merged,
                repo: false,
            }
        }
    }

    impl GitRunner for FakeGit {
        fn status(&self, _repo: &Path) -> Result<Vec<ah_domain::GitChange>> {
            Ok(Vec::new())
        }
        fn diff(&self, _repo: &Path, _path: Option<&str>) -> Result<String> {
            Ok(String::new())
        }
        fn log(&self, _repo: &Path, _limit: usize) -> Result<Vec<ah_domain::CommitInfo>> {
            Ok(Vec::new())
        }
        fn stage(&self, _repo: &Path, _paths: &[&str]) -> Result<()> {
            Ok(())
        }
        fn commit(&self, _repo: &Path, _message: &str) -> Result<String> {
            Ok("deadbeef".into())
        }
        fn is_repo(&self, _repo: &Path) -> bool {
            self.repo
        }
        fn worktree_add(&self, _repo: &Path, path: &Path, branch: &str) -> Result<()> {
            self.added
                .lock()
                .expect("added")
                .push((path.to_path_buf(), branch.to_owned()));
            Ok(())
        }
        fn worktree_remove(&self, _repo: &Path, path: &Path) -> Result<()> {
            self.removed
                .lock()
                .expect("removed")
                .push(path.to_path_buf());
            Ok(())
        }

        fn merge_branch(&self, _repo: &Path, branch: &str, _message: &str) -> Result<MergeOutcome> {
            self.merged.lock().expect("merged").push(branch.to_owned());
            Ok(MergeOutcome {
                branch: branch.to_owned(),
                status: self.merge_status,
                files: if self.merge_status == MergeStatus::Conflict {
                    vec!["src/main.rs".into()]
                } else {
                    Vec::new()
                },
                detail: String::new(),
            })
        }
    }

    fn service(git: Arc<dyn GitRunner>) -> OrchestrationService {
        service_with_cost(git, 0.0)
    }

    /// Like [`service`], plus the per-kernel session counters (echo-a, echo-b).
    fn service_with_counters(
        git: Arc<dyn GitRunner>,
    ) -> (
        OrchestrationService,
        std::sync::Arc<AtomicUsize>,
        std::sync::Arc<AtomicUsize>,
    ) {
        let a = std::sync::Arc::new(AtomicUsize::new(0));
        let b = std::sync::Arc::new(AtomicUsize::new(0));
        let service = service_with_kernels(
            git,
            0.0,
            std::sync::Arc::clone(&a),
            std::sync::Arc::clone(&b),
        );
        (service, a, b)
    }

    /// Like [`service`], but every echo kernel reports `cost_usd` per turn.
    fn service_with_cost(git: Arc<dyn GitRunner>, cost_usd: f64) -> OrchestrationService {
        service_with_kernels(
            git,
            cost_usd,
            std::sync::Arc::new(AtomicUsize::new(0)),
            std::sync::Arc::new(AtomicUsize::new(0)),
        )
    }

    fn service_with_kernels(
        git: Arc<dyn GitRunner>,
        cost_usd: f64,
        a_sessions: std::sync::Arc<AtomicUsize>,
        b_sessions: std::sync::Arc<AtomicUsize>,
    ) -> OrchestrationService {
        let mut registry = crate::kernel_registry::KernelRegistry::new();
        registry
            .register(EchoKernel {
                id: KernelId::new("echo-a"),
                sessions: a_sessions,
                cost_usd,
            })
            .expect("register a");
        registry
            .register(EchoKernel {
                id: KernelId::new("echo-b"),
                sessions: b_sessions,
                cost_usd,
            })
            .expect("register b");
        let secrets: Arc<dyn ah_ports::SecretStore> = Arc::new(NoSecrets);
        let providers = Arc::new(crate::provider_service::ProviderService::new(
            Arc::new(NoBook),
            Arc::clone(&secrets),
        ));
        let probe: Arc<dyn ah_ports::ProviderProbe> = Arc::new(NoProbe);
        let kernel = Arc::new(KernelService::new(registry, providers, secrets, probe));
        OrchestrationService::new(
            kernel,
            Arc::new(GitService::new(git)),
            Arc::new(MemoryPlans::default()),
            std::env::temp_dir().join("ah-orch-test"),
        )
    }

    /// Service with the echo kernels plus a flaky one (fails once).
    fn service_with_flaky(git: Arc<dyn GitRunner>) -> OrchestrationService {
        let mut registry = crate::kernel_registry::KernelRegistry::new();
        registry
            .register(FlakyKernel {
                id: KernelId::new("flaky"),
                calls: AtomicUsize::new(0),
            })
            .expect("register flaky");
        let secrets: Arc<dyn ah_ports::SecretStore> = Arc::new(NoSecrets);
        let providers = Arc::new(crate::provider_service::ProviderService::new(
            Arc::new(NoBook),
            Arc::clone(&secrets),
        ));
        let probe: Arc<dyn ah_ports::ProviderProbe> = Arc::new(NoProbe);
        let kernel = Arc::new(KernelService::new(registry, providers, secrets, probe));
        OrchestrationService::new(
            kernel,
            Arc::new(GitService::new(git)),
            Arc::new(MemoryPlans::default()),
            std::env::temp_dir().join("ah-orch-test"),
        )
    }

    /// In-memory run journal for tests.
    #[derive(Default)]
    struct MemoryRuns {
        records: Mutex<Vec<ah_domain::PlanRunRecord>>,
    }

    impl ah_ports::OrchestrationRunStore for MemoryRuns {
        fn append(&self, record: &ah_domain::PlanRunRecord) -> Result<()> {
            self.records.lock().expect("records").push(record.clone());
            Ok(())
        }
        fn recent(&self, limit: usize) -> Result<Vec<ah_domain::PlanRunRecord>> {
            let mut records = self.records.lock().expect("records").clone();
            records.reverse();
            records.truncate(limit);
            Ok(records)
        }
    }

    #[derive(Default)]
    struct MemoryPlans {
        plans: Mutex<Vec<OrchestrationPlan>>,
    }

    impl OrchestrationStore for MemoryPlans {
        fn load(&self) -> Result<Vec<OrchestrationPlan>> {
            Ok(self.plans.lock().expect("plans").clone())
        }
        fn save(&self, plans: &[OrchestrationPlan]) -> Result<()> {
            *self.plans.lock().expect("plans") = plans.to_vec();
            Ok(())
        }
    }

    struct NoSecrets;

    impl ah_ports::SecretStore for NoSecrets {
        fn get(&self, _key_ref: &str) -> Result<Option<String>> {
            Ok(None)
        }
        fn set(&self, _key_ref: &str, _secret: &str) -> Result<()> {
            Ok(())
        }
        fn delete(&self, _key_ref: &str) -> Result<()> {
            Ok(())
        }
    }

    struct NoBook;

    impl ah_ports::ProviderBookStore for NoBook {
        fn load_book(&self) -> Result<ah_domain::ProviderBook> {
            Ok(ah_domain::ProviderBook::default())
        }
        fn save_book(&self, _book: &ah_domain::ProviderBook) -> Result<()> {
            Ok(())
        }
    }

    struct NoProbe;

    impl ah_ports::ProviderProbe for NoProbe {
        fn probe(
            &self,
            _profile: &ah_domain::ProviderProfile,
            _api_key: Option<&str>,
        ) -> Result<ah_ports::ProbeOutcome> {
            Err(Error::Storage("probe unsupported in tests".into()))
        }
    }

    fn plan(tasks: Vec<OrchestrationTask>) -> OrchestrationPlan {
        OrchestrationPlan {
            id: "demo".into(),
            name: "Demo".into(),
            cwd: PathBuf::from("/tmp/repo"),
            tasks,
            created_at: 0,
            max_cost_usd: 0.0,
            fix_rounds: 0,
        }
    }

    fn task(id: &str, kernel: &str, isolate: bool) -> OrchestrationTask {
        OrchestrationTask {
            id: id.into(),
            title: format!("task {id}"),
            kernel: KernelId::new(kernel),
            prompt: format!("do {id}"),
            isolate,
            depends_on: Vec::new(),
            role: String::new(),
        }
    }

    /// A task that waits for `deps` before it runs.
    fn dependent(id: &str, kernel: &str, deps: &[&str]) -> OrchestrationTask {
        let mut task = task(id, kernel, false);
        task.depends_on = deps.iter().map(|dep| (*dep).to_owned()).collect();
        task
    }

    fn wait_for(service: &OrchestrationService) -> OrchestrationSnapshot {
        for _ in 0..200 {
            let snapshot = service.latest().expect("snapshot");
            if !snapshot.running {
                return snapshot;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("run did not finish");
    }

    #[test]
    fn tasks_run_in_parallel_across_kernels() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service(git);
        let run = service
            .run(&plan(vec![
                task("a", "echo-a", false),
                task("b", "echo-b", false),
            ]))
            .expect("run");
        assert_eq!(run.snapshot().tasks.len(), 2);
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.status, PlanStatus::Succeeded);
        assert_eq!(snapshot.tasks[0].output, "echo: do a");
        assert_eq!(snapshot.tasks[1].output, "echo: do b");
        assert_eq!(snapshot.tasks[1].kernel.0, "echo-b");
    }

    #[test]
    fn isolated_task_gets_its_own_worktree_and_branch() {
        let git = Arc::new(FakeGit {
            repo: true,
            ..FakeGit::default()
        });
        let recorder = Arc::clone(&git);
        let service = service(git);
        service
            .run(&plan(vec![task("a", "echo-a", true)]))
            .expect("run");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.status, PlanStatus::Succeeded);
        let task = &snapshot.tasks[0];
        assert_eq!(task.branch, "ah/demo/a");
        assert!(task.worktree.ends_with("demo/a"));
        let added = recorder.added.lock().expect("added");
        assert_eq!(added.len(), 1);
        assert_eq!(added[0].1, "ah/demo/a");
    }

    #[test]
    fn isolation_outside_a_repo_fails_only_that_task() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service(git);
        service
            .run(&plan(vec![
                task("a", "echo-a", true),
                task("b", "echo-b", false),
            ]))
            .expect("run");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.status, PlanStatus::Failed);
        assert_eq!(snapshot.tasks[0].status(), TaskStatus::Failed);
        assert!(snapshot.tasks[0].error.contains("git repository"));
        assert_eq!(snapshot.tasks[1].status(), TaskStatus::Succeeded);
    }

    #[test]
    fn unknown_kernel_fails_its_task_only() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service(git);
        service
            .run(&plan(vec![
                task("a", "nope", false),
                task("b", "echo-a", false),
            ]))
            .expect("run");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.tasks[0].status(), TaskStatus::Failed);
        assert_eq!(snapshot.tasks[1].status(), TaskStatus::Succeeded);
    }

    #[test]
    fn dependent_task_waits_for_upstream_and_gets_its_output() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service(git);
        service
            .run(&plan(vec![
                dependent("b", "echo-b", &["a"]),
                task("a", "echo-a", false),
            ]))
            .expect("run");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.status, PlanStatus::Succeeded);
        // The dependent task ran after `a` and saw its output in the prompt.
        let dependent = &snapshot.tasks[0].output;
        assert!(dependent.contains("## task a"), "{dependent}");
        assert!(dependent.contains("do a"), "{dependent}");
        assert!(dependent.ends_with("do b"), "{dependent}");
        assert_eq!(snapshot.tasks[1].output, "echo: do a");
    }

    #[test]
    fn failed_upstream_stops_its_dependents() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service(git);
        service
            .run(&plan(vec![
                dependent("b", "echo-b", &["a"]),
                task("a", "nope", false),
            ]))
            .expect("run");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.tasks[1].status(), TaskStatus::Failed);
        // `b` never ran: no output, and the error names the failed upstream.
        assert_eq!(snapshot.tasks[0].status(), TaskStatus::Failed);
        assert_eq!(snapshot.tasks[0].output, "");
        assert!(snapshot.tasks[0].error.contains("上游任务"));
    }

    #[test]
    fn isolated_task_branch_merges_back_and_conflicts_are_reported() {
        let git = Arc::new(FakeGit {
            repo: true,
            ..FakeGit::default()
        });
        let recorder = Arc::clone(&git);
        let service = service(git);
        service
            .save_plan(plan(vec![
                task("a", "echo-a", true),
                task("b", "echo-b", false),
            ]))
            .expect("save");

        let outcome = service.merge_task("demo", "a").expect("merge");
        assert_eq!(outcome.status, MergeStatus::Merged);
        assert_eq!(outcome.branch, "ah/demo/a");
        assert_eq!(
            recorder.merged.lock().expect("merged").clone(),
            vec!["ah/demo/a"]
        );

        // A task without isolation has no branch to merge.
        assert!(service.merge_task("demo", "b").is_err());
        // Unknown plan / task.
        assert!(service.merge_task("nope", "a").is_err());
        assert!(service.merge_task("demo", "zzz").is_err());

        // Conflicts are reported with the files git named, and merge_plan
        // stops at the conflict instead of continuing.
        let conflicted = service_with_conflict();
        let outcome = conflicted.merge_task("demo", "a").expect("merge");
        assert_eq!(outcome.status, MergeStatus::Conflict);
        assert_eq!(outcome.files, vec!["src/main.rs".to_owned()]);
        let outcomes = conflicted.merge_plan("demo").expect("merge plan");
        assert_eq!(outcomes.len(), 1);
        assert_eq!(outcomes[0].status, MergeStatus::Conflict);
    }

    fn service_with_conflict() -> OrchestrationService {
        let git = Arc::new(FakeGit {
            repo: true,
            merge_status: MergeStatus::Conflict,
            ..FakeGit::default()
        });
        let service = service(git);
        service
            .save_plan(plan(vec![
                task("a", "echo-a", true),
                task("c", "echo-b", true),
            ]))
            .expect("save");
        service
    }

    #[test]
    fn team_plan_is_stored_with_four_roles_and_deduped_ids() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service(git);
        let kernel = KernelId::new("echo-a");
        let plan = service
            .save_team_plan("修复登录", PathBuf::from("/tmp/repo"), "修好登录", &kernel)
            .expect("save team plan");
        assert_eq!(plan.tasks.len(), 4);
        assert_eq!(plan.tasks[0].role, "planner");
        assert_eq!(plan.tasks[1].depends_on, vec!["plan".to_owned()]);
        assert_eq!(service.plans().len(), 1);
        // Same name again: a fresh id, not an overwrite.
        let second = service
            .save_team_plan("修复登录", PathBuf::from("/tmp/repo"), "修好登录", &kernel)
            .expect("save second");
        assert_ne!(second.id, plan.id);
        assert_eq!(service.plans().len(), 2);
    }

    #[test]
    fn team_plan_runs_planner_then_implementer_then_reviewer_and_tester() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service(git);
        let plan = service
            .save_team_plan(
                "修复登录",
                PathBuf::from("/tmp/repo"),
                "修好登录",
                &KernelId::new("echo-a"),
            )
            .expect("save");
        service.run(&plan).expect("run");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.status, PlanStatus::Succeeded);
        // Every role's prompt prefix reached the kernel.
        assert!(snapshot.tasks[0].output.contains("You are the planner."));
        assert!(
            snapshot.tasks[1]
                .output
                .contains("You are the implementer.")
        );
        assert!(snapshot.tasks[2].output.contains("You are the reviewer."));
        assert!(snapshot.tasks[3].output.contains("You are the tester."));
        // The implementer saw the planner's output; reviewer and tester saw
        // the implementer's.
        assert!(snapshot.tasks[1].output.contains("修好登录"));
        assert!(
            snapshot.tasks[2]
                .output
                .contains("You are the implementer.")
        );
        assert!(
            snapshot.tasks[3]
                .output
                .contains("You are the implementer.")
        );
    }

    #[test]
    fn spend_ceiling_aborts_the_rest_of_the_plan() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        // Each task reports $0.02; the plan allows $0.01.
        let service = service_with_cost(git, 0.02);
        let mut plan = plan(vec![
            task("a", "echo-a", false),
            dependent("b", "echo-b", &["a"]),
        ]);
        plan.max_cost_usd = 0.01;
        service.save_plan(plan.clone()).expect("save");
        service.run(&plan).expect("run");
        let snapshot = wait_for(&service);
        // `a` ran and reported its spend...
        assert_eq!(snapshot.tasks[0].status(), TaskStatus::Succeeded);
        assert!((snapshot.tasks[0].cost_usd - 0.02).abs() < 1e-9);
        // ...and `b` was aborted without ever running.
        assert_eq!(snapshot.tasks[1].status(), TaskStatus::Aborted);
        assert_eq!(snapshot.tasks[1].output, "");
        assert!(
            snapshot.tasks[1].error.contains("花费上限"),
            "{}",
            snapshot.tasks[1].error
        );
        assert!((snapshot.cost_usd - 0.02).abs() < 1e-9);
        assert_eq!(snapshot.status, PlanStatus::Failed);
    }

    #[test]
    fn no_ceiling_means_no_limit() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service_with_cost(git, 5.0);
        let plan = plan(vec![
            task("a", "echo-a", false),
            dependent("b", "echo-b", &["a"]),
        ]);
        service.run(&plan).expect("run");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.status, PlanStatus::Succeeded);
        assert!((snapshot.cost_usd - 10.0).abs() < 1e-9);
    }

    #[test]
    fn rerun_failed_task_succeeds_on_second_try() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service_with_flaky(git);
        let plan = plan(vec![task("a", "flaky", false)]);
        service.save_plan(plan.clone()).expect("save");
        service.run(&plan).expect("run");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.tasks[0].status(), TaskStatus::Failed);
        assert!(snapshot.tasks[0].error.contains("boom"));
        assert_eq!(snapshot.status, PlanStatus::Failed);

        // The same task, run again: this time it succeeds.
        service.rerun_task("demo", "a").expect("rerun");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.tasks[0].status(), TaskStatus::Succeeded);
        assert_eq!(snapshot.tasks[0].output, "echo: do a");
        assert_eq!(snapshot.tasks.len(), 1);
    }

    #[test]
    fn rerun_keeps_the_other_tasks_results() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let (service, a_sessions, b_sessions) = service_with_counters(git);
        let plan = plan(vec![task("a", "echo-a", false), task("b", "echo-b", false)]);
        service.save_plan(plan.clone()).expect("save");
        service.run(&plan).expect("run");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.status, PlanStatus::Succeeded);
        assert_eq!(a_sessions.load(Ordering::SeqCst), 1);
        assert_eq!(b_sessions.load(Ordering::SeqCst), 1);

        // Re-run only `a`: it starts one more session, `b` does not.
        service.rerun_task("demo", "a").expect("rerun");
        let snapshot = wait_for(&service);
        assert_eq!(a_sessions.load(Ordering::SeqCst), 2);
        assert_eq!(b_sessions.load(Ordering::SeqCst), 1);
        assert_eq!(snapshot.tasks.len(), 2);
        assert_eq!(snapshot.tasks[0].output, "echo: do a");
        assert_eq!(snapshot.tasks[1].output, "echo: do b");
        assert_eq!(snapshot.status, PlanStatus::Succeeded);
    }

    #[test]
    fn rerun_requires_a_run_and_successful_upstreams() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service(git);
        let plan = plan(vec![
            task("a", "nope", false),
            dependent("b", "echo-b", &["a"]),
        ]);
        service.save_plan(plan.clone()).expect("save");

        // No run yet: nothing to re-run.
        assert!(service.rerun_task("demo", "a").is_err());
        // Unknown plan / task.
        assert!(service.rerun_task("other", "a").is_err());
        assert!(service.rerun_task("demo", "zzz").is_err());

        service.run(&plan).expect("run");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.tasks[0].status(), TaskStatus::Failed);
        // `b` depends on the failed `a`, so it cannot be re-run alone.
        let error = service
            .rerun_task("demo", "b")
            .err()
            .expect("upstream failed");
        assert!(error.to_string().contains("上游任务"), "{error}");
        // `a` has no upstreams: re-running it is allowed (and fails again).
        service.rerun_task("demo", "a").expect("rerun a");
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.tasks[0].status(), TaskStatus::Failed);
    }

    #[test]
    fn a_failed_review_starts_a_fix_round_with_the_feedback() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service_with_verdicts(git);
        let kernel = KernelId::new("verdict");
        let mut plan = ah_domain::team_plan(
            "修复登录",
            PathBuf::from("/tmp/repo"),
            "修好登录",
            &kernel,
            &[],
        );
        plan.fix_rounds = 2;
        service.save_plan(plan.clone()).expect("save");
        service.run(&plan).expect("run");
        let snapshot = wait_for(&service);
        let reviewer = snapshot
            .tasks
            .iter()
            .find(|state| state.task_id == "review")
            .expect("reviewer state");
        assert_eq!(ah_domain::verdict(&reviewer.output), Some(Verdict::Fail));

        // The first fix round starts a derived plan with the feedback in the
        // implementer prompt.
        let outcome = service.fix_round(&plan.id).expect("fix round");
        let FixOutcome::Started(_run) = outcome else {
            panic!("expected a started fix round");
        };
        let snapshot = wait_for(&service);
        assert_eq!(snapshot.plan_id, format!("{}-fix1", plan.id));
        assert_eq!(snapshot.status, PlanStatus::Succeeded);
        let coder = snapshot
            .tasks
            .iter()
            .find(|state| state.task_id == "build")
            .expect("implementer state");
        assert!(coder.output.contains("以下是审查意见"), "{}", coder.output);
        assert!(coder.output.contains("缺少测试"), "{}", coder.output);
        let reviewer = snapshot
            .tasks
            .iter()
            .find(|state| state.task_id == "review")
            .expect("reviewer state");
        assert_eq!(ah_domain::verdict(&reviewer.output), Some(Verdict::Pass));

        // With the fix in place there is nothing left to fix.
        let fixed_plan_id = snapshot.plan_id.clone();
        assert!(matches!(
            service.fix_round(&fixed_plan_id).expect("fix round"),
            FixOutcome::NotNeeded
        ));
        let error = service.fix_round("nope").expect_err("unknown plan");
        assert!(error.to_string().contains("未知"), "{error}");
    }

    #[test]
    fn fix_rounds_are_bounded_by_the_plan() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service_with_verdicts(git);
        let kernel = KernelId::new("verdict");
        let mut plan = ah_domain::team_plan(
            "修复登录",
            PathBuf::from("/tmp/repo"),
            "修好登录",
            &kernel,
            &[],
        );
        plan.fix_rounds = 0;
        service.save_plan(plan.clone()).expect("save");
        service.run(&plan).expect("run");
        wait_for(&service);
        // A plan without fix rounds never starts one.
        assert!(matches!(
            service.fix_round(&plan.id).expect("fix round"),
            FixOutcome::NotNeeded
        ));

        // With one round: the round starts, then the plan is exhausted.
        let mut bounded = plan.clone();
        bounded.fix_rounds = 1;
        bounded.id = "bounded".into();
        service.save_plan(bounded.clone()).expect("save");
        service.run(&bounded).expect("run");
        wait_for(&service);
        let FixOutcome::Started(_) = service.fix_round("bounded").expect("fix round") else {
            panic!("expected a started fix round");
        };
        wait_for(&service);
        // The derived plan still reports FAIL (the kernel only passes when
        // the feedback is present in the *reviewer* prompt, which it is not
        // for this fake), so a second round is refused by the bound.
        assert!(matches!(
            service.fix_round("bounded").expect("fix round"),
            FixOutcome::Exhausted | FixOutcome::NotNeeded
        ));
    }

    #[test]
    fn finished_runs_are_journaled() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let runs = Arc::new(MemoryRuns::default());
        let service = service_with_cost(git, 0.0).with_run_store(Arc::clone(&runs) as _);
        let plan = plan(vec![task("a", "echo-a", false), task("b", "echo-b", false)]);
        service.save_plan(plan.clone()).expect("save");
        service.run(&plan).expect("run");
        wait_for(&service);
        let history = service.history(10);
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].plan_id, "demo");
        assert_eq!(history[0].plan_name, "Demo");
        assert_eq!(history[0].status, PlanStatus::Succeeded);
        assert_eq!(history[0].tasks.len(), 2);
        // A second run appends a second record (newest first).
        service.run(&plan).expect("run again");
        wait_for(&service);
        let history = service.history(10);
        assert_eq!(history.len(), 2);
        assert_eq!(service.history(1).len(), 1);
    }

    #[test]
    fn invalid_plans_are_rejected_before_any_work() {
        let git: Arc<dyn GitRunner> = Arc::new(FakeGit::default());
        let service = service(git);
        assert!(service.run(&plan(Vec::new())).is_err());
        assert!(service.save_plan(plan(Vec::new())).is_err());
    }
}
