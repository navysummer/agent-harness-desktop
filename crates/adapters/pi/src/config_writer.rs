//! Writes a provider profile into Pi's native config (ADR-0003):
//!
//! - `models.json` gains/updates provider `ah-<profile-id>` with the base
//!   URL, API type and a `$ENV` API-key reference (plaintext keys are never
//!   written; the key itself goes to the keyring and is injected at spawn).
//! - `settings.json` gets `defaultProvider` / `defaultModel` pointed at the
//!   activated profile.
//!
//! Both files are JSON-merged with all other content preserved, written
//! atomically with a `.bak` backup.

use ah_domain::{Error, ProviderProfile, Result};
/// Environment variable name under which the app hands the activated
/// profile's API key to the Pi process. `models.json` refers to it as
/// `$<NAME>`.
#[must_use]
pub fn provider_env_name(profile_id: &str) -> String {
    let mut name = String::from("AH_PROVIDER_");
    for ch in profile_id.chars() {
        if ch.is_ascii_alphanumeric() {
            name.extend(ch.to_uppercase());
        } else {
            name.push('_');
        }
    }
    name
}

/// The API type used for app-managed providers. Pi supports
/// `openai-completions`, `openai-responses`, and `anthropic-messages`; the
/// profile records it in `notes` as `api:<value>` when it is not the
/// OpenAI-compatible default.
fn api_type_for(profile: &ProviderProfile) -> &'static str {
    for note in profile.notes.split(',') {
        let note = note.trim();
        if let Some(value) = note.strip_prefix("api:") {
            return match value {
                "anthropic-messages" => "anthropic-messages",
                "openai-responses" => "openai-responses",
                _ => "openai-completions",
            };
        }
    }
    "openai-completions"
}

/// Activates one profile across Pi's config files.
pub fn activate(
    agent_dir: &std::path::Path,
    profile: &ProviderProfile,
    api_key: Option<&str>,
) -> Result<()> {
    profile.validate()?;
    if profile.base_url.is_empty() {
        return Err(Error::InvalidProfile("base_url is empty".into()));
    }
    let env_name = provider_env_name(&profile.id);

    write_models_json(agent_dir, profile, &env_name)?;
    write_settings_json(agent_dir, profile)?;

    // The key never lands in config files; the caller stores it in the
    // keyring under the same reference the session spawner resolves.
    if let Some(key) = api_key {
        tracing::debug!(profile = %profile.id, "api key resolved for activation ({} bytes)", key.len());
    }
    Ok(())
}

