//! Port: project file browsing and text editing.

use ah_domain::error::Error;
use ah_domain::{FileEntry, Result};
use std::path::Path;

pub trait FileStore: Send + Sync {
    /// Lists `path`, directories first, names sorted case-insensitively.
    fn list_dir(&self, path: &Path) -> Result<Vec<FileEntry>>;

    /// Reads a UTF-8 text file with a size guard.
    fn read_text(&self, path: &Path) -> Result<String>;

    /// Writes a text file atomically (temp + rename, no backup: the file is
    /// user content, not app config).
    fn write_text(&self, path: &Path, content: &str) -> Result<()>;
}

/// Shared size guard constant.
pub const MAX_TEXT_BYTES: u64 = 2 * 1024 * 1024;

/// Maps a read failure onto the domain error vocabulary.
pub fn read_error(e: &std::io::Error) -> Error {
    if e.kind() == std::io::ErrorKind::NotFound {
        Error::Storage("file not found".into())
    } else {
        Error::Storage(format!("io: {e}"))
    }
}
