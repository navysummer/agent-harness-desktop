//! OS keyring-backed [`ah_ports::SecretStore`] (M1 dependency, approved in
//! the plan): macOS Keychain, Windows Credential Manager, Linux Secret
//! Service.

use ah_domain::Result;
use ah_ports::SecretStore;
use tracing::instrument;

const SERVICE: &str = "agent-harness";

pub struct KeyringSecretStore;

impl KeyringSecretStore {
    #[must_use]
    pub fn new() -> Self {
        Self
    }
}

impl Default for KeyringSecretStore {
    fn default() -> Self {
        Self::new()
    }
}

fn entry(key_ref: &str) -> ah_domain::Result<keyring::Entry> {
    keyring::Entry::new(SERVICE, key_ref)
        .map_err(|e| ah_domain::Error::Storage(format!("keyring entry for `{key_ref}`: {e}")))
}

impl SecretStore for KeyringSecretStore {
    #[instrument(skip(self), name = "secrets.get")]
    fn get(&self, key_ref: &str) -> Result<Option<String>> {
        let entry = entry(key_ref)?;
        match entry.get_password() {
            Ok(secret) => Ok(Some(secret)),
            Err(keyring::Error::NoEntry) => Ok(None),
            Err(e) => Err(ah_domain::Error::Storage(format!(
                "keyring read for `{key_ref}`: {e}"
            ))),
        }
    }

    #[instrument(skip(self, secret), name = "secrets.set")]
    fn set(&self, key_ref: &str, secret: &str) -> Result<()> {
        let entry = entry(key_ref)?;
        // A stale entry makes set_password fail on some backends; upsert.
        let result = entry.set_password(secret);
        if let Err(keyring::Error::NoEntry) = result {
            tracing::debug!(key_ref, "keyring entry recreated after set failure");
            entry
                .set_password(secret)
                .map_err(|e| ah_domain::Error::Storage(format!("keyring set `{key_ref}`: {e}")))?;
            return Ok(());
        }
        result.map_err(|e| ah_domain::Error::Storage(format!("keyring set `{key_ref}`: {e}")))
    }

    #[instrument(skip(self), name = "secrets.delete")]
    fn delete(&self, key_ref: &str) -> Result<()> {
        let entry = entry(key_ref)?;
        match entry.delete_credential() {
            Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
            Err(e) => Err(ah_domain::Error::Storage(format!(
                "keyring delete `{key_ref}`: {e}"
            ))),
        }
    }
}
