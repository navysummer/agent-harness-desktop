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

// ------------------------------------------------------------- model registry

/// Models declared in `models.json` (all providers, file order).
pub fn read_config_models(agent_dir: &std::path::Path) -> Result<Vec<ah_domain::ModelSpec>> {
    let path = agent_dir.join("models.json");
    let Some(bytes) = ah_infra::read_optional(&path)
        .map_err(|e| Error::Storage(format!("reading {}: {e}", path.display())))?
    else {
        return Ok(Vec::new());
    };
    let root: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?;
    let mut models = Vec::new();
    if let Some(providers) = root.get("providers").and_then(serde_json::Value::as_object) {
        for (provider, entry) in providers {
            let Some(list) = entry.get("models").and_then(serde_json::Value::as_array) else {
                continue;
            };
            for model in list {
                let Some(id) = model.get("id").and_then(serde_json::Value::as_str) else {
                    continue;
                };
                models.push(spec_from(provider, model, id));
            }
        }
    }
    Ok(models)
}

fn spec_from(provider: &str, model: &serde_json::Value, id: &str) -> ah_domain::ModelSpec {
    ah_domain::ModelSpec {
        provider: provider.to_owned(),
        id: id.to_owned(),
        name: model
            .get("name")
            .and_then(serde_json::Value::as_str)
            .unwrap_or(id)
            .to_owned(),
        api: model
            .get("api")
            .and_then(serde_json::Value::as_str)
            .map(str::to_owned),
        reasoning: model
            .get("reasoning")
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false),
        vision: model
            .get("input")
            .and_then(serde_json::Value::as_array)
            .is_some_and(|inputs| inputs.iter().any(|input| input.as_str() == Some("image"))),
        context_window: model
            .get("contextWindow")
            .and_then(serde_json::Value::as_u64),
        max_tokens: model.get("maxTokens").and_then(serde_json::Value::as_u64),
    }
}

/// Adds or replaces one model entry under its provider, preserving every
/// other key in `models.json` (atomic + backup).
pub fn save_config_model(agent_dir: &std::path::Path, spec: &ah_domain::ModelSpec) -> Result<()> {
    spec.validate().map_err(Error::InvalidProfile)?;
    let path = agent_dir.join("models.json");
    let mut root = read_models_root(&path)?;
    let providers = root
        .as_object_mut()
        .ok_or_else(|| Error::InvalidProfile(format!("{}: expected an object", path.display())))?
        .entry("providers")
        .or_insert_with(|| serde_json::json!({}));
    let providers = providers.as_object_mut().ok_or_else(|| {
        Error::InvalidProfile(format!("{}: `providers` must be an object", path.display()))
    })?;
    let provider = providers.get_mut(&spec.provider).ok_or_else(|| {
        Error::InvalidProfile(format!(
            "provider `{}` is not configured in {}",
            spec.provider,
            path.display()
        ))
    })?;
    let provider = provider.as_object_mut().ok_or_else(|| {
        Error::InvalidProfile(format!(
            "{}: provider `{}` must be an object",
            path.display(),
            spec.provider
        ))
    })?;
    let list = provider
        .entry("models")
        .or_insert_with(|| serde_json::json!([]))
        .as_array_mut()
        .ok_or_else(|| {
            Error::InvalidProfile(format!("{}: `models` must be an array", path.display()))
        })?;

    let existing = list.iter_mut().find(|model| {
        model.get("id").and_then(serde_json::Value::as_str) == Some(spec.id.as_str())
    });
    match existing {
        Some(model) => {
            // Merge into the existing entry so kernel-only keys
            // (thinkingLevelMap, cost, …) survive an edit.
            if let Some(object) = model.as_object_mut() {
                object.insert("id".into(), serde_json::json!(spec.id));
                object.insert("name".into(), serde_json::json!(spec.name));
                object.insert("reasoning".into(), serde_json::json!(spec.reasoning));
                let mut inputs = vec![serde_json::json!("text")];
                if spec.vision {
                    inputs.push(serde_json::json!("image"));
                }
                object.insert("input".into(), serde_json::Value::Array(inputs));
                if let Some(context) = spec.context_window {
                    object.insert("contextWindow".into(), serde_json::json!(context));
                }
                if let Some(max) = spec.max_tokens {
                    object.insert("maxTokens".into(), serde_json::json!(max));
                }
                if let Some(api) = &spec.api {
                    object.insert("api".into(), serde_json::json!(api));
                }
            }
        }
        None => list.push(serde_json::json!({
            "id": spec.id,
            "name": spec.name,
            "reasoning": spec.reasoning,
            "input": if spec.vision { vec!["text", "image"] } else { vec!["text"] },
            "contextWindow": spec.context_window,
            "maxTokens": spec.max_tokens,
            "api": spec.api,
        })),
    }
    write_models_root(&path, &root)
}