fn write_models_json(
    agent_dir: &std::path::Path,
    profile: &ProviderProfile,
    env_name: &str,
) -> Result<()> {
    let path = agent_dir.join("models.json");
    let raw = ah_infra::read_optional(&path)
        .map_err(|e| Error::Storage(format!("reading {}: {e}", path.display())))?;
    let mut root: serde_json::Value = match raw {
        Some(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?,
        None => serde_json::json!({}),
    };

    let providers = root
        .as_object_mut()
        .ok_or_else(|| {
            Error::InvalidProfile(format!("{}: expected a JSON object", path.display()))
        })?
        .entry("providers")
        .or_insert_with(|| serde_json::json!({}));
    let providers = providers.as_object_mut().ok_or_else(|| {
        Error::InvalidProfile(format!("{}: `providers` must be an object", path.display()))
    })?;

    let provider_id = format!("ah-{}", profile.id);
    let mut entry = serde_json::json!({
        "baseUrl": profile.base_url,
        "api": api_type_for(profile),
        "apiKey": format!("${env_name}"),
    });
    if !profile.model.is_empty() {
        entry["models"] = serde_json::json!([{ "id": profile.model }]);
    }
    providers.insert(provider_id, entry);

    let bytes = serde_json::to_vec_pretty(&root)
        .map_err(|e| Error::Storage(format!("serializing models.json: {e}")))?;
    ah_infra::atomic_write_with_backup(&path, &bytes)
        .map_err(|e| Error::Storage(format!("writing {}: {e}", path.display())))
}

fn write_settings_json(agent_dir: &std::path::Path, profile: &ProviderProfile) -> Result<()> {
    let path = agent_dir.join("settings.json");
    let raw = ah_infra::read_optional(&path)
        .map_err(|e| Error::Storage(format!("reading {}: {e}", path.display())))?;
    let mut root: serde_json::Value = match raw {
        Some(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?,
        None => serde_json::json!({}),
    };

    let object = root.as_object_mut().ok_or_else(|| {
        Error::InvalidProfile(format!("{}: expected a JSON object", path.display()))
    })?;
    // Only the key fields a switch owns; every other setting is preserved
    // untouched (cc-switch behavior, plan §2.2 P0-4).
    object.insert(
        "defaultProvider".into(),
        serde_json::Value::String(format!("ah-{}", profile.id)),
    );
    if !profile.model.is_empty() {
        object.insert(
            "defaultModel".into(),
            serde_json::Value::String(profile.model.clone()),
        );
    }

    let bytes = serde_json::to_vec_pretty(&root)
        .map_err(|e| Error::Storage(format!("serializing settings.json: {e}")))?;
    ah_infra::atomic_write_with_backup(&path, &bytes)
        .map_err(|e| Error::Storage(format!("writing {}: {e}", path.display())))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile(id: &str, model: &str) -> ProviderProfile {
        ProviderProfile {
            id: id.into(),
            name: id.into(),
            base_url: "https://relay.example.com/v1".into(),
            api_key_ref: String::new(),
            model: model.into(),
            notes: String::new(),
            active: false,
        }
    }

    fn read_json(path: &std::path::Path) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(path).expect("file exists")).expect("valid json")
    }

    #[test]
    fn activates_profile_into_models_and_settings() {
        let dir = tempfile::tempdir().expect("tempdir");
        activate(
            dir.path(),
            &profile("relay-a", "gpt-6.2"),
            Some("sk-secret"),
        )
        .expect("activate");

        let models = read_json(&dir.path().join("models.json"));
        let entry = &models["providers"]["ah-relay-a"];
        assert_eq!(entry["baseUrl"], "https://relay.example.com/v1");
        assert_eq!(entry["api"], "openai-completions");
        assert_eq!(
            entry["apiKey"], "$AH_PROVIDER_RELAY_A",
            "key must be an env reference"
        );
        assert_eq!(entry["models"][0]["id"], "gpt-6.2");

        let settings = read_json(&dir.path().join("settings.json"));
        assert_eq!(settings["defaultProvider"], "ah-relay-a");
        assert_eq!(settings["defaultModel"], "gpt-6.2");

        let raw = std::fs::read_to_string(dir.path().join("models.json")).expect("raw");
        assert!(
            !raw.contains("sk-secret"),
            "plaintext key must never be written"
        );
    }

    #[test]
    fn preserves_unrelated_config_content() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::create_dir_all(dir.path()).expect("dir");
        std::fs::write(
            dir.path().join("settings.json"),
            br#"{"theme":"dark","defaultProvider":"old","defaultThinkingLevel":"high"}"#,
        )
        .expect("seed");
        std::fs::write(
            dir.path().join("models.json"),
            br#"{"providers":{"ollama":{"baseUrl":"http://localhost:11434/v1"}}}"#,
        )
        .expect("seed");

        activate(dir.path(), &profile("r", "m1"), None).expect("activate");

        let settings = read_json(&dir.path().join("settings.json"));
        assert_eq!(settings["theme"], "dark", "unrelated keys preserved");
        assert_eq!(settings["defaultThinkingLevel"], "high");
        assert_eq!(settings["defaultProvider"], "ah-r");

        let models = read_json(&dir.path().join("models.json"));
        assert!(
            models["providers"]["ollama"].is_object(),
            "existing providers kept"
        );
    }

    #[test]
    fn switch_between_profiles_replaces_key_fields_only() {
        let dir = tempfile::tempdir().expect("tempdir");
        activate(dir.path(), &profile("a", "m-a"), None).expect("activate a");
        activate(dir.path(), &profile("b", "m-b"), None).expect("activate b");

        let settings = read_json(&dir.path().join("settings.json"));
        assert_eq!(settings["defaultProvider"], "ah-b");
        assert_eq!(settings["defaultModel"], "m-b");

        let models = read_json(&dir.path().join("models.json"));
        assert!(
            models["providers"]["ah-a"].is_object(),
            "previous profile stays switchable"
        );
        assert!(models["providers"]["ah-b"].is_object());
    }

    #[test]
    fn rejects_invalid_profile_and_empty_base_url() {
        let dir = tempfile::tempdir().expect("tempdir");
        let mut bad = profile("x", "m");
        bad.base_url.clear();
        assert!(activate(dir.path(), &bad, None).is_err());
        let mut noname = profile("x", "m");
        noname.name = String::new();
        assert!(activate(dir.path(), &noname, None).is_err());
    }

    #[test]
    fn env_name_sanitizes_profile_id() {
        assert_eq!(provider_env_name("relay-a"), "AH_PROVIDER_RELAY_A");
        assert_eq!(provider_env_name("a b/c"), "AH_PROVIDER_A_B_C");
    }

    #[test]
    fn api_type_note_selects_protocol() {
        let mut p = profile("anthropic-via-relay", "claude-5");
        p.notes = "api:anthropic-messages".into();
        let dir = tempfile::tempdir().expect("tempdir");
        activate(dir.path(), &p, None).expect("activate");
        let models = read_json(&dir.path().join("models.json"));
        assert_eq!(
            models["providers"]["ah-anthropic-via-relay"]["api"],
            "anthropic-messages"
        );
    }
}
