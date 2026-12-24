//! Secret storage. The OS-keyring implementation arrives with M1
//! (`keyring` crate); the in-memory store exists for tests and as the seam
//! the keyring backend plugs into.

use ah_domain::Result;
use ah_ports::SecretStore;
use std::collections::HashMap;
use std::sync::RwLock;
use tracing::instrument;

/// Non-persisting store: deterministic and side-effect free by design.
pub struct InMemorySecretStore {
    secrets: RwLock<HashMap<String, String>>,
}

impl InMemorySecretStore {
    #[must_use]
    pub fn new() -> Self {
        Self {
            secrets: RwLock::new(HashMap::new()),
        }
    }
}

impl Default for InMemorySecretStore {
    fn default() -> Self {
        Self::new()
    }
}

impl SecretStore for InMemorySecretStore {
    #[instrument(skip(self), name = "secrets.get")]
    fn get(&self, key_ref: &str) -> Result<Option<String>> {
        Ok(self
            .secrets
            .read()
            .expect("poisoned lock")
            .get(key_ref)
            .cloned())
    }

    #[instrument(skip(self, secret), name = "secrets.set")]
    fn set(&self, key_ref: &str, secret: &str) -> Result<()> {
        self.secrets
            .write()
            .expect("poisoned lock")
            .insert(key_ref.to_owned(), secret.to_owned());
        Ok(())
    }

    #[instrument(skip(self), name = "secrets.delete")]
    fn delete(&self, key_ref: &str) -> Result<()> {
        self.secrets.write().expect("poisoned lock").remove(key_ref);
        Ok(())
    }
}
