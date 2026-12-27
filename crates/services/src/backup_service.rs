//! Backup use cases: export the config folder, restore it from a backup.

use std::path::Path;
use std::sync::Arc;

use ah_domain::Result;
use ah_ports::BackupStore;

pub struct BackupService {
    store: Arc<dyn BackupStore>,
}

impl BackupService {
    #[must_use]
    pub fn new(store: Arc<dyn BackupStore>) -> Self {
        Self { store }
    }

    /// Copies the config tree into `dest`; returns the file count.
    pub fn export_to(&self, dest: &Path) -> Result<usize> {
        self.store.export_to(dest)
    }

    /// Restores a backup folder into the config root; returns the file count.
    pub fn import_from(&self, src: &Path) -> Result<usize> {
        self.store.import_from(src)
    }
}
