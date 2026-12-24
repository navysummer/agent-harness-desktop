//! Ports: persistence of provider profiles and secret storage.

use ah_domain::{KernelId, KernelProviders, Result};

/// Loads and saves the provider profile sets, one file per kernel.
///
/// Implementations must persist atomically (temp file + rename) and keep a
/// backup before replacing (ADR-0003). Secrets are never persisted here.
pub trait ConfigStore: Send + Sync {
    fn load_kernel_providers(&self, kernel: &KernelId) -> Result<KernelProviders>;

    fn save_kernel_providers(&self, kernel: &KernelId, providers: &KernelProviders) -> Result<()>;
}

/// Stores API secrets in the OS keyring (Keychain / Credential Manager /
/// Secret Service). JSON config files only ever hold the reference key.
pub trait SecretStore: Send + Sync {
    fn get(&self, key_ref: &str) -> Result<Option<String>>;

    fn set(&self, key_ref: &str, secret: &str) -> Result<()>;

    fn delete(&self, key_ref: &str) -> Result<()>;
}
