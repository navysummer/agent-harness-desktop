//! Orchestrates the cc-switch flow end to end: profile CRUD in the app's
//! own store, one-click activation into the kernel's native config, and
//! connectivity probing. This is the single entry point the UI consumes.

use std::sync::{Arc, RwLock};

use ah_domain::{KernelDetection, KernelEvent, KernelId, KernelProviders, ProviderProfile, Result};
use ah_ports::{KernelAdapter, ProbeOutcome, ProviderProbe, SecretStore};
use tracing::instrument;

use crate::kernel_registry::KernelRegistry;
use crate::provider_service::ProviderService;

pub struct KernelService {
    registry: RwLock<KernelRegistry>,
    providers: Arc<ProviderService>,
    secrets: Arc<dyn SecretStore>,
    probe: Arc<dyn ProviderProbe>,
}

impl KernelService {
    #[must_use]
    pub fn new(
        registry: KernelRegistry,
        providers: Arc<ProviderService>,
        secrets: Arc<dyn SecretStore>,
        probe: Arc<dyn ProviderProbe>,
    ) -> Self {
        Self {
            registry: RwLock::new(registry),
            providers,
            secrets,
            probe,
        }
    }

    pub fn register(&self, adapter: impl KernelAdapter + 'static) -> Result<()> {
        self.registry
            .write()
            .expect("poisoned registry")
            .register(adapter)
            .map_err(|e| ah_domain::Error::InvalidProfile(e.to_string()))
    }

    /// Starts a session on the active kernel in `cwd`, injecting the active
    /// provider's keyring-backed environment (ADR-0003).
    pub fn start_session(
        &self,
        cwd: &std::path::Path,
        resume: Option<std::path::PathBuf>,
        fork: Option<std::path::PathBuf>,
        tools: Option<String>,
    ) -> Result<(KernelId, Box<dyn ah_ports::KernelSession>)> {
        let adapter = self
            .active()
            .ok_or_else(|| ah_domain::Error::UnknownKernel("未选择内核".into()))?;
        let id = adapter.id();
        let options = ah_ports::SessionOptions {
            cwd: cwd.to_path_buf(),
            extra_env: self.session_env(&id),
            resume,
            fork,
            tools,
        };
        let session = adapter.start_session(&options)?;
        tracing::info!(kernel = %id, cwd = %cwd.display(), "session started");
        Ok((id, session))
    }

    /// Starts a session on a *specific* kernel (multi-kernel orchestration,
    /// P2-13). Unlike [`Self::start_session`] this does not require the
    /// kernel to be the active one, so one plan can fan out across several
    /// kernels at once.
    pub fn start_session_for(
        &self,
        kernel: &KernelId,
        cwd: &std::path::Path,
        tools: Option<String>,
    ) -> Result<(KernelId, Box<dyn ah_ports::KernelSession>)> {
        let adapter = self
            .registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?;
        let options = ah_ports::SessionOptions {
            cwd: cwd.to_path_buf(),
            extra_env: self.session_env(kernel),
            resume: None,
            fork: None,
            tools,
        };
        let session = adapter.start_session(&options)?;
        tracing::info!(kernel = %kernel, cwd = %cwd.display(), "session started");
        Ok((kernel.clone(), session))
    }

    /// Runs one prompt to completion on `kernel` in `cwd` and returns
    /// `(session id, assistant text)`. Shared by the orchestration workers
    /// (P2-13) and the remote host bridge (设置 → 远程).
    ///
    /// **Blocking** for up to `timeout`: callers stay off the UI thread.
    pub fn run_prompt_once(
        &self,
        kernel: &KernelId,
        cwd: &std::path::Path,
        prompt: &str,
        timeout: std::time::Duration,
    ) -> Result<(Option<String>, String)> {
        self.run_prompt_streaming(kernel, cwd, prompt, timeout, &|_| {})
    }

