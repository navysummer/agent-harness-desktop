//! File-backed [`ah_ports::ConfigStore`]: one JSON file per kernel under
//! `<root>/providers/<kernel>.json`, written atomically with a `.bak` backup.

use std::fs;
use std::io::Write;
use std::path::PathBuf;

use ah_domain::{Error, KernelId, KernelProviders, Result};
use ah_ports::ConfigStore;
use tracing::instrument;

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
        self.providers_dir().join(format!("{}.json", kernel.0))
    }
}

impl ConfigStore for FsConfigStore {
    #[instrument(skip(self), name = "config.load", fields(kernel = %kernel))]
    fn load_kernel_providers(&self, kernel: &KernelId) -> Result<KernelProviders> {
        let path = self.file_for(kernel);
        if !path.exists() {
            return Ok(KernelProviders::new(kernel.0.clone()));
        }
        let raw = fs::read(&path)
            .map_err(|e| Error::Storage(format!("reading {}: {e}", path.display())))?;
        serde_json::from_slice(&raw)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))
    }

    #[instrument(skip(self, providers), name = "config.save", fields(kernel = %kernel))]
    fn save_kernel_providers(&self, kernel: &KernelId, providers: &KernelProviders) -> Result<()> {
        providers.validate_for_kernel(kernel)?;
        let dir = self.providers_dir();
        fs::create_dir_all(&dir)
            .map_err(|e| Error::Storage(format!("creating {}: {e}", dir.display())))?;
        let path = self.file_for(kernel);

        // ADR-0003: never clobber without a backup; never write in place.
        if path.exists() {
            let backup = path.with_extension("json.bak");
            fs::copy(&path, &backup)
                .map_err(|e| Error::Storage(format!("backing up {}: {e}", path.display())))?;
        }

        let tmp = path.with_extension("json.tmp");
        {
            let payload = serde_json::to_vec_pretty(providers)
                .map_err(|e| Error::Storage(format!("serializing providers: {e}")))?;
            let mut f = fs::File::create(&tmp)
                .map_err(|e| Error::Storage(format!("creating {}: {e}", tmp.display())))?;
            f.write_all(payload.as_slice())
                .map_err(|e| Error::Storage(format!("writing {}: {e}", tmp.display())))?;
            f.sync_all()
                .map_err(|e| Error::Storage(format!("syncing {}: {e}", tmp.display())))?;
        }
        fs::rename(&tmp, &path)
            .map_err(|e| Error::Storage(format!("renaming into {}: {e}", path.display())))?;
        Ok(())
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

        let backup = store.file_for(&kernel).with_extension("json.bak");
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
