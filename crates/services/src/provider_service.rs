//! Provider use cases (cc-switch style), app-level.
//!
//! Providers belong to the application, not to a kernel: one book holds every
//! profile and "authorizing" a provider writes it into the selected kernels'
//! native config (`KernelService::authorize_provider`). The keyring reference
//! is `ah/app/<id>`, so the same profile can be authorized into several
//! kernels without duplicating the secret.

use std::sync::Arc;

use ah_domain::{Error, KernelId, KernelProviders, ProviderBook, ProviderProfile, Result};
use ah_ports::{ProviderBookStore, SecretStore};
use tracing::instrument;

/// Keyring reference of an app-level provider.
#[must_use]
pub fn provider_key_ref(id: &str) -> String {
    format!("ah/app/{id}")
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
}

pub struct ProviderService {
    book: Arc<dyn ProviderBookStore>,
    secrets: Arc<dyn SecretStore>,
}

impl ProviderService {
    #[must_use]
    pub fn new(book: Arc<dyn ProviderBookStore>, secrets: Arc<dyn SecretStore>) -> Self {
        Self { book, secrets }
    }

    /// The whole app-level book.
    pub fn book(&self) -> Result<ProviderBook> {
        self.book.load_book()
    }

    /// Lists the app's profiles as a kernel-shaped set (the UI table is
    /// kernel-independent; `kernel` only labels the result).
    #[instrument(skip(self), name = "providers.list", fields(kernel = %kernel))]
    pub fn list(&self, kernel: &KernelId) -> Result<KernelProviders> {
        let book = self.book.load_book()?;
        Ok(KernelProviders {
            kernel: kernel.0.clone(),
            profiles: book.profiles,
        })
    }

    /// Adds a profile; a non-empty `api_key` is stored in the keyring under
    /// the profile's reference, never in the TOML file.
    #[instrument(skip(self, api_key), name = "providers.add")]
    pub fn add(
        &self,
        kernel: &KernelId,
        mut profile: ProviderProfile,
        api_key: Option<&str>,
    ) -> Result<KernelProviders> {
        profile.validate()?;
        profile.api_key_ref = provider_key_ref(&profile.id);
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
        let mut book = self.book.load_book()?;
        if book.find(&profile.id).is_some() {
            return Err(Error::InvalidProfile(format!(
                "profile id `{}` already exists",
                profile.id
            )));
        }
        profile.updated_at = Some(now_ms());
        book.upsert(profile)?;
        self.book.save_book(&book)?;
        self.list(kernel)
    }

    /// Updates an existing profile in place (same id); a non-empty
    /// `api_key` rotates the keyring secret.
    #[instrument(skip(self, api_key), name = "providers.update")]
    pub fn update(
        &self,
        kernel: &KernelId,
        mut profile: ProviderProfile,
        api_key: Option<&str>,
    ) -> Result<KernelProviders> {
        profile.validate()?;
        let mut book = self.book.load_book()?;
        let existing = book
            .find(&profile.id)
            .cloned()
            .ok_or_else(|| Error::UnknownProvider(profile.id.clone(), "app".to_owned()))?;
        profile.api_key_ref = provider_key_ref(&profile.id);
        if let Some(key) = api_key.filter(|key| !key.trim().is_empty()) {
            if key.trim_start().starts_with('!') {
                key.trim().clone_into(&mut profile.api_key_expr);
                profile.api_key_ref = String::new();
            } else {
                self.secrets.set(&profile.api_key_ref, key)?;
                profile.api_key_expr = String::new();
            }
        } else {
            // No new key: keep whatever expression/key reference it had.
            existing.api_key_expr.clone_into(&mut profile.api_key_expr);
            if profile.api_key_expr.is_empty() {
                profile.api_key_ref = existing.api_key_ref;
            }
        }
        profile.updated_at = Some(now_ms());
        book.upsert(profile)?;
        self.book.save_book(&book)?;
        self.list(kernel)
    }