/// Removes one model entry; unknown ids are reported so the UI can say why.
pub fn delete_config_model(agent_dir: &std::path::Path, provider: &str, id: &str) -> Result<()> {
    let path = agent_dir.join("models.json");
    let mut root = read_models_root(&path)?;
    let list = root
        .get_mut("providers")
        .and_then(|providers| providers.get_mut(provider))
        .and_then(|provider| provider.get_mut("models"))
        .and_then(serde_json::Value::as_array_mut)
        .ok_or_else(|| Error::Storage(format!("provider `{provider}` has no models")))?;
    let before = list.len();
    list.retain(|model| model.get("id").and_then(serde_json::Value::as_str) != Some(id));
    if list.len() == before {
        return Err(Error::Storage(format!(
            "model `{id}` does not exist under `{provider}`"
        )));
    }
    write_models_root(&path, &root)
}

fn read_models_root(path: &std::path::Path) -> Result<serde_json::Value> {
    let raw = ah_infra::read_optional(path)
        .map_err(|e| Error::Storage(format!("reading {}: {e}", path.display())))?;
    match raw {
        Some(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display()))),
        None => Ok(serde_json::json!({})),
    }
}

fn write_models_root(path: &std::path::Path, root: &serde_json::Value) -> Result<()> {
    let bytes = serde_json::to_vec_pretty(root)
        .map_err(|e| Error::Storage(format!("serializing models.json: {e}")))?;
    ah_infra::atomic_write_with_backup(path, &bytes)
        .map_err(|e| Error::Storage(format!("writing {}: {e}", path.display())))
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
    let key_value = if profile.api_key_expr.is_empty() {
        format!("${env_name}")
    } else {
        profile.api_key_expr.clone()
    };
    let mut entry = serde_json::json!({
        "baseUrl": profile.base_url,
        "api": api_type_for(profile),
        "apiKey": key_value,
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
            updated_at: None,
            id: id.into(),
            name: id.into(),
            base_url: "https://relay.example.com/v1".into(),
            api_key_ref: String::new(),
            api_key_expr: String::new(),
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

/// Writes the given model ids into `models.json` under the profile's
/// provider entry (`ah-<profile-id>`), creating that entry when missing.
/// Used by the provider dialog's "获取模型" flow.
pub fn write_provider_models(
    agent_dir: &std::path::Path,
    profile: &ProviderProfile,
    model_ids: &[String],
) -> Result<()> {
    let path = agent_dir.join("models.json");
    let mut root = read_models_root(&path)?;
    let env_name = provider_env_name(&profile.id);
    let provider_id = format!("ah-{}", profile.id);
    let providers = root
        .as_object_mut()
        .ok_or_else(|| Error::InvalidProfile(format!("{}: expected an object", path.display())))?
        .entry("providers")
        .or_insert_with(|| serde_json::json!({}));
    let providers = providers.as_object_mut().ok_or_else(|| {
        Error::InvalidProfile(format!("{}: `providers` must be an object", path.display()))
    })?;
    let entry = providers
        .entry(provider_id)
        .or_insert_with(|| serde_json::json!({}));
    if let Some(object) = entry.as_object_mut() {
        object.insert("baseUrl".into(), serde_json::json!(profile.base_url));
        object.insert("api".into(), serde_json::json!(api_type_for(profile)));
        let key_value = if profile.api_key_expr.is_empty() {
            format!("${env_name}")
        } else {
            profile.api_key_expr.clone()
        };
        object.insert("apiKey".into(), serde_json::json!(key_value));
        let existing = object
            .get("models")
            .and_then(serde_json::Value::as_array)
            .cloned()
            .unwrap_or_default();
        let mut list = existing;
        for id in model_ids {
            if !list
                .iter()
                .any(|m| m.get("id").and_then(serde_json::Value::as_str) == Some(id.as_str()))
            {
                list.push(serde_json::json!({ "id": id, "name": id }));
            }
        }
        object.insert("models".into(), serde_json::Value::Array(list));
    }
    write_models_root(&path, &root)
}

/// Reads providers the user configured directly in Pi's `models.json`.
/// Ids are prefixed with `native:` so callers can tell them from profiles
/// the app itself stores; the active one is marked from `settings.json`.
#[must_use]
/// Keeps non-secret key expressions (`!command`, `$ENV`) verbatim; plain
/// keys are never copied out of the native config (secrets stay out of
/// JSON per ADR-0002).
fn native_key_expr(entry: &serde_json::Value) -> String {
    entry
        .get("apiKey")
        .and_then(|v| v.as_str())
        .filter(|k| k.starts_with('!') || k.starts_with('$'))
        .unwrap_or_default()
        .to_owned()
}

/// Resolves the `mcp.json` for a scope: the agent dir for the kernel-wide
/// scope, `<project>/.agent-harness/mcp.json` for a project.
#[must_use]
pub fn mcp_file_for(
    agent_dir: &std::path::Path,
    project_dir: Option<&std::path::Path>,
) -> std::path::PathBuf {
    match project_dir {
        None => agent_dir.join("mcp.json"),
        Some(dir) => dir.join(".agent-harness").join("mcp.json"),
    }
}

/// Reads `mcpServers` from the kernel's global `mcp.json`.
pub fn read_mcp_servers(agent_dir: &std::path::Path) -> Result<Vec<ah_domain::McpServer>> {
    read_mcp_servers_at(&agent_dir.join("mcp.json"))
}

/// Reads `mcpServers` from one `mcp.json` file.
pub fn read_mcp_servers_at(path: &std::path::Path) -> Result<Vec<ah_domain::McpServer>> {
    let Some(bytes) = ah_infra::read_optional(path).map_err(|e| read_io(&e))? else {
        return Ok(Vec::new());
    };
    parse_mcp_servers(&bytes, path)
}

/// Parses the `mcpServers` object of an `mcp.json` body.
pub fn parse_mcp_servers(
    bytes: &[u8],
    path: &std::path::Path,
) -> Result<Vec<ah_domain::McpServer>> {
    let root: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?;
    // Kernel configs use `mcpServers`; VS Code's native mcp.json uses
    // `servers` with the same per-entry shape.
    let servers = root
        .get("mcpServers")
        .and_then(|m| m.as_object())
        .or_else(|| root.get("servers").and_then(|m| m.as_object()));
    let Some(servers) = servers else {
        return Ok(Vec::new());
    };
    Ok(servers
        .iter()
        .map(|(name, entry)| ah_domain::McpServer {
            name: name.clone(),
            command: entry
                .get("command")
                .and_then(|v| v.as_str())
                .map(str::to_owned),
            args: entry
                .get("args")
                .and_then(|v| v.as_array())
                .map_or_else(Vec::new, |a| {
                    a.iter()
                        .filter_map(|v| v.as_str().map(str::to_owned))
                        .collect()
                }),
            url: entry.get("url").and_then(|v| v.as_str()).map(str::to_owned),
        })
        .collect())
}

/// Adds or replaces one server under `mcpServers` in the kernel's global
/// config, preserving every other key in the file (atomic + backup).
pub fn write_mcp_server(agent_dir: &std::path::Path, server: &ah_domain::McpServer) -> Result<()> {
    write_mcp_server_at(&agent_dir.join("mcp.json"), server)
}

/// Adds or replaces one server under `mcpServers` in one `mcp.json` file,
/// preserving every other key in the file (atomic + backup).
pub fn write_mcp_server_at(path: &std::path::Path, server: &ah_domain::McpServer) -> Result<()> {
    server.validate().map_err(Error::InvalidProfile)?;
    let raw = ah_infra::read_optional(path).map_err(|e| read_io(&e))?;
    let mut root: serde_json::Value = match raw {
        Some(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?,
        None => serde_json::json!({}),
    };
    let servers = root
        .as_object_mut()
        .ok_or_else(|| {
            Error::InvalidProfile(format!("{}: expected a JSON object", path.display()))
        })?
        .entry("mcpServers")
        .or_insert_with(|| serde_json::json!({}));
    let servers = servers
        .as_object_mut()
        .ok_or_else(|| Error::InvalidProfile("`mcpServers` must be an object".into()))?;
    let mut entry = serde_json::json!({});
    if let Some(url) = &server.url {
        entry["url"] = serde_json::Value::String(url.clone());
    }
    if let Some(command) = &server.command {
        entry["command"] = serde_json::Value::String(command.clone());
        entry["args"] = serde_json::json!(server.args);
    }
    servers.insert(server.name.clone(), entry);
    let bytes = serde_json::to_vec_pretty(&root)
        .map_err(|e| Error::Storage(format!("serializing mcp.json: {e}")))?;
    ah_infra::atomic_write_with_backup(path, &bytes)
        .map_err(|e| Error::Storage(format!("writing {}: {e}", path.display())))
}

/// Removes one server from the kernel's global `mcpServers`; unknown names
/// are a no-op.
pub fn remove_mcp_server(agent_dir: &std::path::Path, name: &str) -> Result<()> {
    remove_mcp_server_at(&agent_dir.join("mcp.json"), name)
}

/// Removes one server from `mcpServers` in one `mcp.json` file; unknown
/// names are a no-op.
pub fn remove_mcp_server_at(path: &std::path::Path, name: &str) -> Result<()> {
    let Some(bytes) = ah_infra::read_optional(path).map_err(|e| read_io(&e))? else {
        return Ok(());
    };
    let mut root: serde_json::Value = serde_json::from_slice(&bytes)
        .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?;
    if let Some(servers) = root.get_mut("mcpServers").and_then(|m| m.as_object_mut()) {
        servers.remove(name);
    }
    let bytes = serde_json::to_vec_pretty(&root)
        .map_err(|e| Error::Storage(format!("serializing mcp.json: {e}")))?;
    ah_infra::atomic_write_with_backup(path, &bytes)
        .map_err(|e| Error::Storage(format!("writing {}: {e}", path.display())))
}

/// Candidate `(tool label, config path)` pairs for scanning other tools'
/// MCP configs on this machine.
#[must_use]
pub fn external_mcp_candidates() -> Vec<(String, std::path::PathBuf)> {
    let Some(home) = std::env::var_os("HOME").map(std::path::PathBuf::from) else {
        return Vec::new();
    };
    #[cfg(target_os = "macos")]
    let app_support = home.join("Library").join("Application Support");
    #[cfg(not(target_os = "macos"))]
    let app_support = home.join(".config");

    vec![
        (
            "Claude Desktop".to_owned(),
            app_support
                .join("Claude")
                .join("claude_desktop_config.json"),
        ),
        ("Cursor".to_owned(), home.join(".cursor").join("mcp.json")),
        (
            "Windsurf".to_owned(),
            home.join(".codeium")
                .join("windsurf")
                .join("mcp_config.json"),
        ),
        (
            "VS Code".to_owned(),
            app_support.join("Code").join("User").join("mcp.json"),
        ),
    ]
}

/// Reads MCP servers from other tools' config files. Missing files and
/// unparsable bodies are skipped: a scan never fails.
#[must_use]
pub fn scan_external_mcp_servers() -> Vec<ah_domain::ScannedMcp> {
    scan_external_mcp_from(&external_mcp_candidates())
}

/// The injectable core of [`scan_external_mcp_servers`].
#[must_use]
pub fn scan_external_mcp_from(
    candidates: &[(String, std::path::PathBuf)],
) -> Vec<ah_domain::ScannedMcp> {
    let mut found = Vec::new();
    for (label, path) in candidates {
        let Some(bytes) = ah_infra::read_optional(path).ok().flatten() else {
            continue;
        };
        for server in parse_mcp_servers(&bytes, path).unwrap_or_default() {
            if found
                .iter()
                .any(|s: &ah_domain::ScannedMcp| s.server.name == server.name)
            {
                continue;
            }
            found.push(ah_domain::ScannedMcp {
                source: label.clone(),
                server,
            });
        }
    }
    found
}

/// Reads the kernel's native settings document whole.
pub fn read_native_settings(agent_dir: &std::path::Path) -> Result<serde_json::Value> {
    let path = agent_dir.join("settings.json");
    let Some(bytes) = ah_infra::read_optional(&path).map_err(|e| read_io(&e))? else {
        return Ok(serde_json::json!({}));
    };
    serde_json::from_slice(&bytes)
        .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))
}

/// Writes one dot-path key (`compaction.reserveTokens`) into the native
/// settings, preserving all other content (atomic + backup).
pub fn write_native_setting(
    agent_dir: &std::path::Path,
    key: &str,
    value: &serde_json::Value,
) -> Result<()> {
    let path = agent_dir.join("settings.json");
    let raw = ah_infra::read_optional(&path).map_err(|e| read_io(&e))?;
    let mut root: serde_json::Value = match raw {
        Some(bytes) => serde_json::from_slice(&bytes)
            .map_err(|e| Error::InvalidProfile(format!("parsing {}: {e}", path.display())))?,
        None => serde_json::json!({}),
    };
    let mut cursor = root
        .as_object_mut()
        .ok_or_else(|| Error::InvalidProfile(format!("{}: expected an object", path.display())))?;
    let segments: Vec<&str> = key.split('.').collect();
    for (position, segment) in segments.iter().enumerate() {
        let last = position + 1 == segments.len();
        if last {
            cursor.insert((*segment).to_owned(), value.clone());
        } else {
            let entry = cursor
                .entry((*segment).to_owned())
                .or_insert_with(|| serde_json::json!({}));
            if !entry.is_object() {
                *entry = serde_json::json!({});
            }
            cursor = entry
                .as_object_mut()
                .ok_or_else(|| Error::InvalidProfile(format!("`{segment}` is not an object")))?;
        }
    }
    let bytes = serde_json::to_vec_pretty(&root)
        .map_err(|e| Error::Storage(format!("serializing settings.json: {e}")))?;
    ah_infra::atomic_write_with_backup(&path, &bytes)
        .map_err(|e| Error::Storage(format!("writing {}: {e}", path.display())))
}

/// Reads `agents/*.md` subagent definitions from the kernel agent dir.
pub fn read_agent_defs(agent_dir: &std::path::Path) -> Vec<ah_domain::AgentDef> {
    let dir = agent_dir.join("agents");
    let Ok(entries) = std::fs::read_dir(&dir) else {
        return Vec::new();
    };
    let mut defs = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_none_or(|e| e != "md") {
            continue;
        }
        let stem = path
            .file_stem()
            .and_then(|s| s.to_str())
            .unwrap_or_default()
            .to_owned();
        let Ok(bytes) = std::fs::read(&path) else {
            continue;
        };
        let Ok(contents) = String::from_utf8(bytes) else {
            continue;
        };
        defs.push(ah_domain::parse_agent_markdown(&stem, &contents));
    }
    defs.sort_by(|a, b| a.name.cmp(&b.name));
    defs
}

/// Writes one agent definition as `<name>.md` (name validated to keep the
/// write inside the agents dir).
pub fn write_agent_def(agent_dir: &std::path::Path, def: &ah_domain::AgentDef) -> Result<()> {
    def.validate().map_err(Error::InvalidProfile)?;
    let dir = agent_dir.join("agents");
    std::fs::create_dir_all(&dir).map_err(|e| Error::Storage(format!("io: {e}")))?;
    let path = dir.join(format!("{}.md", def.name.trim()));
    ah_infra::atomic_write_with_backup(&path, def.to_markdown().as_bytes())
        .map_err(|e| Error::Storage(format!("writing {}: {e}", path.display())))
}

/// Deletes `<name>.md`; hostile names are rejected before touching disk.
pub fn delete_agent_def(agent_dir: &std::path::Path, name: &str) -> Result<()> {
    if name.trim().is_empty()
        || name
            .chars()
            .any(|c| c.is_whitespace() || c == '/' || c == '\\')
    {
        return Err(Error::InvalidProfile("invalid agent name".into()));
    }
    let path = agent_dir.join("agents").join(format!("{name}.md"));
    if path.exists() {
        std::fs::remove_file(&path).map_err(|e| Error::Storage(format!("io: {e}")))?;
    }
    Ok(())
}

fn read_io(e: &std::io::Error) -> Error {
    Error::Storage(format!("io: {e}"))
}

pub fn read_providers(agent_dir: &std::path::Path) -> Vec<ProviderProfile> {
    let models_path = agent_dir.join("models.json");
    let settings_path = agent_dir.join("settings.json");
    let Ok(bytes) = std::fs::read(&models_path) else {
        return Vec::new();
    };
    let Ok(root) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        tracing::warn!(
            "{} is not valid JSON; skipping native providers",
            models_path.display()
        );
        return Vec::new();
    };
    let default_provider = std::fs::read(&settings_path)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok())
        .and_then(|s| {
            s.get("defaultProvider")
                .and_then(|v| v.as_str())
                .map(str::to_owned)
        });

    let Some(providers) = root.get("providers").and_then(|p| p.as_object()) else {
        return Vec::new();
    };
    let mut profiles = Vec::new();
    for (key, entry) in providers {
        let base_url = entry
            .get("baseUrl")
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        let models = entry.get("models").and_then(|m| m.as_array());
        let model = models
            .and_then(|m| m.first())
            .and_then(|m| m.get("id"))
            .and_then(|v| v.as_str())
            .unwrap_or_default()
            .to_owned();
        let model_count = models.map_or(0, std::vec::Vec::len);
        let notes = if model_count > 1 {
            format!("原生配置 · {model_count} 个模型")
        } else {
            "原生配置".to_owned()
        };
        profiles.push(ProviderProfile {
            updated_at: None,
            id: format!("native:{key}"),
            name: key.clone(),
            base_url,
            api_key_ref: String::new(),
            api_key_expr: native_key_expr(entry),
            model,
            notes,
            active: default_provider.as_deref() == Some(key.as_str()),
        });
    }
    profiles.sort_by(|a, b| b.active.cmp(&a.active).then_with(|| a.name.cmp(&b.name)));
    profiles
}

