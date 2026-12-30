//! Port: one agent runtime (Pi, Claude Code, Codex, …) seen from the app side.
//!
//! The app never runs an agent loop itself; a kernel adapter owns spawning and
//! driving the external CLI process and translating its protocol into the
//! unified [`ah_domain::KernelEvent`] stream.

use std::path::PathBuf;

use ah_domain::{
    AgentDef, KernelDetection, KernelId, McpServer, ModelInfo, ProviderProfile, Result, ScannedMcp,
    SessionSummary,
};

use crate::session::KernelSession;

/// Parameters for starting a kernel session in a working directory.
///
/// `extra_env` carries, among other things, the provider API key injected
/// from the keyring when the kernel's config refers to it by `$NAME`.
#[derive(Debug, Clone, Default)]
pub struct SessionOptions {
    pub cwd: PathBuf,
    pub extra_env: Vec<(String, String)>,
    /// Resume this persisted session instead of starting ephemeral.
    pub resume: Option<PathBuf>,
    /// Fork this persisted session into a new one in `cwd`.
    pub fork: Option<PathBuf>,
    /// Comma-separated tool allowlist (`--tools`); empty = no restriction.
    pub tools: Option<String>,
}

pub trait KernelAdapter: Send + Sync {
    fn id(&self) -> KernelId;
    fn display_name(&self) -> &str;

    /// Probe PATH and common install locations for this kernel.
    fn detect(&self) -> KernelDetection;

    /// Points this kernel at a specific executable ("设置 → 手动路径").
    /// `None` restores the normal PATH / common-install-dir search.
    fn set_executable_override(&self, _path: Option<std::path::PathBuf>) {}

    /// Native config file(s) this kernel reads provider settings from, used
    /// by the provider switcher (cc-switch style, see ADR-0003).
    fn config_paths(&self) -> Vec<PathBuf>;

    /// Start a live session: spawn the kernel process and begin translating
    /// its event stream. The returned [`KernelSession`] is the control side;
    /// its `subscribe()` yields the event side.
    fn start_session(&self, options: &SessionOptions) -> Result<Box<dyn KernelSession>>;

    /// Environment variables the kernel needs at spawn time to reach this
    /// provider. Implementations decide how the key travels (env reference
    /// resolved from the keyring, never plaintext on disk).
    fn session_env(&self, profile: &ProviderProfile, api_key: &str) -> Vec<(String, String)>;

    /// Write one provider profile into this kernel's native config files
    /// (atomic + backup). `api_key` is the secret fetched from the keyring;
    /// kernels that support environment references must not write it in
    /// plaintext.
    fn activate_provider(&self, profile: &ProviderProfile, api_key: Option<&str>) -> Result<()>;

    /// Reads the providers the user already configured in this kernel's
    /// native config. Returned profiles carry `native:`-prefixed ids and are
    /// shown alongside the app's own profiles (never persisted by the app).
    fn read_providers(&self) -> Result<Vec<ProviderProfile>>;

    /// Switches the kernel's default to a provider that already exists in
    /// its native config (no rewrite of the provider entry itself).
    fn activate_native_provider(&self, provider_key: &str, model: &str) -> Result<()>;

    /// Lists this kernel's persisted sessions for `cwd`, newest first.
    fn list_sessions(&self, cwd: &std::path::Path) -> Result<Vec<SessionSummary>>;

    /// Runs reconstructed from this kernel's own session logs for `cwd`,
    /// newest first. Kernels that cannot read their history return an empty
    /// list, in which case the cockpit only shows runs it recorded itself.
    fn session_runs(&self, cwd: &std::path::Path) -> Result<Vec<ah_domain::RunRecord>> {
        let _ = cwd;
        Ok(Vec::new())
    }

    /// Messages of one persisted session, oldest first (完整历史 view).
    fn session_transcript(
        &self,
        path: &std::path::Path,
    ) -> Result<Vec<ah_domain::TranscriptEntry>> {
        let _ = path;
        Ok(Vec::new())
    }

    /// MCP servers configured in this kernel's global config (P1.5).
    fn mcp_servers(&self) -> Result<Vec<McpServer>> {
        Ok(Vec::new())
    }

    /// Whether this kernel exposes an MCP configuration the app can manage.
    /// Kernels that answer `false` make the MCP page read-only instead of
    /// silently pretending a write succeeded.
    fn supports_mcp(&self) -> bool {
        false
    }

    /// Adds or replaces one MCP server in the kernel's global config
    /// (atomic + backup; unrelated keys preserved).
    fn add_mcp_server(&self, server: &McpServer) -> Result<()> {
        let _ = server;
        Err(ah_domain::Error::Storage(
            "this kernel has no MCP config".into(),
        ))
    }

