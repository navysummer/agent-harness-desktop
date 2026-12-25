//! Provider switching use case (cc-switch style): manage named profiles per
//! kernel and activate one of them into the kernel's native config.

use std::sync::Arc;

use ah_domain::{Error, KernelId, KernelProviders, ProviderProfile, Result};
use ah_ports::{ConfigStore, SecretStore};
use tracing::instrument;

pub struct ProviderService {
    config: Arc<dyn ConfigStore>,
    secrets: Arc<dyn SecretStore>,
}

impl ProviderService {
    #[must_use]
    pub fn new(config: Arc<dyn ConfigStore>, secrets: Arc<dyn SecretStore>) -> Self {
        Self { config, secrets }
    }

    /// Lists the profiles persisted for a kernel (empty when none yet).
    #[instrument(skip(self), name = "providers.list", fields(kernel = %kernel))]
    pub fn list(&self, kernel: &KernelId) -> Result<KernelProviders> {
        self.config.load_kernel_providers(kernel)
    }

    /// Adds a profile; a non-empty `api_key` is stored in the keyring under
    /// the profile's reference, never in the JSON store.
    #[instrument(skip(self, api_key), name = "providers.add", fields(kernel = %kernel))]
    pub fn add(
        &self,
        kernel: &KernelId,
        mut profile: ProviderProfile,
        api_key: Option<&str>,
    ) -> Result<KernelProviders> {
        profile.validate()?;
        profile.api_key_ref = format!("ah/{}/{}", kernel.0, profile.id);
        if let Some(key) = api_key.filter(|key| !key.trim().is_empty()) {
            // `!command`/`$ENV` forms are non-secret expressions: keep them
            // verbatim instead of putting them into the keyring.
            if key.trim_start().starts_with('!') {
                key.trim().clone_into(&mut profile.api_key_expr);
                profile.api_key_ref = String::new();
            } else {
                self.secrets.set(&profile.api_key_ref, key)?;
            }
        }
        let mut set = self.config.load_kernel_providers(kernel)?;
        if set.profiles.iter().any(|p| p.id == profile.id) {
            return Err(Error::InvalidProfile(format!(
                "profile id `{}` already exists for kernel `{}`",
                profile.id, kernel
            )));
        }
        profile.updated_at = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0)),
        );
        set.profiles.push(profile);
        self.config.save_kernel_providers(kernel, &set)?;
        Ok(set)
    }

    /// Updates an existing profile in place (same id); a non-empty
    /// `api_key` rotates the keyring secret.
    #[instrument(skip(self, api_key), name = "providers.update", fields(kernel = %kernel))]
    pub fn update(
        &self,
        kernel: &KernelId,
        mut profile: ProviderProfile,
        api_key: Option<&str>,
    ) -> Result<KernelProviders> {
        profile.validate()?;
        let mut set = self.config.load_kernel_providers(kernel)?;
        profile.api_key_ref = format!("ah/{}/{}", kernel.0, profile.id);
        if let Some(key) = api_key.filter(|key| !key.trim().is_empty())
            && key.trim_start().starts_with('!')
        {
            key.trim().clone_into(&mut profile.api_key_expr);
            profile.api_key_ref = String::new();
        } else if api_key.is_some_and(|key| !key.trim().is_empty()) {
            self.secrets
                .set(&profile.api_key_ref, api_key.expect("checked above"))?;
            profile.api_key_expr = String::new();
        } else if let Some(old) = set.profiles.iter().find(|p| p.id == profile.id) {
            // No new key: keep whatever expression the profile already had.
            old.api_key_expr.clone_into(&mut profile.api_key_expr);
        }
        let position = set
            .profiles
            .iter()
            .position(|p| p.id == profile.id)
            .ok_or_else(|| Error::UnknownProvider(profile.id.clone(), kernel.0.clone()))?;
        profile.updated_at = Some(
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0)),
        );
        set.profiles[position] = profile;
        self.config.save_kernel_providers(kernel, &set)?;
        Ok(set)
    }
    pub fn activate(&self, kernel: &KernelId, profile_id: &str) -> Result<KernelProviders> {
        let mut set = self.config.load_kernel_providers(kernel)?;
        set.activate(profile_id)?;
        self.config.save_kernel_providers(kernel, &set)?;
        tracing::info!(kernel = %kernel, profile = %profile_id, "provider activated");
        Ok(set)
    }

    /// Removes a profile; removing the active one leaves the kernel with no
    /// active profile (surfaced in the UI rather than silently re-picking).
    #[instrument(skip(self), name = "providers.remove", fields(kernel = %kernel))]
    pub fn remove(&self, kernel: &KernelId, profile_id: &str) -> Result<KernelProviders> {
        let mut set = self.config.load_kernel_providers(kernel)?;
        let before = set.profiles.len();
        set.profiles.retain(|p| p.id != profile_id);
        if set.profiles.len() == before {
            return Err(Error::UnknownProvider(
                profile_id.to_string(),
                kernel.0.clone(),
            ));
        }
        let _ = self
            .secrets
            .delete(&format!("ah/{}/{}", kernel.0, profile_id));
        self.config.save_kernel_providers(kernel, &set)?;
        Ok(set)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_ports::{ConfigStore, SecretStore};

    struct NoopSecretStore;

    impl SecretStore for NoopSecretStore {
        fn get(&self, _key_ref: &str) -> ah_domain::Result<Option<String>> {
            Ok(None)
        }
        fn set(&self, _key_ref: &str, _secret: &str) -> ah_domain::Result<()> {
            Ok(())
        }
        fn delete(&self, _key_ref: &str) -> ah_domain::Result<()> {
            Ok(())
        }
    }

    struct MemStore(std::sync::Mutex<std::collections::HashMap<String, KernelProviders>>);

    impl MemStore {
        fn new() -> Self {
            Self(std::sync::Mutex::new(std::collections::HashMap::new()))
        }
    }

    impl ConfigStore for MemStore {
        fn load_kernel_providers(&self, kernel: &KernelId) -> Result<KernelProviders> {
            Ok(self
                .0
                .lock()
                .expect("lock")
                .get(&kernel.0)
                .cloned()
                .unwrap_or_else(|| KernelProviders::new(kernel.0.clone())))
        }
        fn save_kernel_providers(
            &self,
            kernel: &KernelId,
            providers: &KernelProviders,
        ) -> Result<()> {
            self.0
                .lock()
                .expect("lock")
                .insert(kernel.0.clone(), providers.clone());
            Ok(())
        }
    }

    fn service() -> ProviderService {
        ProviderService::new(Arc::new(MemStore::new()), Arc::new(NoopSecretStore))
    }

    fn profile(id: &str) -> ProviderProfile {
        ProviderProfile {
            updated_at: None,
            id: id.into(),
            name: id.into(),
            base_url: "https://api.example.com".into(),
            api_key_ref: String::new(),
            api_key_expr: String::new(),
            model: "m".into(),
            notes: String::new(),
            active: false,
        }
    }

    #[test]
    fn add_then_activate_then_remove_roundtrip() {
        let kernel = KernelId::new("pi");
        let svc = service();
        svc.add(&kernel, profile("a"), None).expect("add a");
        svc.add(&kernel, profile("b"), Some("sk-test"))
            .expect("add b");
        assert!(
            svc.add(&kernel, profile("a"), None).is_err(),
            "duplicate id rejected"
        );

        let set = svc.activate(&kernel, "b").expect("activate");
        assert_eq!(set.active().map(|p| p.id.as_str()), Some("b"));

        let set = svc.remove(&kernel, "b").expect("remove");
        assert!(
            set.active().is_none(),
            "removing the active profile leaves none active"
        );
    }

    #[test]
    fn activate_unknown_profile_fails_without_write() {
        let kernel = KernelId::new("pi");
        let svc = service();
        assert!(matches!(
            svc.activate(&kernel, "ghost"),
            Err(Error::UnknownProvider(_, _))
        ));
    }

    #[test]
    fn bang_key_becomes_expression_not_secret() {
        let kernel = KernelId::new("pi");
        let svc = service();
        let mut profile = profile("cmd");
        profile.base_url = "https://x.example".into();
        svc.add(&kernel, profile, Some("!security fetch-key"))
            .expect("add");
        let set = svc.list(&kernel).expect("list");
        let stored = set.profiles.iter().find(|p| p.id == "cmd").expect("found");
        assert_eq!(stored.api_key_expr, "!security fetch-key");
        assert!(stored.api_key_ref.is_empty(), "no keyring ref for expr");
    }

    #[test]
    fn update_without_key_keeps_existing_expression() {
        let kernel = KernelId::new("pi");
        let svc = service();
        let mut profile = profile("cmd");
        profile.base_url = "https://x.example".into();
        svc.add(&kernel, profile, Some("!security fetch-key"))
            .expect("add");
        let mut edited = svc
            .list(&kernel)
            .expect("list")
            .profiles
            .into_iter()
            .find(|p| p.id == "cmd")
            .expect("found");
        edited.model = "m2".into();
        svc.update(&kernel, edited, None).expect("update");
        let set = svc.list(&kernel).expect("list");
        let stored = set.profiles.iter().find(|p| p.id == "cmd").expect("found");
        assert_eq!(stored.model, "m2");
        assert_eq!(stored.api_key_expr, "!security fetch-key");
    }
}