/// Switches Pi's default to a provider that already exists in its native
/// config: only `settings.json` key fields change (ADR-0003).
pub fn activate_existing(
    agent_dir: &std::path::Path,
    provider_key: &str,
    model: &str,
) -> Result<()> {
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
    object.insert(
        "defaultProvider".into(),
        serde_json::Value::String(provider_key.to_owned()),
    );
    if !model.is_empty() {
        object.insert(
            "defaultModel".into(),
            serde_json::Value::String(model.to_owned()),
        );
    }
    let bytes = serde_json::to_vec_pretty(&root)
        .map_err(|e| Error::Storage(format!("serializing settings.json: {e}")))?;
    ah_infra::atomic_write_with_backup(&path, &bytes)
        .map_err(|e| Error::Storage(format!("writing {}: {e}", path.display())))
}

#[cfg(test)]
mod model_registry_tests {
    use super::*;
    use ah_domain::ModelSpec;

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("ah-models-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    fn seed(dir: &std::path::Path) {
        let models = serde_json::json!({
            "providers": {
                "sensenova": {
                    "name": "sensenova",
                    "baseUrl": "https://example.invalid/v1",
                    "models": [
                        { "id": "deepseek-flash", "name": "flash", "reasoning": true,
                          "input": ["text", "image"], "contextWindow": 1_048_576,
                          "thinkingLevelMap": { "high": "high" } }
                    ]
                },
                "other": { "name": "other", "models": [] }
            }
        });
        std::fs::write(
            dir.join("models.json"),
            serde_json::to_vec_pretty(&models).expect("json"),
        )
        .expect("write");
    }