    /// Same as [`Self::run_prompt_once`], but reports incremental text through
    /// `on_delta` as it arrives (remote streaming, 设置 → 远程).
    /// **Blocking** for up to `timeout`.
    pub fn run_prompt_streaming(
        &self,
        kernel: &KernelId,
        cwd: &std::path::Path,
        prompt: &str,
        timeout: std::time::Duration,
        on_delta: &(dyn Fn(&str) + Send),
    ) -> Result<(Option<String>, String)> {
        let (_id, mut session) = self.start_session_for(kernel, cwd, None)?;
        let receiver = session
            .subscribe()
            .map_err(|e| ah_domain::Error::Storage(e.to_string()))?;
        session
            .prompt(prompt.to_owned())
            .map_err(|e| ah_domain::Error::Storage(e.to_string()))?;
        let mut output = String::new();
        let mut failure: Option<String> = None;
        let mut finished = false;
        let deadline = std::time::Instant::now() + timeout;
        loop {
            let remaining = deadline.saturating_duration_since(std::time::Instant::now());
            if remaining.is_zero() {
                break;
            }
            match receiver.recv_timeout(remaining) {
                Ok(KernelEvent::TextDelta(text)) => {
                    on_delta(&text);
                    output.push_str(&text);
                }
                Ok(KernelEvent::TurnFinished) => {
                    finished = true;
                    break;
                }
                Ok(KernelEvent::Error { message }) => {
                    if failure.is_none() {
                        failure = Some(message);
                    }
                }
                Ok(KernelEvent::Exited { code, message }) => {
                    if failure.is_none() {
                        failure = Some(if message.is_empty() {
                            format!("kernel exited (code {})", code.unwrap_or(-1))
                        } else {
                            message
                        });
                    }
                    break;
                }
                Ok(_) => {}
                Err(
                    std::sync::mpsc::RecvTimeoutError::Timeout
                    | std::sync::mpsc::RecvTimeoutError::Disconnected,
                ) => break,
            }
        }
        // The session id is only known after the turn (pi reports it through
        // `get_state`); kernels without the RPC simply answer `None`.
        let session_id = session.request_state().ok().and_then(|s| s.session_id);
        session.shutdown();
        if let Some(message) = failure {
            return Err(ah_domain::Error::Storage(message));
        }
        if !finished {
            return Err(ah_domain::Error::Storage(format!(
                "prompt on `{kernel}` did not finish within {}s",
                timeout.as_secs()
            )));
        }
        Ok((session_id, output))
    }

    /// Persisted sessions of the active kernel for `cwd`, newest first.
    #[must_use]
    pub fn list_sessions(&self, cwd: &std::path::Path) -> Vec<ah_domain::SessionSummary> {
        self.active().map_or_else(Vec::new, |adapter| {
            adapter.list_sessions(cwd).unwrap_or_default()
        })
    }

    /// Persisted sessions of a *specific* kernel for `cwd`, newest first;
    /// `None` when that kernel is not registered.
    #[must_use]
    pub fn list_sessions_for(
        &self,
        kernel: &KernelId,
        cwd: &std::path::Path,
    ) -> Option<Vec<ah_domain::SessionSummary>> {
        let adapter = self
            .registry
            .read()
            .expect("poisoned registry")
            .get(kernel)?;
        Some(adapter.list_sessions(cwd).unwrap_or_default())
    }

