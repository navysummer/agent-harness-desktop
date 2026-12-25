//! Prompt template use cases (P1.5).

use std::sync::Arc;

use ah_domain::{PromptTemplate, Result};
use ah_ports::PromptStore;
use tracing::instrument;

pub struct PromptService {
    store: Arc<dyn PromptStore>,
}

impl PromptService {
    #[must_use]
    pub fn new(store: Arc<dyn PromptStore>) -> Self {
        Self { store }
    }

    #[must_use]
    pub fn list(&self) -> Vec<PromptTemplate> {
        self.store.load().unwrap_or_default()
    }

    /// Inserts or updates by id; returns the new list.
    #[instrument(skip(self, template), name = "prompts.upsert")]
    pub fn upsert(&self, template: PromptTemplate) -> Result<Vec<PromptTemplate>> {
        template
            .validate()
            .map_err(ah_domain::Error::InvalidProfile)?;
        let mut prompts = self.store.load()?;
        if let Some(slot) = prompts.iter_mut().find(|p| p.id == template.id) {
            *slot = template;
        } else {
            prompts.push(template);
        }
        self.store.save(&prompts)?;
        Ok(prompts)
    }

    #[instrument(skip(self), name = "prompts.remove")]
    pub fn remove(&self, id: &str) -> Result<Vec<PromptTemplate>> {
        let mut prompts = self.store.load()?;
        prompts.retain(|p| p.id != id);
        self.store.save(&prompts)?;
        Ok(prompts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_ports::PromptStore;
    use std::sync::Mutex;

    struct MemStore(Mutex<Vec<PromptTemplate>>);
    impl PromptStore for MemStore {
        fn load(&self) -> Result<Vec<PromptTemplate>> {
            Ok(self.0.lock().unwrap().clone())
        }
        fn save(&self, prompts: &[PromptTemplate]) -> Result<()> {
            *self.0.lock().unwrap() = prompts.to_vec();
            Ok(())
        }
    }

    fn template(id: &str) -> PromptTemplate {
        PromptTemplate {
            id: id.into(),
            name: id.into(),
            text: format!("text of {id}"),
        }
    }

    #[test]
    fn upsert_then_remove_round_trip() {
        let service = PromptService::new(Arc::new(MemStore(Mutex::new(Vec::new()))));
        service.upsert(template("a")).unwrap();
        service.upsert(template("b")).unwrap();
        service.upsert(template("a")).unwrap(); // update in place
        assert_eq!(service.list().len(), 2);
        service.remove("a").unwrap();
        assert_eq!(service.list().len(), 1);
        assert_eq!(service.list()[0].id, "b");
        assert!(service.upsert(template("")).is_err(), "empty id rejected");
    }
}
