//! Storage port for session checkpoints (P2-11).

use std::path::{Path, PathBuf};

use ah_domain::{Checkpoint, Result};

pub trait CheckpointStore: Send + Sync {
    /// Copies `session_file` into the checkpoint dir and records it.
    fn add(&self, session_file: &Path) -> Result<Checkpoint>;
    fn list(&self) -> Result<Vec<Checkpoint>>;
    /// Absolute path of a stored snapshot (for forking).
    fn snapshot_path(&self, checkpoint: &Checkpoint) -> PathBuf;
    fn remove(&self, id: u64) -> Result<()>;
}
