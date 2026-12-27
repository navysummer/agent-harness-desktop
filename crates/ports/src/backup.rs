//! Port: whole-config-folder backup (export / import).

use std::path::Path;

use ah_domain::Result;

/// Copies the app's config tree to/from a user-picked folder.
///
/// Only configuration lives here (TOML files, themes, pets, checkpoints, the
/// run journal); secrets stay in the OS keyring and are never part of a
/// backup.
pub trait BackupStore: Send + Sync {
    /// Copies the config tree into `dest` (created when missing) and returns
    /// the number of files written.
    fn export_to(&self, dest: &Path) -> Result<usize>;

    /// Restores files from `src` into the config root (atomic, `.bak` kept)
    /// and returns the number of files restored.
    fn import_from(&self, src: &Path) -> Result<usize>;
}
