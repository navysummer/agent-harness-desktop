//! Local filesystem [`ah_ports::FileStore`]: directory listing with a
//! dirs-first sort and UTF-8 text reads with a size guard.

use std::path::Path;

use ah_domain::{Error, FileEntry, Result};
use ah_ports::{FileStore, MAX_TEXT_BYTES, read_error};
use tracing::instrument;

pub struct LocalFileStore;

impl LocalFileStore {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Default for LocalFileStore {
    fn default() -> Self {
        Self::new()
    }
}

impl FileStore for LocalFileStore {
    #[instrument(skip(self), name = "files.list")]
    fn list_dir(&self, path: &Path) -> Result<Vec<FileEntry>> {
        let read = std::fs::read_dir(path)
            .map_err(|e| Error::Storage(format!("reading {}: {e}", path.display())))?;
        let mut entries: Vec<FileEntry> = read
            .flatten()
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().into_owned();
                if name.starts_with('.') {
                    return None; // hidden files stay out of the workspace panel
                }
                let is_dir = e.file_type().ok()?.is_dir();
                Some(FileEntry {
                    name,
                    path: e.path(),
                    is_dir,
                })
            })
            .collect();
        entries.sort_by(|a, b| {
            b.is_dir
                .cmp(&a.is_dir)
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
        });
        Ok(entries)
    }

    #[instrument(skip(self), name = "files.read")]
    fn read_text(&self, path: &Path) -> Result<String> {
        let meta = std::fs::metadata(path).map_err(|e| read_error(&e))?;
        if meta.len() > MAX_TEXT_BYTES {
            return Err(Error::Storage(format!(
                "file is {} MB; only text files up to {} MB open in the editor",
                meta.len() / (1024 * 1024),
                MAX_TEXT_BYTES / (1024 * 1024)
            )));
        }
        let bytes = std::fs::read(path).map_err(|e| read_error(&e))?;
        String::from_utf8(bytes).map_err(|_| Error::Storage("not a UTF-8 text file".into()))
    }

    #[instrument(skip(self, content), name = "files.write")]
    fn write_text(&self, path: &Path, content: &str) -> Result<()> {
        crate::atomic_write_with_backup(path, content.as_bytes())
            .map_err(|e| Error::Storage(format!("writing {}: {e}", path.display())))
    }

    #[instrument(skip(self), name = "files.read_bytes")]
    fn read_bytes(&self, path: &Path, limit: u64) -> Result<Vec<u8>> {
        let meta = std::fs::metadata(path).map_err(|e| read_error(&e))?;
        if meta.len() > limit {
            return Err(Error::Storage(format!(
                "file is {} bytes; the transfer limit is {limit} bytes",
                meta.len()
            )));
        }
        std::fs::read(path).map_err(|e| read_error(&e))
    }

    #[instrument(skip(self, bytes), name = "files.write_bytes")]
    fn write_bytes(&self, path: &Path, bytes: &[u8]) -> Result<()> {
        crate::atomic_write_with_backup(path, bytes)
            .map_err(|e| Error::Storage(format!("writing {}: {e}", path.display())))
    }
}
