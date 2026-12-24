//! Run-history use cases: start/finish records and recent listing (M4).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use ah_domain::{Result, RunRecord, RunStatus};
use ah_ports::RunJournal;
use tracing::instrument;

pub struct RunService {
    journal: Arc<dyn RunJournal>,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

impl RunService {
    #[must_use]
    pub fn new(journal: Arc<dyn RunJournal>) -> Self {
        Self { journal }
    }

    #[instrument(skip(self), name = "runsvc.start")]
    pub fn start_run(
        &self,
        kernel: &str,
        cwd: &Path,
        session_file: Option<PathBuf>,
    ) -> Result<u64> {
        let id = now_ms();
        self.journal.append(&RunRecord {
            id,
            started_at: id,
            finished_at: None,
            kernel: kernel.to_owned(),
            cwd: cwd.display().to_string(),
            model: None,
            session_file: session_file.map(|p| p.display().to_string()),
            status: RunStatus::Running,
            message: None,
        })?;
        Ok(id)
    }

    #[instrument(skip(self), name = "runsvc.finish")]
    pub fn finish_run(&self, id: u64, status: RunStatus, message: Option<String>) -> Result<()> {
        // Load the existing record so the finish preserves start metadata.
        let records = self.journal.load(usize::MAX)?;
        let mut updated = records
            .into_iter()
            .find(|r| r.id == id)
            .unwrap_or_else(|| RunRecord {
                id,
                started_at: now_ms(),
                finished_at: None,
                kernel: "unknown".to_owned(),
                cwd: String::new(),
                model: None,
                session_file: None,
                status,
                message: None,
            });
        updated.finished_at = Some(now_ms());
        updated.status = status;
        updated.message = message;
        self.journal.update(&updated)
    }

    #[instrument(skip(self), name = "runsvc.set_model")]
    pub fn set_model(&self, id: u64, model: &str) -> Result<()> {
        let mut records = self.journal.load(usize::MAX)?;
        if let Some(record) = records.iter_mut().find(|r| r.id == id) {
            record.model = Some(model.to_owned());
            let record = record.clone();
            return self.journal.update(&record);
        }
        Ok(())
    }

    #[must_use]
    pub fn recent(&self, limit: usize) -> Vec<RunRecord> {
        self.journal.load(limit).unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_ports::RunJournal;
    use std::sync::Mutex;

    struct MemoryJournal(Mutex<Vec<RunRecord>>);
    impl RunJournal for MemoryJournal {
        fn append(&self, record: &RunRecord) -> Result<()> {
            self.0.lock().unwrap().push(record.clone());
            Ok(())
        }
        fn load(&self, limit: usize) -> Result<Vec<RunRecord>> {
            let records = self.0.lock().unwrap().clone();
            let start = records.len().saturating_sub(limit);
            Ok(records[start..].to_vec())
        }
        fn update(&self, record: &RunRecord) -> Result<()> {
            let mut records = self.0.lock().unwrap();
            if let Some(slot) = records.iter_mut().find(|r| r.id == record.id) {
                *slot = record.clone();
            }
            Ok(())
        }
    }

    #[test]
    fn start_then_finish_updates_status() {
        let service = RunService::new(Arc::new(MemoryJournal(Mutex::new(Vec::new()))));
        let id = service.start_run("pi", Path::new("/tmp"), None).unwrap();
        service
            .finish_run(id, RunStatus::Ok, Some("done".into()))
            .unwrap();
        let recent = service.recent(10);
        assert_eq!(recent.len(), 1);
        assert_eq!(recent[0].status, RunStatus::Ok);
        assert_eq!(recent[0].message.as_deref(), Some("done"));
    }
}
