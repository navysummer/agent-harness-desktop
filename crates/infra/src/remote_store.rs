//! TOML-file-backed remote host store (`remote.toml`, atomic + backup).
//! Pairing tokens live in the keyring, never in this file.

use std::path::PathBuf;

use ah_domain::{RemoteHost, Result};
use ah_ports::RemoteHostStore;

use crate::fs_util::{read_toml, write_toml_atomic};

#[derive(Debug, Default, serde::Deserialize, serde::Serialize)]
struct HostFile {
    #[serde(default)]
    hosts: Vec<RemoteHost>,
}

pub struct TomlRemoteHostStore {
    path: PathBuf,
}

impl TomlRemoteHostStore {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl RemoteHostStore for TomlRemoteHostStore {
    fn load(&self) -> Result<Vec<RemoteHost>> {
        match read_toml::<HostFile>(&self.path) {
            Ok(Some(file)) => Ok(file.hosts),
            Ok(None) => Ok(Vec::new()),
            Err(e) => Err(ah_domain::Error::Storage(e)),
        }
    }

    fn save(&self, hosts: &[RemoteHost]) -> Result<()> {
        let file = HostFile {
            hosts: hosts.to_vec(),
        };
        write_toml_atomic(&self.path, &file).map_err(|e| ah_domain::Error::Storage(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hosts_round_trip_and_default_empty() {
        let dir = std::env::temp_dir().join(format!("ah-remote-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = TomlRemoteHostStore::new(dir.join("remote.toml"));
        assert_eq!(store.load().expect("empty load").len(), 0);
        store
            .save(&[RemoteHost {
                id: "box".into(),
                name: "Build Box".into(),
                address: "http://box.local:7788".into(),
                token_ref: "ah/remote/box".into(),
                paired_at: 7,
                last_seen: Some(9),
                remote_version: "0.1.0".into(),
                kernels: vec!["pi".into()],
            }])
            .expect("save");
        let loaded = store.load().expect("load");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].address, "http://box.local:7788");
        assert_eq!(loaded[0].kernels, vec!["pi".to_owned()]);
        // A second save keeps a backup of the previous file.
        store.save(&loaded).expect("resave");
        assert!(dir.join("remote.bak").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
