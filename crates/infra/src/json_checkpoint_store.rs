//! Directory + index-file backed checkpoint store (atomic + backup).

use std::fs;
use std::path::{Path, PathBuf};

use ah_domain::{Checkpoint, Result};
use ah_ports::CheckpointStore;

use crate::fs_util::{atomic_write_with_backup, read_optional};

pub struct JsonCheckpointStore {
    dir: PathBuf,
}

impl JsonCheckpointStore {
    #[must_use]
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn index_path(&self) -> PathBuf {
        self.dir.join("index.json")
    }

    fn read_index(&self) -> Vec<Checkpoint> {
        read_optional(&self.index_path())
            .ok()
            .flatten()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn write_index(&self, checkpoints: &[Checkpoint]) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(checkpoints)
            .map_err(|e| ah_domain::Error::Storage(format!("serializing checkpoints: {e}")))?;
        atomic_write_with_backup(&self.index_path(), &bytes)
            .map_err(|e| ah_domain::Error::Storage(e.to_string()))
    }
}

impl CheckpointStore for JsonCheckpointStore {
    fn add(&self, session_file: &Path) -> Result<Checkpoint> {
        fs::create_dir_all(&self.dir).map_err(|e| ah_domain::Error::Storage(format!("io: {e}")))?;
        let id = now_ms();
        let snapshot = self.dir.join(format!("{id}.jsonl"));
        fs::copy(session_file, &snapshot)
            .map_err(|e| ah_domain::Error::Storage(format!("copying session: {e}")))?;
        let checkpoint = Checkpoint {
            id,
            session_file: session_file.display().to_string(),
            snapshot_path: snapshot.display().to_string(),
        };
        let mut checkpoints = self.read_index();
        checkpoints.push(checkpoint.clone());
        self.write_index(&checkpoints)?;
        Ok(checkpoint)
    }

    fn list(&self) -> Result<Vec<Checkpoint>> {
        Ok(self.read_index())
    }

    fn snapshot_path(&self, checkpoint: &Checkpoint) -> PathBuf {
        PathBuf::from(&checkpoint.snapshot_path)
    }

    fn remove(&self, id: u64) -> Result<()> {
        let mut checkpoints = self.read_index();
        if let Some(position) = checkpoints.iter().position(|c| c.id == id) {
            let removed = checkpoints.remove(position);
            let _ = fs::remove_file(&removed.snapshot_path);
            self.write_index(&checkpoints)?;
        }
        Ok(())
    }
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() * 1000 + u64::from(d.subsec_millis()))
}

#[test]
fn checkpoint_round_trip() {
    let dir = std::env::temp_dir().join(format!("ah-cp-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let session = dir.join("session.jsonl");
    fs::write(
        &session,
        b"line1
line2
",
    )
    .unwrap();
    let store = JsonCheckpointStore::new(dir.join("checkpoints"));
    let cp = store.add(&session).unwrap();
    assert_eq!(store.list().unwrap().len(), 1);
    assert!(store.snapshot_path(&cp).exists());
    assert_eq!(
        fs::read(store.snapshot_path(&cp)).unwrap(),
        b"line1
line2
"
        .to_vec()
    );
    store.remove(cp.id).unwrap();
    assert_eq!(store.list().unwrap().len(), 0);
    assert!(!store.snapshot_path(&cp).exists());
    let _ = fs::remove_dir_all(&dir);
}
