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

    /// Reads raw bytes with a size guard (binary files, remote transfer).
    fn read_bytes(&self, path: &Path, limit: u64) -> Result<Vec<u8>> {
        let _ = (path, limit);
        Err(Error::Storage(
            "raw byte reads are not supported by this store".into(),
        ))
    }

    /// Writes raw bytes atomically (temp + rename).
    fn write_bytes(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        let _ = (path, bytes);
        Err(Error::Storage(
            "raw byte writes are not supported by this store".into(),
        ))
    }
}

/// Shared size guard constant.
pub const MAX_TEXT_BYTES: u64 = 2 * 1024 * 1024;
/// Size guard for raw byte transfers (远端二进制文件).
pub const MAX_BLOB_BYTES: u64 = 8 * 1024 * 1024;

/// Maps a read failure onto the domain error vocabulary.
pub fn read_error(e: &std::io::Error) -> Error {
    if e.kind() == std::io::ErrorKind::NotFound {
        Error::Storage("file not found".into())
    } else {
        Error::Storage(format!("io: {e}"))
    }
}
