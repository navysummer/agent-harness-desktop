//! Workspace file use cases: resolve paths against the project root and
//! guard against escaping it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use ah_domain::{FileEntry, Result};
use ah_ports::FileStore;
use tracing::instrument;

pub struct FileService {
    store: Arc<dyn FileStore>,
    root: PathBuf,
}

impl FileService {
    #[must_use]
    pub fn new(store: Arc<dyn FileStore>, root: PathBuf) -> Self {
        Self { store, root }
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Resolves a project-relative path; absolute paths and `..` escapes of
    /// the project root are rejected.
    fn resolve(&self, relative: &str) -> Result<PathBuf> {
        let candidate = PathBuf::from(relative);
        let joined = if candidate.is_absolute() {
            candidate
        } else {
            self.root.join(candidate)
        };
        let cleaned = joined.components().fold(PathBuf::new(), |acc, c| match c {
            std::path::Component::ParentDir => {
                acc.parent().map_or_else(PathBuf::new, Path::to_path_buf)
            }
            other => acc.join(other),
        });
        if !cleaned.starts_with(&self.root) {
            return Err(ah_domain::Error::Storage(format!(
                "path escapes the project root: {relative}"
            )));
        }
        Ok(cleaned)
    }

    #[instrument(skip(self), name = "filesvc.list", fields(dir = %relative_dir))]
    pub fn list_dir(&self, relative_dir: &str) -> Result<Vec<FileEntry>> {
        self.store.list_dir(&self.resolve(relative_dir)?)
    }

    #[instrument(skip(self), name = "filesvc.read", fields(path = %relative_path))]
    pub fn read_text(&self, relative_path: &str) -> Result<String> {
        self.store.read_text(&self.resolve(relative_path)?)
    }

    #[instrument(skip(self, content), name = "filesvc.write", fields(path = %relative_path))]
    pub fn write_text(&self, relative_path: &str, content: &str) -> Result<()> {
        self.store
            .write_text(&self.resolve(relative_path)?, content)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_ports::FileStore;
    use std::sync::Arc;

    struct FakeStore;
    impl FileStore for FakeStore {
        fn list_dir(&self, _: &std::path::Path) -> Result<Vec<FileEntry>> {
            Ok(Vec::new())
        }
        fn read_text(&self, _: &std::path::Path) -> Result<String> {
            Ok(String::new())
        }
        fn write_text(&self, _: &std::path::Path, _: &str) -> Result<()> {
            Ok(())
        }
    }

    fn service() -> FileService {
        FileService::new(Arc::new(FakeStore), PathBuf::from("/tmp/project"))
    }

    #[test]
    fn resolve_joins_relative_paths() {
        let resolved = service()
            .resolve("src/main.rs")
            .map(|p| p.display().to_string());
        assert_eq!(resolved.unwrap_or_default(), "/tmp/project/src/main.rs");
    }

    #[test]
    fn resolve_rejects_root_escape() {
        assert!(service().resolve("../../etc/passwd").is_err());
        assert!(service().resolve("/etc/passwd").is_err());
    }
}
