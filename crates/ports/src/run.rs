//! Journal port for run history (M4).

use ah_domain::{Result, RunRecord};

/// Append-mostly journal: starts append a line, finishes rewrite the file
/// atomically. Implementations must be thread-safe.
pub trait RunJournal: Send + Sync {
    fn append(&self, record: &RunRecord) -> Result<()>;
    fn load(&self, limit: usize) -> Result<Vec<RunRecord>>;
    /// Replaces the record with the same id (used to finish a run).
    fn update(&self, record: &RunRecord) -> Result<()>;
}