    fn spec(id: &str) -> ModelSpec {
        ModelSpec {
            provider: "sensenova".into(),
            id: id.into(),
            name: format!("{id}-name"),
            api: Some("openai-completions".into()),
            reasoning: true,
            vision: false,
            context_window: Some(128_000),
            max_tokens: Some(4096),
        }
    }

    #[test]
    fn reads_models_from_the_config() {
        let dir = temp_dir("read");
        seed(&dir);
        let models = read_config_models(&dir).expect("read");
        assert_eq!(models.len(), 1);
        assert_eq!(models[0].provider, "sensenova");
        assert_eq!(models[0].id, "deepseek-flash");
        assert!(models[0].reasoning && models[0].vision);
        assert_eq!(models[0].context_window, Some(1_048_576));
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn save_adds_updates_and_preserves_other_keys() {
        let dir = temp_dir("save");
        seed(&dir);
        save_config_model(&dir, &spec("new-model")).expect("add");
        let models = read_config_models(&dir).expect("read");
        assert_eq!(models.len(), 2);
        assert!(models.iter().any(|m| m.id == "new-model"));

        // Editing keeps kernel-only keys (thinkingLevelMap) and other providers.
        let mut edited = spec("deepseek-flash");
        edited.name = "renamed".into();
        edited.vision = true;
        save_config_model(&dir, &edited).expect("update");
        let raw: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.join("models.json")).expect("raw"))
                .expect("json");
        let entry = &raw["providers"]["sensenova"]["models"][0];
        assert_eq!(entry["name"], "renamed");
        assert_eq!(entry["input"], serde_json::json!(["text", "image"]));
        assert_eq!(entry["thinkingLevelMap"]["high"], "high");
        assert!(raw["providers"]["other"].is_object());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn delete_removes_only_the_named_model() {
        let dir = temp_dir("delete");
        seed(&dir);
        save_config_model(&dir, &spec("extra")).expect("add");
        delete_config_model(&dir, "sensenova", "extra").expect("delete");
        let models = read_config_models(&dir).expect("read");
        assert_eq!(models.len(), 1);
        assert!(delete_config_model(&dir, "sensenova", "nope").is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn unknown_provider_and_bad_ids_are_rejected() {
        let dir = temp_dir("reject");
        seed(&dir);
        let mut bad = spec("x");
        bad.provider = "missing".into();
        assert!(save_config_model(&dir, &bad).is_err());

        let mut slash = spec("a/b");
        slash.provider = "sensenova".into();
        assert!(save_config_model(&dir, &slash).is_err());
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod native_tests {
    use super::*;

    #[test]
    fn read_providers_lists_native_entries_with_active_first() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("models.json"),
            br#"{"providers":{
                "sensenova":{"baseUrl":"https://token.sensenova.cn/v1","api":"openai-completions","apiKey":"!security ...","models":[{"id":"m1"},{"id":"m2"}]},
                "fm":{"baseUrl":"https://fm.example/v1","apiKey":"$KEY","models":[{"id":"free-model"}]}
            }}"#,
        )
        .expect("seed models.json");
        std::fs::write(
            dir.path().join("settings.json"),
            br#"{"defaultProvider":"fm","defaultModel":"free-model"}"#,
        )
        .expect("seed settings.json");

        let profiles = read_providers(dir.path());
        assert_eq!(profiles.len(), 2);
        assert!(profiles[0].active, "active provider sorts first");
        assert_eq!(profiles[0].id, "native:fm");
        assert_eq!(profiles[0].model, "free-model");
        let sensenova = profiles
            .iter()
            .find(|p| p.name == "sensenova")
            .expect("sensenova");
        assert!(!sensenova.active);
        assert_eq!(sensenova.model, "m1");
        assert!(
            sensenova.notes.contains('2'),
            "multi-model note mentions count"
        );
        assert!(sensenova.id.starts_with("native:"));
    }

