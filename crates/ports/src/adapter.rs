//! Port: one agent runtime (Pi, Claude Code, Codex, …) seen from the app side.
//!
//! The app never runs an agent loop itself; a kernel adapter owns spawning and
//! driving the external CLI process and translating its protocol into the
//! unified [`ah_domain::KernelEvent`] stream.

use std::path::PathBuf;

use ah_domain::{
    AgentDef, KernelDetection, KernelId, McpServer, ModelInfo, ProviderProfile, Result,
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

    /// MCP servers configured in this kernel's global config (P1.5).
    fn mcp_servers(&self) -> Result<Vec<McpServer>> {
        Ok(Vec::new())
    }

    /// Adds or replaces one MCP server in the kernel's global config
    /// (atomic + backup; unrelated keys preserved).
    fn add_mcp_server(&self, server: &McpServer) -> Result<()> {
        let _ = server;
        Ok(())
    }

    /// Removes one MCP server from the kernel's global config.
    fn remove_mcp_server(&self, name: &str) -> Result<()> {
        let _ = name;
        Ok(())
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
