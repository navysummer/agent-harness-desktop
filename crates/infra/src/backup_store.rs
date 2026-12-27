//! File-system backup store: recursive copy of the config tree.
//!
//! Import writes through `atomic_write_with_backup`, so a failed restore can
//! never leave a half-written config file behind (ADR-0003).

use std::path::{Path, PathBuf};

use ah_domain::Result;
use ah_ports::BackupStore;

use crate::fs_util::atomic_write_with_backup;

pub struct FsBackupStore {
    root: PathBuf,
}

impl FsBackupStore {
    #[must_use]
    pub fn new(root: PathBuf) -> Self {
        Self { root }
    }

    fn storage(message: impl std::fmt::Display) -> ah_domain::Error {
        ah_domain::Error::Storage(message.to_string())
    }
}

/// Recursively copies `from` into `to`, counting files.
fn copy_tree(from: &Path, to: &Path, atomic: bool) -> Result<usize> {
    std::fs::create_dir_all(to)
        .map_err(|e| ah_domain::Error::Storage(format!("creating {}: {e}", to.display())))?;
    let entries = std::fs::read_dir(from)
        .map_err(|e| ah_domain::Error::Storage(format!("reading {}: {e}", from.display())))?;
    let mut copied = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        let target = to.join(entry.file_name());
        if path.is_dir() {
            copied += copy_tree(&path, &target, atomic)?;
            continue;
        }
        let bytes = std::fs::read(&path)
            .map_err(|e| ah_domain::Error::Storage(format!("reading {}: {e}", path.display())))?;
        let result = if atomic {
            atomic_write_with_backup(&target, &bytes)
        } else {
            std::fs::write(&target, &bytes)
        };
        result
            .map_err(|e| ah_domain::Error::Storage(format!("writing {}: {e}", target.display())))?;
        copied += 1;
    }
    Ok(copied)
}

impl BackupStore for FsBackupStore {
    fn export_to(&self, dest: &Path) -> Result<usize> {
        if !self.root.is_dir() {
            return Ok(0);
        }
        copy_tree(&self.root, dest, false)
    }

    fn import_from(&self, src: &Path) -> Result<usize> {
        if !src.is_dir() {
            return Err(Self::storage(format!(
                "`{}` is not a folder",
                src.display()
            )));
        }
        copy_tree(src, &self.root, true)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ah-backup-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn export_and_import_round_trip() {
        let root = temp("root");
        let dest = temp("dest");
        std::fs::create_dir_all(root.join("themes/plum")).expect("mkdir");
        std::fs::write(root.join("settings.toml"), "language = \"zh\"\n").expect("write");
        std::fs::write(root.join("themes/plum/theme.toml"), "id = \"plum\"\n").expect("write");

        let store = FsBackupStore::new(root.clone());
        assert_eq!(store.export_to(&dest).expect("export"), 2);
        assert!(dest.join("themes/plum/theme.toml").is_file());

        // Wipe the config tree, then restore it from the backup.
        std::fs::remove_dir_all(&root).expect("wipe");
        assert_eq!(store.import_from(&dest).expect("import"), 2);
        assert_eq!(
            std::fs::read_to_string(root.join("settings.toml")).expect("read"),
            "language = \"zh\"\n"
        );
        // A second restore keeps a `.bak` of what it replaces.
        std::fs::write(root.join("settings.toml"), "language = \"en\"\n").expect("edit");
        assert_eq!(store.import_from(&dest).expect("import again"), 2);
        assert!(root.join("settings.bak").exists());
        let _ = std::fs::remove_dir_all(&root);
        let _ = std::fs::remove_dir_all(&dest);
    }

    #[test]
    fn missing_source_is_reported() {
        let root = temp("missing");
        let store = FsBackupStore::new(root.clone());
        assert!(store.import_from(&root.join("nope")).is_err());
        // Exporting an empty (non-existent) root is a no-op, not an error.
        assert_eq!(store.export_to(&temp("empty-dest")).expect("export"), 0);
    }
}
