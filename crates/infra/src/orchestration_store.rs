//! TOML-file-backed orchestration plan store (`orchestrations.toml`,
//! atomic + backup). The on-disk shape is `[[plans]]`.

use std::path::PathBuf;

use ah_domain::{OrchestrationPlan, Result};
use ah_ports::OrchestrationStore;

use crate::fs_util::{read_toml, write_toml_atomic};

#[derive(Debug, Default, serde::Deserialize, serde::Serialize)]
struct PlanFile {
    #[serde(default)]
    plans: Vec<OrchestrationPlan>,
}

pub struct TomlOrchestrationStore {
    path: PathBuf,
}

impl TomlOrchestrationStore {
    #[must_use]
    pub fn new(path: PathBuf) -> Self {
        Self { path }
    }
}

impl OrchestrationStore for TomlOrchestrationStore {
    fn load(&self) -> Result<Vec<OrchestrationPlan>> {
        match read_toml::<PlanFile>(&self.path) {
            Ok(Some(file)) => Ok(file.plans),
            Ok(None) => Ok(Vec::new()),
            Err(e) => Err(ah_domain::Error::Storage(e)),
        }
    }

    fn save(&self, plans: &[OrchestrationPlan]) -> Result<()> {
        let file = PlanFile {
            plans: plans.to_vec(),
        };
        write_toml_atomic(&self.path, &file).map_err(|e| ah_domain::Error::Storage(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_domain::{KernelId, OrchestrationTask};

    #[test]
    fn plans_round_trip_and_default_empty() {
        let dir = std::env::temp_dir().join(format!("ah-plans-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let store = TomlOrchestrationStore::new(dir.join("orchestrations.toml"));
        assert_eq!(store.load().expect("empty load").len(), 0);
        store
            .save(&[OrchestrationPlan {
                id: "demo".into(),
                name: "Demo".into(),
                cwd: PathBuf::from("/tmp/repo"),
                tasks: vec![OrchestrationTask {
                    id: "a".into(),
                    title: "Task A".into(),
                    kernel: KernelId::new("pi"),
                    prompt: "do it".into(),
                    isolate: true,
                    depends_on: vec!["a".into()],
                    role: "coder".into(),
                }],
                created_at: 42,
                max_cost_usd: 1.5,
                fix_rounds: 2,
            }])
            .expect("save");
        let loaded = store.load().expect("load");
        assert_eq!(loaded.len(), 1);
        assert_eq!(loaded[0].tasks[0].kernel.0, "pi");
        assert!(loaded[0].tasks[0].isolate);
        assert_eq!(loaded[0].tasks[0].depends_on, vec!["a".to_owned()]);
        assert_eq!(loaded[0].tasks[0].role, "coder");
        assert!((loaded[0].max_cost_usd - 1.5).abs() < 1e-9);
        assert_eq!(loaded[0].fix_rounds, 2);
        // A second save keeps a backup of the previous file.
        store.save(&loaded).expect("resave");
        assert!(dir.join("orchestrations.bak").exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
