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
    // Windows cannot rename over an existing file (ERROR_ALREADY_EXISTS), so
    // the destination is removed first there; Unix rename(2) is atomic and
    // replaces in place.
    #[cfg(windows)]
    {
        if path.exists() {
            fs::remove_file(path)?;
        }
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

/// Reads a TOML config file, returning `None` when it does not exist.
///
/// Config files are TOML since the `.agent-harness-desktop` layout; the
/// error string keeps the path so callers can surface it verbatim.
pub fn read_toml<T: serde::de::DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    let Some(bytes) = read_optional(path).map_err(|e| e.to_string())? else {
        return Ok(None);
    };
    let text = String::from_utf8(bytes).map_err(|e| format!("{}: {e}", path.display()))?;
    toml::from_str(&text)
        .map(Some)
        .map_err(|e| format!("parsing {}: {e}", path.display()))
}

/// Reads the legacy JSON sibling of a TOML config file (`<stem>.json`),
/// written by releases before the TOML layout.
pub fn read_legacy_json<T: serde::de::DeserializeOwned>(path: &Path) -> Option<T> {
    let legacy = path.with_extension("json");
    let bytes = read_optional(&legacy).ok().flatten()?;
    serde_json::from_slice(&bytes).ok()
}

/// Writes a value as pretty TOML, atomically and with a `.bak` backup.
pub fn write_toml_atomic<T: serde::Serialize>(path: &Path, value: &T) -> std::io::Result<()> {
    let text = toml::to_string_pretty(value)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
    atomic_write_with_backup(path, text.as_bytes())
}