    /// Removes one MCP server from the kernel's global config.
    fn remove_mcp_server(&self, name: &str) -> Result<()> {
        let _ = name;
        Err(ah_domain::Error::Storage(
            "this kernel has no MCP config".into(),
        ))
    }

    /// MCP servers in one scope: `None` = kernel global config, `Some(dir)`
    /// = the project's own config dir.
    fn mcp_servers_scoped(&self, project_dir: Option<&std::path::Path>) -> Result<Vec<McpServer>> {
        let _ = project_dir;
        Ok(Vec::new())
    }

    /// Adds or replaces one MCP server in the given scope (atomic + backup).
    fn add_mcp_server_scoped(
        &self,
        project_dir: Option<&std::path::Path>,
        server: &McpServer,
    ) -> Result<()> {
        let _ = (project_dir, server);
        Err(ah_domain::Error::Storage(
            "this kernel has no MCP config".into(),
        ))
    }

    /// Removes one MCP server from the given scope; unknown names are a no-op.
    fn remove_mcp_server_scoped(
        &self,
        project_dir: Option<&std::path::Path>,
        name: &str,
    ) -> Result<()> {
        let _ = (project_dir, name);
        Err(ah_domain::Error::Storage(
            "this kernel has no MCP config".into(),
        ))
    }

    /// File the given scope's MCP servers persist in; empty when the kernel
    /// has no MCP config.
    fn mcp_config_path(&self, project_dir: Option<&std::path::Path>) -> Result<std::path::PathBuf> {
        let _ = project_dir;
        Ok(std::path::PathBuf::new())
    }

    /// Reads MCP servers other tools configured on this machine, each with
    /// the source tool's label.
    fn scan_external_mcp(&self) -> Result<Vec<ScannedMcp>> {
        Err(ah_domain::Error::Storage(
            "this kernel cannot import MCP configs".into(),
        ))
    }

    /// Subagent definitions the kernel loads (P1.5 "Skills 管理").
    fn agent_defs(&self) -> Result<Vec<AgentDef>> {
        Ok(Vec::new())
    }

    /// Writes one subagent definition (`<name>.md` in the kernel's agent
    /// dir); rejects path-hostile names.
    fn save_agent_def(&self, def: &AgentDef) -> Result<()> {
        let _ = def;
        Ok(())
    }

    /// Deletes one subagent definition file.
    fn remove_agent_def(&self, name: &str) -> Result<()> {
        let _ = name;
        Ok(())
    }

    /// Whether the kernel lets the app edit its own model registry.
    fn supports_model_editing(&self) -> bool {
        false
    }

    /// Models declared in the kernel's own config (editable registry).
    fn config_models(&self) -> Result<Vec<ah_domain::ModelSpec>> {
        Ok(Vec::new())
    }

    /// Adds or replaces one model entry in the kernel's config
    /// (atomic + backup, unrelated keys preserved).
    fn save_model(&self, spec: &ah_domain::ModelSpec) -> Result<()> {
        let _ = spec;
        Err(ah_domain::Error::Storage(
            "this kernel has no editable model registry".into(),
        ))
    }

    /// Removes one model entry from the kernel's config.
    fn delete_model(&self, provider: &str, id: &str) -> Result<()> {
        let _ = (provider, id);
        Err(ah_domain::Error::Storage(
            "this kernel has no editable model registry".into(),
        ))
    }

    /// Writes the given model ids into this kernel's registry under the
    /// profile (creating the provider entry when missing). Used by the
    /// provider dialog's "获取模型" flow.
    fn write_provider_models(&self, profile: &ProviderProfile, model_ids: &[String]) -> Result<()> {
        for id in model_ids {
            self.save_model(&ah_domain::ModelSpec {
                provider: profile.id.clone(),
                id: id.clone(),
                name: id.clone(),
                api: None,
                reasoning: false,
                vision: false,
                context_window: None,
                max_tokens: None,
            })?;
        }
        Ok(())
    }

    /// Lists the models the kernel offers, without a live session (P1.5
    /// 模型页). Implementations may spawn a short-lived control session.
    fn catalog_models(&self) -> Result<Vec<ModelInfo>> {
        Ok(Vec::new())
    }

    /// The kernel's native settings document (e.g. pi `settings.json`).
    fn native_settings(&self) -> Result<serde_json::Value> {
        Ok(serde_json::json!({}))
    }

    /// Writes one key (dot paths create nested objects) into the kernel's
    /// native settings, preserving everything else (atomic + backup).
    fn write_native_setting(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        let _ = (key, value);
        Ok(())
    }
}
