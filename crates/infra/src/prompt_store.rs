//! TOML-file-backed prompt template store (`prompts.toml`, atomic + backup).
//!
//! The on-disk shape is `[[prompts]]` entries; a legacy `prompts.json`
//! (bare array) is still readable.

use std::path::PathBuf;

use ah_domain::{PromptTemplate, Result};
use ah_ports::PromptStore;

use crate::fs_util::{read_legacy_json, read_toml, write_toml_atomic};

/// TOML document shape: `[[prompts]]`.
#[derive(Debug, Default, serde::Deserialize, serde::Serialize)]
struct PromptFile {
    #[serde(default)]
    prompts: Vec<PromptTemplate>,
}

pub struct TomlPromptStore {
    path: PathBuf,
}

impl TomlPromptStore {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl PromptStore for TomlPromptStore {
    fn load(&self) -> Result<Vec<PromptTemplate>> {
        match read_toml::<PromptFile>(&self.path) {
            Ok(Some(file)) => Ok(file.prompts),
            Ok(None) => Ok(read_legacy_json::<Vec<PromptTemplate>>(&self.path).unwrap_or_default()),
            Err(e) => Err(ah_domain::Error::Storage(e)),
        }
    }

    fn save(&self, prompts: &[PromptTemplate]) -> Result<()> {
        let file = PromptFile {
            prompts: prompts.to_vec(),
        };
        write_toml_atomic(&self.path, &file).map_err(|e| ah_domain::Error::Storage(e.to_string()))
    }
}

#[test]
fn prompts_round_trip_and_default_empty() {
    let dir = std::env::temp_dir().join(format!("ah-prompts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = TomlPromptStore::new(dir.join("prompts.toml"));
    assert_eq!(store.load().unwrap().len(), 0);
    store
        .save(&[PromptTemplate {
            id: "review".into(),
            name: "Review".into(),
            text: "请审查当前 diff".into(),
        }])
        .unwrap();
    let loaded = store.load().unwrap();
    assert_eq!(loaded.len(), 1);
    assert_eq!(loaded[0].name, "Review");
    let _ = std::fs::remove_dir_all(&dir);
}
