//! JSON-file-backed prompt template store (atomic + backup).

use std::path::PathBuf;

use ah_domain::{PromptTemplate, Result};
use ah_ports::PromptStore;

use crate::fs_util::{atomic_write_with_backup, read_optional};

pub struct JsonPromptStore {
    path: PathBuf,
}

impl JsonPromptStore {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl PromptStore for JsonPromptStore {
    fn load(&self) -> Result<Vec<PromptTemplate>> {
        let Some(bytes) =
            read_optional(&self.path).map_err(|e| ah_domain::Error::Storage(e.to_string()))?
        else {
            return Ok(Vec::new());
        };
        serde_json::from_slice(&bytes)
            .map_err(|e| ah_domain::Error::Storage(format!("parsing prompts: {e}")))
    }

    fn save(&self, prompts: &[PromptTemplate]) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(prompts)
            .map_err(|e| ah_domain::Error::Storage(format!("serializing prompts: {e}")))?;
        atomic_write_with_backup(&self.path, &bytes)
            .map_err(|e| ah_domain::Error::Storage(e.to_string()))
    }
}

#[test]
fn prompts_round_trip_and_default_empty() {
    let dir = std::env::temp_dir().join(format!("ah-prompts-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = JsonPromptStore::new(dir.join("prompts.json"));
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
