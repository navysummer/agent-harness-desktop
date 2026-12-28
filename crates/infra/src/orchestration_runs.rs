//! JSONL-backed journal of finished orchestration runs
//! (`orchestration_runs.jsonl`): one record per line, appended, so results
//! survive a restart and can be inspected later.

use std::io::Write;
use std::path::PathBuf;

use ah_domain::{Error, PlanRunRecord, Result};
use ah_ports::OrchestrationRunStore;

pub struct JsonlPlanRunStore {
    path: PathBuf,
}

impl JsonlPlanRunStore {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn read(&self) -> Result<Vec<PlanRunRecord>> {
        let Some(bytes) = crate::read_optional(&self.path).map_err(|e| io_error(&e))? else {
            return Ok(Vec::new());
        };
        let text = String::from_utf8(bytes)
            .map_err(|e| Error::Storage(format!("orchestration runs: {e}")))?;
        Ok(text
            .lines()
            .filter(|line| !line.trim().is_empty())
            .filter_map(|line| serde_json::from_str::<PlanRunRecord>(line).ok())
            .collect())
    }
}

impl OrchestrationRunStore for JsonlPlanRunStore {
    fn append(&self, record: &PlanRunRecord) -> Result<()> {
        if let Some(parent) = self.path.parent() {
            std::fs::create_dir_all(parent).map_err(|e| io_error(&e))?;
        }
        let line = serde_json::to_string(record)
            .map_err(|e| Error::Storage(format!("orchestration runs: {e}")))?;
        let mut file = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|e| io_error(&e))?;
        writeln!(file, "{line}").map_err(|e| io_error(&e))?;
        file.flush().map_err(|e| io_error(&e))
    }

    fn recent(&self, limit: usize) -> Result<Vec<PlanRunRecord>> {
        let mut runs = self.read()?;
        runs.reverse();
        runs.truncate(limit);
        Ok(runs)
    }
}

fn io_error(e: &std::io::Error) -> Error {
    Error::Storage(format!("orchestration runs: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_domain::{KernelId, PlanStatus, TaskRun};

    fn record(plan: &str, cost: f64) -> PlanRunRecord {
        let mut task = TaskRun {
            task_id: "a".into(),
            title: "task a".into(),
            kernel: KernelId::new("pi"),
            status: Some(ah_domain::TaskStatus::Succeeded),
            output: "done".into(),
            error: String::new(),
            branch: String::new(),
            worktree: String::new(),
            cost_usd: cost,
        };
        task.status = Some(ah_domain::TaskStatus::Succeeded);
        PlanRunRecord {
            plan_id: plan.into(),
            plan_name: plan.into(),
            finished_at: 42,
            status: PlanStatus::Succeeded,
            tasks: vec![task],
        }
    }

    #[test]
    fn runs_are_appended_and_read_newest_first() {
        let dir = std::env::temp_dir().join(format!("ah-orch-runs-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = JsonlPlanRunStore::new(dir.join("orchestration_runs.jsonl"));
        assert_eq!(store.recent(10).expect("empty").len(), 0);
        store.append(&record("first", 0.1)).expect("append");
        store.append(&record("second", 0.2)).expect("append");
        let runs = store.recent(10).expect("recent");
        assert_eq!(runs.len(), 2);
        assert_eq!(runs[0].plan_id, "second", "newest first");
        assert_eq!(runs[1].plan_id, "first");
        assert!((runs[0].cost_usd() - 0.2).abs() < 1e-9);
        // The limit keeps the newest ones.
        assert_eq!(store.recent(1).expect("recent").len(), 1);
        // Garbage lines are skipped instead of failing the whole history.
        std::fs::OpenOptions::new()
            .append(true)
            .open(dir.join("orchestration_runs.jsonl"))
            .expect("open")
            .write_all(b"not json\n")
            .expect("write");
        assert_eq!(store.recent(10).expect("recent").len(), 2);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
