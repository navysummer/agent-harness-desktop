//! Checkpoint use cases (P2-11).

use std::path::Path;
use std::sync::Arc;

use ah_domain::{Checkpoint, Result};
use ah_ports::CheckpointStore;
use tracing::instrument;

pub struct CheckpointService {
    store: Arc<dyn CheckpointStore>,
}

impl CheckpointService {
    #[must_use]
    pub fn new(store: Arc<dyn CheckpointStore>) -> Self {
        Self { store }
    }

    #[must_use]
    pub fn list(&self) -> Vec<Checkpoint> {
        self.store.list().unwrap_or_default()
    }

    #[instrument(skip(self), name = "checkpoints.add")]
    pub fn add(&self, session_file: &Path) -> Result<Checkpoint> {
        self.store.add(session_file)
    }

    #[instrument(skip(self), name = "checkpoints.remove")]
    pub fn remove(&self, id: u64) -> Result<()> {
        self.store.remove(id)
    }

    #[must_use]
    pub fn snapshot_path(&self, checkpoint: &Checkpoint) -> std::path::PathBuf {
        self.store.snapshot_path(checkpoint)
    }
}