    /// Runs reconstructed from the kernel's session logs for `cwd`.
    #[must_use]
    pub fn session_runs(
        &self,
        kernel: &KernelId,
        cwd: &std::path::Path,
    ) -> Vec<ah_domain::RunRecord> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .and_then(|adapter| adapter.session_runs(cwd).ok())
            .unwrap_or_default()
    }

    #[must_use]
    pub fn detect_all(&self) -> Vec<KernelDetection> {
        self.registry
            .read()
            .expect("poisoned registry")
            .detect_all()
    }

    /// Switches the kernel the workspace drives (settings page).
    pub fn set_active_kernel(&self, id: &KernelId) -> Result<Arc<dyn KernelAdapter>> {
        let mut registry = self.registry.write().expect("poisoned registry");
        registry.set_active(id)?;
        let adapter = registry.get(id).expect("registered above");
        tracing::info!(kernel = %id, "active kernel switched");
        Ok(adapter)
    }

    #[must_use]
    pub fn active(&self) -> Option<Arc<dyn KernelAdapter>> {
        self.registry.read().expect("poisoned registry").active()
    }

    #[must_use]
    pub fn active_id(&self) -> Option<KernelId> {
        self.registry.read().expect("poisoned registry").active_id()
    }

    #[must_use]
    pub fn providers(&self) -> Arc<ProviderService> {
        Arc::clone(&self.providers)
    }

    #[instrument(skip(self, api_key), name = "kernel.add_provider")]
    pub fn add_provider(
        &self,
        kernel: &KernelId,
        profile: ProviderProfile,
        api_key: Option<&str>,
    ) -> Result<KernelProviders> {
        self.providers.add(kernel, profile, api_key)
    }

    pub fn list_providers(&self, kernel: &KernelId) -> Result<KernelProviders> {
        self.providers.list(kernel)
    }

    /// Stored profiles merged with the ones the user configured directly in
    /// the kernel's native config (`native:`-prefixed ids, app never
    /// persists those). Native entries come last, active first inside each
    /// group.
    #[must_use]
    pub fn list_providers_merged(&self, kernel: &KernelId) -> Vec<ProviderProfile> {
        let mut merged = self
            .providers
            .list(kernel)
            .map_or_else(|_| Vec::new(), |set| set.profiles);
        if let Some(native) = self
            .registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .and_then(|adapter| adapter.read_providers().ok())
        {
            for profile in native {
                if !merged.iter().any(|p| p.id == profile.id) {
                    merged.push(profile);
                }
            }
        }
        merged
    }

    /// cc-switch style "import": copies a native provider entry into the
    /// app's own store so it becomes editable and switches through the
    /// app-managed writer. The native entry stays in the kernel config.
    pub fn adopt_native_provider(
        &self,
        kernel: &KernelId,
        native_id: &str,
    ) -> Result<KernelProviders> {
        let Some(native_key) = native_id.strip_prefix("native:") else {
            return Err(ah_domain::Error::UnknownProvider(
                native_id.to_string(),
                kernel.0.clone(),
            ));
        };
        let adapter = self
            .registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?;
        let native = adapter
            .read_providers()?
            .into_iter()
            .find(|p| p.id == native_id)
            .ok_or_else(|| {
                ah_domain::Error::UnknownProvider(native_id.to_string(), kernel.0.clone())
            })?;
        let profile = ProviderProfile {
            updated_at: None,
            id: native_key.to_owned(),
            name: native.name,
            base_url: native.base_url,
            api_key_ref: String::new(),
            api_key_expr: native.api_key_expr,
            model: native.model,
            notes: "导入自原生配置".into(),
            active: false,
        };
        self.providers.add(kernel, profile, None)
    }

    /// Updates a stored profile in place; native entries are read-only
    /// mirrors of the kernel config and reject updates here.
    pub fn update_provider(
        &self,
        kernel: &KernelId,
        profile: ProviderProfile,
        api_key: Option<&str>,
    ) -> Result<KernelProviders> {
        if profile.id.starts_with("native:") {
            return Err(ah_domain::Error::InvalidProfile(
                "原生供应商条目请在内核自己的配置中编辑".into(),
            ));
        }
        self.providers.update(kernel, profile, api_key)
    }

    pub fn remove_provider(&self, kernel: &KernelId, profile_id: &str) -> Result<KernelProviders> {
        self.providers.remove(kernel, profile_id)
    }

    /// One-click switch: mark active in the app store, resolve the key from
    /// the keyring, then let the kernel adapter write its native config.
    #[instrument(skip(self), name = "kernel.activate_provider")]
    pub fn activate_provider(
        &self,
        kernel: &KernelId,
        profile_id: &str,
    ) -> Result<KernelProviders> {
        if let Some(native_key) = profile_id.strip_prefix("native:") {
            // Existing native provider: only flip the kernel's default.
            let adapter = self
                .registry
                .read()
                .expect("poisoned registry")
                .get(kernel)
                .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?;
            let model = adapter
                .read_providers()?
                .into_iter()
                .find(|p| p.id == profile_id)
                .map_or_else(String::new, |p| p.model);
            adapter.activate_native_provider(native_key, &model)?;
            tracing::info!(kernel = %kernel, provider = %native_key, "native provider activated");
            return self.providers.list(kernel);
        }
        let set = self.providers.activate(kernel, profile_id)?;
        let adapter = self
            .registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?;
        let profile = set
            .profiles
            .iter()
            .find(|p| p.id == profile_id)
            .expect("activate() validated the id");
        let api_key = self.secrets.get(&profile.api_key_ref)?;
        adapter.activate_provider(profile, api_key.as_deref())?;
        if api_key.is_none() {
            tracing::warn!(kernel = %kernel, profile = %profile_id, "no API key stored; kernel will use its own auth");
        }
        Ok(set)
    }

    /// Profile id -> kernels it was authorized into (table badge).
    #[must_use]
    pub fn provider_authorizations(&self) -> std::collections::BTreeMap<String, Vec<String>> {
        self.providers.authorizations()
    }

    /// Writes one app-level provider into the native config of every selected
    /// kernel ("授权"). Returns one result per requested kernel so the UI can
    /// report partial success; the secret is read once from the keyring.
    pub fn authorize_provider(
        &self,
        profile_id: &str,
        kernels: &[KernelId],
    ) -> Vec<(String, ah_domain::Result<()>)> {
        let profile = self
            .providers
            .book()
            .ok()
            .and_then(|book| book.find(profile_id).cloned());
        let Some(profile) = profile else {
            let error = || {
                Err(ah_domain::Error::UnknownProvider(
                    profile_id.to_owned(),
                    "app".to_owned(),
                ))
            };
            return kernels.iter().map(|k| (k.0.clone(), error())).collect();
        };
        let api_key = self.providers.api_key(&profile).ok().flatten();
        let registry = self.registry.read().expect("poisoned registry");
        let results: Vec<(String, ah_domain::Result<()>)> = kernels
            .iter()
            .map(|kernel| {
                let result = match registry.get(kernel) {
                    Some(adapter) => adapter.activate_provider(&profile, api_key.as_deref()),
                    None => Err(ah_domain::Error::UnknownKernel(kernel.0.clone())),
                };
                if result.is_ok() {
                    tracing::info!(kernel = %kernel, provider = %profile_id, "provider authorized");
                }
                (kernel.0.clone(), result)
            })
            .collect();
        drop(registry);
        let authorized: Vec<KernelId> = results
            .iter()
            .filter(|(_, result)| result.is_ok())
            .map(|(kernel, _)| KernelId::new(kernel.clone()))
            .collect();
        if !authorized.is_empty()
            && let Err(e) = self.providers.record_authorization(profile_id, &authorized)
        {
            tracing::warn!(error = %e, "could not record provider authorizations");
        }
        results
    }

    /// Sets (or clears) the manual executable override for one kernel
    /// ("设置 → 手动路径"); the next `detect`/session start uses it.
    pub fn set_executable_override(&self, kernel: &KernelId, path: Option<&str>) -> Result<()> {
        let registry = self.registry.read().expect("poisoned registry");
        let adapter = registry
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?;
        adapter.set_executable_override(
            path.map(str::trim)
                .filter(|path| !path.is_empty())
                .map(std::path::PathBuf::from),
        );
        Ok(())
    }

    /// Connectivity probe; call from a non-UI thread (`ports::ProviderProbe`).
    /// Lists the model ids an endpoint advertises (the provider dialog's
    /// "获取模型" button). Blocking: call from a worker thread.
    #[instrument(skip(self, api_key), name = "kernel.list_models")]
    pub fn list_models(&self, base_url: &str, api_key: Option<&str>) -> Result<Vec<String>> {
        self.probe.list_models(base_url, api_key)
    }

    #[instrument(skip(self), name = "kernel.probe_provider")]
    pub fn probe_provider(&self, kernel: &KernelId, profile_id: &str) -> Result<ProbeOutcome> {
        let set = self.providers.list(kernel)?;
        let profile = set
            .profiles
            .iter()
            .find(|p| p.id == profile_id)
            .ok_or_else(|| {
                ah_domain::Error::UnknownProvider(profile_id.to_string(), kernel.0.clone())
            })?;
        let api_key = self.secrets.get(&profile.api_key_ref)?;
        self.probe.probe(profile, api_key.as_deref())
    }

    /// Environment the adapter needs at spawn time to reach the active
    /// provider (keyring value → env, per ADR-0003).
    #[must_use]
    pub fn session_env(&self, kernel: &KernelId) -> Vec<(String, String)> {
        let Ok(set) = self.providers.list(kernel) else {
            return Vec::new();
        };
        let Some(profile) = set.active() else {
            return Vec::new();
        };
        let Ok(Some(api_key)) = self.secrets.get(&profile.api_key_ref) else {
            return Vec::new();
        };
        let adapter = self.registry.read().expect("poisoned registry").get(kernel);
        match adapter {
            Some(adapter) => adapter.session_env(profile, &api_key),
            None => Vec::new(),
        }
    }
}