    /// Marks one profile as the active app-level provider.
    #[instrument(skip(self), name = "providers.activate")]
    pub fn activate(&self, kernel: &KernelId, profile_id: &str) -> Result<KernelProviders> {
        let mut book = self.book.load_book()?;
        book.activate(profile_id)?;
        self.book.save_book(&book)?;
        tracing::info!(profile = %profile_id, "app provider activated");
        self.list(kernel)
    }

    /// Removes a profile and its keyring secret.
    #[instrument(skip(self), name = "providers.remove")]
    pub fn remove(&self, kernel: &KernelId, profile_id: &str) -> Result<KernelProviders> {
        let mut book = self.book.load_book()?;
        book.remove(profile_id)?;
        let _ = self.secrets.delete(&provider_key_ref(profile_id));
        self.book.save_book(&book)?;
        self.list(kernel)
    }

    /// Records which kernels a profile was authorized into (table badge).
    pub fn record_authorization(&self, profile_id: &str, kernels: &[KernelId]) -> Result<()> {
        let mut book = self.book.load_book()?;
        if book.find(profile_id).is_none() {
            return Err(Error::UnknownProvider(
                profile_id.to_owned(),
                "app".to_owned(),
            ));
        }
        let ids: Vec<String> = kernels.iter().map(|kernel| kernel.0.clone()).collect();
        book.record_authorization(profile_id, &ids);
        self.book.save_book(&book)
    }

    /// Profile id -> kernels it has been authorized into.
    #[must_use]
    pub fn authorizations(&self) -> std::collections::BTreeMap<String, Vec<String>> {
        self.book.load_book().map_or_else(
            |_| std::collections::BTreeMap::new(),
            |book| book.authorized,
        )
    }

    /// Credentials of one profile for a voice session (设置 → 实时语音 的
    /// 「服务账号」): `(endpoint, api_key)` when the profile exists, `None`
    /// when the id is unknown. Mirrors pi-harness, where a voice session may
    /// borrow a configured provider's endpoint and key.
    pub fn credentials(&self, profile_id: &str) -> Result<Option<(String, Option<String>)>> {
        let Some(profile) = self
            .book()?
            .profiles
            .into_iter()
            .find(|profile| profile.id == profile_id)
        else {
            return Ok(None);
        };
        let key = self.api_key(&profile).unwrap_or(None);
        Ok(Some((profile.base_url, key)))
    }