    #[test]
    fn read_providers_tolerates_missing_or_broken_files() {
        let dir = tempfile::tempdir().expect("tempdir");
        assert_eq!(read_providers(dir.path()).len(), 0);
        std::fs::write(dir.path().join("models.json"), b"not json").expect("seed");
        assert_eq!(read_providers(dir.path()).len(), 0);
    }

    #[test]
    fn mcp_roundtrip_preserves_unrelated_keys() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("mcp.json"),
            br#"{"mcpServers":{"old":{"command":"run","args":["a"]}},"otherKey":1}"#,
        )
        .expect("seed");

        let servers = read_mcp_servers(dir.path()).expect("read");
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "old");
        assert_eq!(servers[0].command.as_deref(), Some("run"));
        assert_eq!(servers[0].args, vec!["a".to_owned()]);

        write_mcp_server(
            dir.path(),
            &ah_domain::McpServer {
                name: "http-one".into(),
                command: None,
                args: Vec::new(),
                url: Some("https://example.com/mcp".into()),
            },
        )
        .expect("add url server");
        write_mcp_server(
            dir.path(),
            &ah_domain::McpServer {
                name: "old".into(),
                command: Some("run2".into()),
                args: vec![],
                url: None,
            },
        )
        .expect("replace stdio server");

        let servers = read_mcp_servers(dir.path()).expect("read back");
        assert_eq!(servers.len(), 2);
        let old = servers.iter().find(|s| s.name == "old").expect("old");
        assert_eq!(old.command.as_deref(), Some("run2"), "replaced in place");
        let root: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.path().join("mcp.json")).expect("read"))
                .expect("json");
        assert_eq!(root["otherKey"], 1, "unrelated key preserved");

        remove_mcp_server(dir.path(), "http-one").expect("remove");
        let servers = read_mcp_servers(dir.path()).expect("read back");
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "old");
    }

    #[test]
    fn mcp_rejects_entries_without_transport() {
        let dir = tempfile::tempdir().expect("tempdir");
        let bad = ah_domain::McpServer {
            name: "broken".into(),
            command: None,
            args: vec![],
            url: None,
        };
        assert!(write_mcp_server(dir.path(), &bad).is_err());
        assert!(!dir.path().join("mcp.json").exists(), "nothing written");
    }

    #[test]
    fn mcp_project_scope_uses_project_config_dir() {
        let agent_dir = tempfile::tempdir().expect("agent dir");
        let project = tempfile::tempdir().expect("project");
        let file = mcp_file_for(agent_dir.path(), Some(project.path()));
        assert_eq!(file, project.path().join(".agent-harness").join("mcp.json"));
        assert_eq!(
            mcp_file_for(agent_dir.path(), None),
            agent_dir.path().join("mcp.json")
        );

        write_mcp_server_at(
            &file,
            &ah_domain::McpServer {
                name: "proj-one".into(),
                command: Some("run".into()),
                args: vec![],
                url: None,
            },
        )
        .expect("write project server");
        let scoped = read_mcp_servers_at(&file).expect("read scoped");
        assert_eq!(scoped.len(), 1);
        assert_eq!(scoped[0].name, "proj-one");
        // The global file stays untouched by project-scope writes.
        assert_eq!(read_mcp_servers(agent_dir.path()).expect("global").len(), 0);

        remove_mcp_server_at(&file, "proj-one").expect("remove");
        assert_eq!(read_mcp_servers_at(&file).expect("read").len(), 0);
    }

    #[test]
    fn scan_reads_other_tool_configs_without_duplicates() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("cursor.json"),
            br#"{"mcpServers":{"shared":{"command":"c1"},"only-cursor":{"command":"c2"}}}"#,
        )
        .expect("seed cursor");
        std::fs::write(
            dir.path().join("vscode.json"),
            br#"{"servers":{"shared":{"command":"c3"}}}"#,
        )
        .expect("seed vscode");
        let found = scan_external_mcp_from(&[
            ("Cursor".into(), dir.path().join("cursor.json")),
            ("VS Code".into(), dir.path().join("vscode.json")),
        ]);
        assert_eq!(found.len(), 2, "duplicate name across tools skipped");
        assert!(found.iter().any(|s| s.source == "Cursor"
            && s.server.name == "only-cursor"
            && s.server.command.as_deref() == Some("c2")));
        assert!(
            found
                .iter()
                .any(|s| s.source == "Cursor" && s.server.name == "shared")
        );
        assert!(
            !found.iter().any(|s| s.source == "VS Code"),
            "first tool that defines a name wins"
        );

        // Missing files and unparsable bodies are skipped silently.
        std::fs::write(dir.path().join("broken.json"), b"{not json").expect("seed broken");
        let found = scan_external_mcp_from(&[
            ("Missing".into(), dir.path().join("nope.json")),
            ("Broken".into(), dir.path().join("broken.json")),
        ]);
        assert!(found.is_empty(), "unparsable file yields nothing");
    }

    #[test]
    fn activate_writes_native_key_expression_verbatim() {
        let dir = tempfile::tempdir().expect("tempdir");
        let profile = ProviderProfile {
            updated_at: None,
            id: "sensenova".into(),
            name: "sensenova".into(),
            base_url: "https://token.sensenova.cn/v1".into(),
            api_key_ref: String::new(),
            api_key_expr: "!security fetch".into(),
            model: "m1".into(),
            notes: String::new(),
            active: false,
        };
        activate(dir.path(), &profile, None).expect("activate");
        let models: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.path().join("models.json")).expect("read"))
                .expect("json");
        assert_eq!(
            models["providers"]["ah-sensenova"]["apiKey"], "!security fetch",
            "expression preserved verbatim"
        );
    }

    #[test]
    fn activate_existing_touches_only_key_fields() {
        let dir = tempfile::tempdir().expect("tempdir");
        std::fs::write(
            dir.path().join("settings.json"),
            br#"{"theme":"dark","defaultProvider":"old","defaultThinkingLevel":"high"}"#,
        )
        .expect("seed");
        activate_existing(dir.path(), "sensenova", "m2").expect("activate");
        let settings: serde_json::Value =
            serde_json::from_slice(&std::fs::read(dir.path().join("settings.json")).expect("read"))
                .expect("json");
        assert_eq!(settings["defaultProvider"], "sensenova");
        assert_eq!(settings["defaultModel"], "m2");
        assert_eq!(settings["theme"], "dark", "unrelated keys preserved");
        assert_eq!(settings["defaultThinkingLevel"], "high");
        // models.json untouched
        assert!(!dir.path().join("models.json").exists());
    }
}