impl KernelService {
    /// MCP servers configured in the kernel's global config (P1.5).
    pub fn mcp_servers(&self, kernel: &KernelId) -> Result<Vec<ah_domain::McpServer>> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .mcp_servers()
    }

    /// Adds or replaces one MCP server in the kernel's global config.
    pub fn add_mcp_server(&self, kernel: &KernelId, server: &ah_domain::McpServer) -> Result<()> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .add_mcp_server(server)
    }

    /// Removes one MCP server from the kernel's global config.
    pub fn remove_mcp_server(&self, kernel: &KernelId, name: &str) -> Result<()> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .remove_mcp_server(name)
    }

    /// Whether the kernel exposes an app-managed MCP configuration.
    #[must_use]
    pub fn supports_mcp(&self, kernel: &KernelId) -> bool {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .is_some_and(|adapter| adapter.supports_mcp())
    }

    /// MCP servers in one scope: `None` = kernel global, `Some(dir)` =
    /// that project's own config dir.
    pub fn mcp_servers_scoped(
        &self,
        kernel: &KernelId,
        project_dir: Option<&std::path::Path>,
    ) -> Result<Vec<ah_domain::McpServer>> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .mcp_servers_scoped(project_dir)
    }

    /// Adds or replaces one MCP server in the given scope.
    pub fn add_mcp_server_scoped(
        &self,
        kernel: &KernelId,
        project_dir: Option<&std::path::Path>,
        server: &ah_domain::McpServer,
    ) -> Result<()> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .add_mcp_server_scoped(project_dir, server)
    }

    /// Removes one MCP server from the given scope.
    pub fn remove_mcp_server_scoped(
        &self,
        kernel: &KernelId,
        project_dir: Option<&std::path::Path>,
        name: &str,
    ) -> Result<()> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .remove_mcp_server_scoped(project_dir, name)
    }

    /// File the given scope's MCP servers persist in.
    pub fn mcp_config_path(
        &self,
        kernel: &KernelId,
        project_dir: Option<&std::path::Path>,
    ) -> Result<std::path::PathBuf> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .mcp_config_path(project_dir)
    }

    /// MCP servers other tools configured on this machine.
    pub fn scan_external_mcp(&self, kernel: &KernelId) -> Result<Vec<ah_domain::ScannedMcp>> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .scan_external_mcp()
    }

    /// Subagent definitions the kernel loads (P1.5 "Skills 管理").
    pub fn agent_defs(&self, kernel: &KernelId) -> Result<Vec<ah_domain::AgentDef>> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .agent_defs()
    }

    /// Writes one subagent definition.
    pub fn save_agent_def(&self, kernel: &KernelId, def: &ah_domain::AgentDef) -> Result<()> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .save_agent_def(def)
    }

    /// Messages of one persisted session (完整历史 view).
    pub fn session_transcript(
        &self,
        kernel: &KernelId,
        path: &std::path::Path,
    ) -> Result<Vec<ah_domain::TranscriptEntry>> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .session_transcript(path)
    }

    /// Whether the kernel exposes an editable model registry.
    #[must_use]
    pub fn supports_model_editing(&self, kernel: &KernelId) -> bool {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .is_some_and(|adapter| adapter.supports_model_editing())
    }

    /// Models declared in the kernel's own config.
    pub fn config_models(&self, kernel: &KernelId) -> Result<Vec<ah_domain::ModelSpec>> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .config_models()
    }

    /// Adds or replaces one model entry in the kernel's config.
    pub fn save_model(&self, kernel: &KernelId, spec: &ah_domain::ModelSpec) -> Result<()> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .save_model(spec)
    }

    /// Writes a set of model ids into the kernel registry under a provider
    /// profile (the provider dialog's "获取模型" flow).
    pub fn write_provider_models(
        &self,
        kernel: &KernelId,
        profile: &ah_domain::ProviderProfile,
        model_ids: &[String],
    ) -> Result<()> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .write_provider_models(profile, model_ids)
    }

    /// Removes one model entry from the kernel's config.
    pub fn delete_model(&self, kernel: &KernelId, provider: &str, id: &str) -> Result<()> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .delete_model(provider, id)
    }

    /// Models the kernel offers without a live session (模型页).
    pub fn catalog_models(&self, kernel: &KernelId) -> Result<Vec<ah_domain::ModelInfo>> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .catalog_models()
    }

    /// The kernel's native settings document.
    pub fn native_settings(&self, kernel: &KernelId) -> Result<serde_json::Value> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .native_settings()
    }

    /// Writes one dot-path key into the kernel's native settings.
    pub fn write_native_setting(
        &self,
        kernel: &KernelId,
        key: &str,
        value: &serde_json::Value,
    ) -> Result<()> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .write_native_setting(key, value)
    }

    /// Deletes one subagent definition.
    pub fn remove_agent_def(&self, kernel: &KernelId, name: &str) -> Result<()> {
        self.registry
            .read()
            .expect("poisoned registry")
            .get(kernel)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))?
            .remove_agent_def(name)
    }
}
