//! Generic filesystem helpers shared by config writers and stores.
//!
//! Note: `adapters/*` may depend on `ah-infra` for these utilities only
//! (outer-ring reuse, documented in architecture.md §2).

use std::fs;
use std::io::Write;
use std::path::Path;

/// Atomically replace `path` with `bytes`: temp file + fsync + rename, after
/// copying the previous content to `<path>.bak` (ADR-0003 safety rules).
pub fn atomic_write_with_backup(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    if path.exists() {
        let backup = path.with_extension("bak");
        fs::copy(path, &backup)?;
    }
    let tmp = path.with_extension("tmp");
    {
        let mut f = fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    fs::rename(&tmp, path)
}

/// Reads a file, returning `None` when it does not exist.
pub fn read_optional(path: &Path) -> std::io::Result<Option<Vec<u8>>> {
    if path.exists() {
        Ok(Some(fs::read(path)?))
    } else {
        Ok(None)
    }
}
