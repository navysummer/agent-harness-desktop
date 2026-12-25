//! JSON-file-backed UI settings (settings.json under the config root).

use std::path::PathBuf;

use ah_domain::Result;
use ah_ports::UiSettingsStore;

use crate::fs_util::{atomic_write_with_backup, read_optional};

#[derive(Default, serde::Deserialize, serde::Serialize)]
struct Settings {
    #[serde(default)]
    language: String,
    #[serde(default)]
    tools_allowlist: String,
}

pub struct JsonSettingsStore {
    path: PathBuf,
}

impl JsonSettingsStore {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }

    fn read(&self) -> Settings {
        read_optional(&self.path)
            .ok()
            .flatten()
            .and_then(|bytes| serde_json::from_slice(&bytes).ok())
            .unwrap_or_default()
    }

    fn write(&self, settings: &Settings) -> Result<()> {
        let bytes = serde_json::to_vec_pretty(settings)
            .map_err(|e| ah_domain::Error::Storage(e.to_string()))?;
        atomic_write_with_backup(&self.path, &bytes)
            .map_err(|e| ah_domain::Error::Storage(e.to_string()))
    }
}

impl UiSettingsStore for JsonSettingsStore {
    fn language(&self) -> String {
        let language = self.read().language;
        if language.is_empty() {
            "zh".to_owned()
        } else {
            language
        }
    }

    fn set_language(&self, language: &str) -> Result<()> {
        let mut settings = self.read();
        language.clone_into(&mut settings.language);
        self.write(&settings)
    }

    fn tools_allowlist(&self) -> String {
        self.read().tools_allowlist
    }

    fn set_tools_allowlist(&self, allowlist: &str) -> Result<()> {
        let mut settings = self.read();
        allowlist
            .trim()
            .to_owned()
            .clone_into(&mut settings.tools_allowlist);
        self.write(&settings)
    }
}

#[test]
fn language_round_trips() {
    let dir = std::env::temp_dir().join(format!("ah-settings-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let store = JsonSettingsStore::new(dir.join("settings.json"));
    assert_eq!(store.language(), "zh");
    store.set_language("en").unwrap();
    assert_eq!(store.language(), "en");
    assert_eq!(store.tools_allowlist(), "");
    store.set_tools_allowlist("read,edit").unwrap();
    assert_eq!(store.tools_allowlist(), "read,edit");
    let _ = std::fs::remove_dir_all(&dir);
}
