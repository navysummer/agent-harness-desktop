//! File-backed [`ah_ports::ConfigStore`]: one TOML file per kernel under
//! `<root>/providers/<kernel>.toml`, written atomically with a `.bak`
//! backup. Legacy `<kernel>.json` files are still readable.

use std::fs;
use std::path::PathBuf;

use ah_domain::{Error, KernelId, KernelProviders, Result};
use ah_ports::ConfigStore;
use tracing::instrument;

use crate::fs_util::{read_legacy_json, read_toml, write_toml_atomic};

pub struct FsConfigStore {
    root: PathBuf,
}

impl FsConfigStore {
    #[must_use]
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self { root: root.into() }
    }

    fn providers_dir(&self) -> PathBuf {
        self.root.join("providers")
    }

    fn file_for(&self, kernel: &KernelId) -> PathBuf {
        self.providers_dir().join(format!("{}.toml", kernel.0))
    }
}

impl ConfigStore for FsConfigStore {
    #[instrument(skip(self), name = "config.load", fields(kernel = %kernel))]
    fn load_kernel_providers(&self, kernel: &KernelId) -> Result<KernelProviders> {
        let path = self.file_for(kernel);
        match read_toml::<KernelProviders>(&path) {
            Ok(Some(set)) => Ok(set),
            Ok(None) => {
                Ok(read_legacy_json(&path)
                    .unwrap_or_else(|| KernelProviders::new(kernel.0.clone())))
            }
            Err(e) => Err(Error::InvalidProfile(e)),
        }
    }

    #[instrument(skip(self, providers), name = "config.save", fields(kernel = %kernel))]
    fn save_kernel_providers(&self, kernel: &KernelId, providers: &KernelProviders) -> Result<()> {
        providers.validate_for_kernel(kernel)?;
        let dir = self.providers_dir();
        fs::create_dir_all(&dir)
            .map_err(|e| Error::Storage(format!("creating {}: {e}", dir.display())))?;
        let path = self.file_for(kernel);
        // ADR-0003: temp file + fsync + rename, previous version kept as
        // `<stem>.bak` next to the file.
        write_toml_atomic(&path, providers)
            .map_err(|e| Error::Storage(format!("writing {}: {e}", path.display())))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_domain::ProviderProfile;

    fn profile(id: &str, active: bool) -> ProviderProfile {
        ProviderProfile {
            updated_at: None,
            id: id.into(),
            name: id.into(),
            base_url: "https://api.example.com".into(),
            api_key_ref: format!("keyring:{id}"),
            api_key_expr: String::new(),
            model: "default".into(),
            notes: String::new(),
            active,
        }
    }

    #[test]
    fn save_then_load_roundtrips_and_activates() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = FsConfigStore::new(dir.path());
        let kernel = KernelId::new("pi");

        let mut set = KernelProviders::new("pi");
        set.profiles = vec![profile("a", false), profile("b", false)];
        set.activate("b").expect("activate");
        store.save_kernel_providers(&kernel, &set).expect("save");

        let loaded = store.load_kernel_providers(&kernel).expect("load");
        assert_eq!(loaded, set);
        assert_eq!(loaded.active().map(|p| p.id.as_str()), Some("b"));
    }

    #[test]
    fn load_missing_kernel_returns_empty_set() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = FsConfigStore::new(dir.path());
        let loaded = store
            .load_kernel_providers(&KernelId::new("claude-code"))
            .expect("load");
        assert_eq!(loaded.profiles, [] as [ah_domain::ProviderProfile; 0]);
    }

    #[test]
    fn save_keeps_backup_of_previous_version() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = FsConfigStore::new(dir.path());
        let kernel = KernelId::new("pi");

        let mut v1 = KernelProviders::new("pi");
        v1.profiles = vec![profile("a", true)];
        store.save_kernel_providers(&kernel, &v1).expect("save v1");

        let mut v2 = KernelProviders::new("pi");
        v2.profiles = vec![profile("a", true), profile("b", false)];
        store.save_kernel_providers(&kernel, &v2).expect("save v2");

        // `atomic_write_with_backup` keeps the previous version next to the
        // file as `<stem>.bak`.
        let backup = store.file_for(&kernel).with_extension("bak");
        let backup_content = fs::read_to_string(&backup).expect("backup exists");
        assert!(
            !backup_content.contains("\"b\""),
            "backup holds v1 without profile b"
        );
    }

    #[test]
    fn save_rejects_kernel_mismatch() {
        let dir = tempfile::tempdir().expect("tempdir");
        let store = FsConfigStore::new(dir.path());
        let set = KernelProviders::new("claude-code");
        assert!(
            store
                .save_kernel_providers(&KernelId::new("pi"), &set)
                .is_err()
        );
    }
}