    /// Keyring value of a profile (never logged).
    pub fn api_key(&self, profile: &ProviderProfile) -> Result<Option<String>> {
        if profile.api_key_ref.is_empty() {
            return Ok(None);
        }
        self.secrets.get(&profile.api_key_ref)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_ports::SecretStore;
    use std::collections::HashMap;
    use std::sync::Mutex;

    #[derive(Default)]
    struct MemBook(Mutex<ProviderBook>);

    impl ProviderBookStore for MemBook {
        fn load_book(&self) -> Result<ProviderBook> {
            Ok(self.0.lock().expect("lock").clone())
        }

        fn save_book(&self, book: &ProviderBook) -> Result<()> {
            *self.0.lock().expect("lock") = book.clone();
            Ok(())
        }
    }

    #[derive(Default)]
    struct MemSecrets(Mutex<HashMap<String, String>>);

    impl SecretStore for MemSecrets {
        fn get(&self, key_ref: &str) -> Result<Option<String>> {
            Ok(self.0.lock().expect("lock").get(key_ref).cloned())
        }

        fn set(&self, key_ref: &str, secret: &str) -> Result<()> {
            self.0
                .lock()
                .expect("lock")
                .insert(key_ref.to_owned(), secret.to_owned());
            Ok(())
        }

        fn delete(&self, key_ref: &str) -> Result<()> {
            self.0.lock().expect("lock").remove(key_ref);
            Ok(())
        }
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

    fn service() -> ProviderService {
        ProviderService::new(
            Arc::new(MemBook::default()),
            Arc::new(MemSecrets::default()),
        )
    }

    fn kernel() -> KernelId {
        KernelId::new("pi")
    }

    #[test]
    fn add_update_activate_and_remove_share_one_book() {
        let service = service();
        service
            .add(&kernel(), profile("a"), Some("sk-1"))
            .expect("add");
        let set = service.add(&kernel(), profile("b"), None).expect("add b");
        assert_eq!(set.profiles.len(), 2);

        let mut renamed = profile("a");
        renamed.name = "renamed".into();
        service
            .update(&kernel(), renamed, None)
            .expect("update keeps key");
        let stored = service.book().expect("book");
        let a = stored.find("a").expect("a");
        assert_eq!(a.name, "renamed");
        assert_eq!(a.api_key_ref, provider_key_ref("a"));

        service.activate(&kernel(), "b").expect("activate");
        assert_eq!(
            service.book().expect("book").active().map(|p| p.id.clone()),
            Some("b".to_owned())
        );

        service.remove(&kernel(), "b").expect("remove");
        assert_eq!(service.book().expect("book").profiles.len(), 1);
    }

    #[test]
    fn authorizations_are_recorded_and_survive_a_reload() {
        let service = service();
        service.add(&kernel(), profile("a"), None).expect("add");
        service
            .record_authorization("a", &[kernel(), KernelId::new("codex")])
            .expect("record");
        let map = service.authorizations();
        assert_eq!(
            map.get("a").map(Vec::as_slice),
            Some(&["codex".to_owned(), "pi".to_owned()][..])
        );
        // Removing the profile clears its authorizations.
        service.remove(&kernel(), "a").expect("remove");
        assert!(!service.authorizations().contains_key("a"));
    }

    #[test]
    fn duplicate_ids_are_rejected() {
        let service = service();
        service.add(&kernel(), profile("a"), None).expect("add");
        assert!(service.add(&kernel(), profile("a"), None).is_err());
    }

    #[test]
    fn voice_credentials_come_from_the_selected_profile() {
        let book = Arc::new(MemBook::default());
        let secrets = Arc::new(MemSecrets::default());
        let service = ProviderService::new(book, secrets);
        let kernel = KernelId::new("pi");
        service
            .add(
                &kernel,
                ProviderProfile {
                    id: "openai-voice".into(),
                    name: "OpenAI".into(),
                    base_url: "https://api.openai.com/v1".into(),
                    api_key_ref: String::new(),
                    api_key_expr: String::new(),
                    model: "gpt-realtime".into(),
                    notes: String::new(),
                    active: false,
                    updated_at: None,
                },
                Some("sk-voice"),
            )
            .expect("add");
        let (endpoint, key) = service
            .credentials("openai-voice")
            .expect("lookup")
            .expect("profile exists");
        assert_eq!(endpoint, "https://api.openai.com/v1");
        assert_eq!(key.as_deref(), Some("sk-voice"));
        // An unknown account id is not an error, just no credentials.
        assert!(service.credentials("nope").expect("lookup").is_none());
    }

    #[test]
    fn expression_keys_skip_the_keyring() {
        let service = service();
        service
            .add(&kernel(), profile("a"), Some("!op read key"))
            .expect("add");
        let stored = service.book().expect("book");
        let a = stored.find("a").expect("a");
        assert_eq!(a.api_key_expr, "!op read key");
        assert_eq!(a.api_key_ref, "");
    }

    #[test]
    fn secrets_round_trip_through_the_keyring() {
        let service = service();
        service
            .add(&kernel(), profile("a"), Some("sk-secret"))
            .expect("add");
        let stored = service.book().expect("book");
        let a = stored.find("a").expect("a");
        assert_eq!(
            service.api_key(a).expect("key").as_deref(),
            Some("sk-secret")
        );
    }
}
