//! JSONL-backed run journal under the config root: one JSON object per
//! line, atomic rewrite on update.

use std::fs::OpenOptions;
use std::io::{BufRead, BufReader, Write};
use std::path::PathBuf;
use std::sync::Mutex;

use ah_domain::{Result, RunRecord};
use ah_ports::RunJournal;

use crate::fs_util::atomic_write_with_backup;

pub struct JsonlRunJournal {
    path: PathBuf,
    lock: Mutex<()>,
}

impl JsonlRunJournal {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self {
            path,
            lock: Mutex::new(()),
        }
    }

    fn read_all(&self) -> Vec<RunRecord> {
        let Ok(file) = std::fs::File::open(&self.path) else {
            return Vec::new();
        };
        BufReader::new(file)
            .lines()
            .map_while(std::result::Result::ok)
            .filter_map(|line| serde_json::from_str(&line).ok())
            .collect()
    }

    fn rewrite(&self, records: &[RunRecord]) -> Result<()> {
        let mut body = String::new();
        for record in records {
            body.push_str(
                &serde_json::to_string(record)
                    .map_err(|e| ah_domain::Error::Storage(e.to_string()))?,
            );
            body.push('\n');
        }
        atomic_write_with_backup(&self.path, body.as_bytes())
            .map_err(|e| ah_domain::Error::Storage(e.to_string()))
    }
}

impl RunJournal for JsonlRunJournal {
    fn append(&self, record: &RunRecord) -> Result<()> {
        let _guard = self.lock.lock();
        if let Err(e) = std::fs::create_dir_all(
            self.path
                .parent()
                .map_or_else(|| PathBuf::from("."), std::path::Path::to_path_buf),
        ) {
            return Err(ah_domain::Error::Storage(e.to_string()));
        }
        let line =
            serde_json::to_string(record).map_err(|e| ah_domain::Error::Storage(e.to_string()))?;
        let mut file = OpenOptions::new()
            .create(true)
            .append(true)
            .open(&self.path)
            .map_err(|e| ah_domain::Error::Storage(e.to_string()))?;
        writeln!(file, "{line}").map_err(|e| ah_domain::Error::Storage(e.to_string()))
    }

    fn load(&self, limit: usize) -> Result<Vec<RunRecord>> {
        let _guard = self.lock.lock();
        let mut records = self.read_all();
        let start = records.len().saturating_sub(limit);
        Ok(records.split_off(start))
    }

    fn update(&self, record: &RunRecord) -> Result<()> {
        let _guard = self.lock.lock();
        let mut records = self.read_all();
        if let Some(slot) = records.iter_mut().find(|r| r.id == record.id) {
            *slot = record.clone();
        } else {
            records.push(record.clone());
        }
        self.rewrite(&records)
    }
}

/// Sanity: an absent journal reads as empty.
#[test]
fn empty_journal_loads_empty() {
    let dir = std::env::temp_dir().join(format!("ah-journal-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let journal = JsonlRunJournal::new(dir.join("runs.jsonl"));
    assert_eq!(journal.load(10).unwrap().len(), 0);
    let _ = std::fs::remove_dir_all(&dir);
}
