//! Pi coding agent kernel adapter.
//!
//! - Detection: PATH scan (`pi` / `pi.exe`).
//! - Sessions: `pi --mode rpc --no-session`, JSONL in/out (docs/rpc.md).
//! - Provider switching (ADR-0003): writes `models.json` + `settings.json`
//!   in the agent directory (`~/.pi/agent` by default); the API key is
//!   referenced by `$ENV` name and injected at spawn time from the keyring.

mod config_writer;
mod protocol;
mod runs;
mod session;
mod sessions;

use std::path::PathBuf;

use ah_domain::{KernelDetection, KernelId, ProviderProfile, Result, SessionSummary};
use ah_ports::{KernelAdapter, KernelSession, SessionOptions};
use tracing::instrument;

pub use config_writer::provider_env_name;
pub use runs::{RunsCache, cached_runs_for_cwd, runs_from_session};

use crate::session::RpcSession;

pub struct PiKernelAdapter {
    search_paths: Vec<PathBuf>,
    /// Manual executable override (settings → 手动路径); wins over the search.
    executable_override: std::sync::Mutex<Option<PathBuf>>,
    agent_dir: PathBuf,
    runtime: tokio::runtime::Handle,
    /// Session-log parse cache (mtime → runs) for the console refresher.
    runs_cache: runs::RunsCache,
}

impl PiKernelAdapter {
    /// Production constructor: search the system `PATH`, agent dir
    /// `~/.pi/agent`, run sessions on `runtime`.
    #[must_use]
    pub fn from_env(runtime: tokio::runtime::Handle) -> Self {
        let mut search_paths: Vec<std::path::PathBuf> =
            std::env::var_os("PATH").map_or_default(|p| std::env::split_paths(&p).collect());
        search_paths.extend(ah_infra::executable_probe_dirs());
        Self::new(runtime, search_paths, default_agent_dir())
    }

    /// Test/sealed constructor with explicit search roots and agent dir.
    #[must_use]
    pub fn new(
        runtime: tokio::runtime::Handle,
        search_paths: Vec<PathBuf>,
        agent_dir: PathBuf,
    ) -> Self {
        Self {
            search_paths,
            executable_override: std::sync::Mutex::new(None),
            agent_dir,
            runtime,
            runs_cache: runs::RunsCache::default(),
        }
    }

    fn find_executable(&self) -> Option<PathBuf> {
        if let Ok(guard) = self.executable_override.lock()
            && let Some(path) = guard.as_ref()
            && path.is_file()
        {
            return Some(path.clone());
        }
        let exe_name = if cfg!(windows) { "pi.exe" } else { "pi" };
        self.search_paths.iter().find_map(|dir| {
            let candidate = dir.join(exe_name);
            candidate.is_file().then_some(candidate)
        })
    }
}

fn default_agent_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("PI_CODING_AGENT_DIR") {
        return PathBuf::from(dir);
    }
    std::env::var_os("HOME").map_or_else(
        || PathBuf::from(".pi").join("agent"),
        |h| PathBuf::from(h).join(".pi").join("agent"),
    )
}

/// Builds the pi RPC invocation for a session: `--fork`/`--session`
/// select the persisted history; bare sessions are ephemeral.
#[must_use]
pub fn rpc_session_args(options: &ah_ports::SessionOptions) -> Vec<String> {
    let mut args = vec!["--mode".to_owned(), "rpc".to_owned()];
    if let Some(fork_from) = &options.fork {
        args.push("--fork".to_owned());
        args.push(fork_from.display().to_string());
    } else if let Some(resume_from) = &options.resume {
        args.push("--session".to_owned());
        args.push(resume_from.display().to_string());
    } else {
        args.push("--no-session".to_owned());
    }
    if let Some(tools) = options
        .tools
        .as_deref()
        .filter(|tools| !tools.trim().is_empty())
    {
        args.push("--tools".to_owned());
        args.push(tools.trim().to_owned());
    }
    args
}

impl KernelAdapter for PiKernelAdapter {
    fn id(&self) -> KernelId {
        KernelId::new("pi")
    }

    fn display_name(&self) -> &'static str {
        "Pi Coding Agent"
    }

    fn set_executable_override(&self, path: Option<PathBuf>) {
        if let Ok(mut guard) = self.executable_override.lock() {
            *guard = path;
        }
    }

    #[instrument(skip(self), name = "kernel.detect")]
    fn detect(&self) -> KernelDetection {
        match self.find_executable() {
            Some(executable) => {
                tracing::info!(executable = %executable.display(), "pi kernel found");
                KernelDetection {
                    id: self.id(),
                    installed: true,
                    version: None, // `pi --version` probing arrives with M2 polish
                    executable: Some(executable.to_string_lossy().into_owned()),
                    // Node-based kernels on arm32 are best-effort (plan §2.4).
                    fully_supported: !cfg!(all(target_os = "linux", target_arch = "arm")),
                }
            }
            None => KernelDetection::not_installed(self.id()),
        }
    }

    fn config_paths(&self) -> Vec<PathBuf> {
        vec![
            self.agent_dir.join("models.json"),
            self.agent_dir.join("settings.json"),
        ]
    }

    #[instrument(skip(self, options), name = "kernel.start_session")]
    fn start_session(&self, options: &SessionOptions) -> Result<Box<dyn KernelSession>> {
        let Some(executable) = self.find_executable() else {
            return Err(ah_domain::Error::UnknownKernel(
                "pi (not found on PATH)".into(),
            ));
        };
        let args = rpc_session_args(options);
        let session = RpcSession::spawn(
            self.runtime.clone(),
            &executable.to_string_lossy(),
            &args,
            &options.cwd,
            &options.extra_env,
        )?;
        Ok(Box::new(session))
    }

    #[instrument(skip(self, api_key), name = "kernel.activate_provider")]
    fn activate_provider(&self, profile: &ProviderProfile, api_key: Option<&str>) -> Result<()> {
        config_writer::activate(&self.agent_dir, profile, api_key)
    }

    fn session_env(&self, profile: &ProviderProfile, api_key: &str) -> Vec<(String, String)> {
        vec![(provider_env_name(&profile.id), api_key.to_owned())]
    }

    fn read_providers(&self) -> Result<Vec<ProviderProfile>> {
        Ok(config_writer::read_providers(&self.agent_dir))
    }

    fn activate_native_provider(&self, provider_key: &str, model: &str) -> Result<()> {
        config_writer::activate_existing(&self.agent_dir, provider_key, model)
    }

    fn mcp_servers(&self) -> Result<Vec<ah_domain::McpServer>> {
        config_writer::read_mcp_servers(&self.agent_dir)
    }

    fn add_mcp_server(&self, server: &ah_domain::McpServer) -> Result<()> {
        config_writer::write_mcp_server(&self.agent_dir, server)
    }

    fn remove_mcp_server(&self, name: &str) -> Result<()> {
        config_writer::remove_mcp_server(&self.agent_dir, name)
    }

    fn supports_mcp(&self) -> bool {
        true
    }

    fn mcp_servers_scoped(
        &self,
        project_dir: Option<&std::path::Path>,
    ) -> Result<Vec<ah_domain::McpServer>> {
        config_writer::read_mcp_servers_at(&config_writer::mcp_file_for(
            &self.agent_dir,
            project_dir,
        ))
    }

    fn add_mcp_server_scoped(
        &self,
        project_dir: Option<&std::path::Path>,
        server: &ah_domain::McpServer,
    ) -> Result<()> {
        config_writer::write_mcp_server_at(
            &config_writer::mcp_file_for(&self.agent_dir, project_dir),
            server,
        )
    }

    fn remove_mcp_server_scoped(
        &self,
        project_dir: Option<&std::path::Path>,
        name: &str,
    ) -> Result<()> {
        config_writer::remove_mcp_server_at(
            &config_writer::mcp_file_for(&self.agent_dir, project_dir),
            name,
        )
    }

    fn mcp_config_path(&self, project_dir: Option<&std::path::Path>) -> Result<std::path::PathBuf> {
        Ok(config_writer::mcp_file_for(&self.agent_dir, project_dir))
    }

    fn scan_external_mcp(&self) -> Result<Vec<ah_domain::ScannedMcp>> {
        Ok(config_writer::scan_external_mcp_servers())
    }

    fn agent_defs(&self) -> Result<Vec<ah_domain::AgentDef>> {
        Ok(config_writer::read_agent_defs(&self.agent_dir))
    }

    fn save_agent_def(&self, def: &ah_domain::AgentDef) -> Result<()> {
        config_writer::write_agent_def(&self.agent_dir, def)
    }

    fn remove_agent_def(&self, name: &str) -> Result<()> {
        config_writer::delete_agent_def(&self.agent_dir, name)
    }

    fn catalog_models(&self) -> Result<Vec<ah_domain::ModelInfo>> {
        let executable = self
            .find_executable()
            .ok_or_else(|| ah_domain::Error::UnknownKernel("pi (not found on PATH)".into()))?;
        let args = vec![
            "--mode".to_owned(),
            "rpc".to_owned(),
            "--no-session".to_owned(),
        ];
        let mut session = session::RpcSession::spawn(
            self.runtime.clone(),
            &executable.to_string_lossy(),
            &args,
            std::path::Path::new("."),
            &[],
        )?;
        let models = session
            .available_models()
            .map_err(|e| ah_domain::Error::Storage(e.to_string()));
        session.shutdown();
        models
    }

    fn session_transcript(
        &self,
        path: &std::path::Path,
    ) -> Result<Vec<ah_domain::TranscriptEntry>> {
        Ok(sessions::transcript(path))
    }

    fn supports_model_editing(&self) -> bool {
        true
    }

    fn config_models(&self) -> Result<Vec<ah_domain::ModelSpec>> {
        config_writer::read_config_models(&self.agent_dir)
    }

    fn save_model(&self, spec: &ah_domain::ModelSpec) -> Result<()> {
        config_writer::save_config_model(&self.agent_dir, spec)
    }

    fn delete_model(&self, provider: &str, id: &str) -> Result<()> {
        config_writer::delete_config_model(&self.agent_dir, provider, id)
    }

    fn write_provider_models(&self, profile: &ProviderProfile, model_ids: &[String]) -> Result<()> {
        config_writer::write_provider_models(&self.agent_dir, profile, model_ids)
    }

    fn native_settings(&self) -> Result<serde_json::Value> {
        config_writer::read_native_settings(&self.agent_dir)
    }

    fn write_native_setting(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        config_writer::write_native_setting(&self.agent_dir, key, value)
    }

    fn list_sessions(&self, cwd: &std::path::Path) -> Result<Vec<SessionSummary>> {
        Ok(sessions::list_sessions(&self.agent_dir, cwd))
    }

    /// Runs derived from pi's own session logs (see `runs.rs`), so history
    /// created outside this app still shows up in the cockpit.
    fn session_runs(&self, cwd: &std::path::Path) -> Result<Vec<ah_domain::RunRecord>> {
        Ok(runs::cached_runs_for_cwd(
            &self.agent_dir,
            cwd,
            &self.runs_cache,
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executable_override_wins_over_the_search_path() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime");
        let dir = std::env::temp_dir().join(format!("ah-pi-override-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let exe = dir.join(if cfg!(windows) { "pi.exe" } else { "pi" });
        std::fs::write(&exe, b"").expect("write fake exe");
        let override_path = dir.join("custom-pi");
        std::fs::write(&override_path, b"").expect("write override");

        let adapter =
            PiKernelAdapter::new(runtime.handle().clone(), vec![dir.clone()], dir.clone());
        adapter.set_executable_override(Some(override_path.clone()));
        let detection = adapter.detect();
        assert_eq!(
            detection.executable.as_deref(),
            Some(override_path.to_string_lossy().as_ref())
        );

        // Clearing the override falls back to the normal search.
        adapter.set_executable_override(None);
        let detection = adapter.detect();
        assert_eq!(
            detection.executable.as_deref(),
            Some(exe.to_string_lossy().as_ref())
        );
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn detect_reports_missing_kernel() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime");
        let adapter = PiKernelAdapter::new(
            runtime.handle().clone(),
            vec![PathBuf::from("/nonexistent-ah-test")],
            PathBuf::from("/tmp"),
        );
        let detection = adapter.detect();
        assert!(!detection.installed);
        assert_eq!(detection.id, adapter.id());
    }

    #[test]
    fn detect_finds_executable_in_search_path() {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("runtime");
        let dir = std::env::temp_dir().join(format!("ah-pi-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let exe = dir.join(if cfg!(windows) { "pi.exe" } else { "pi" });
        std::fs::write(&exe, b"").expect("write fake exe");
        let adapter =
            PiKernelAdapter::new(runtime.handle().clone(), vec![dir.clone()], dir.clone());
        let detection = adapter.detect();
        assert!(detection.installed);
        assert_eq!(
            detection.executable.as_deref(),
            Some(exe.to_string_lossy().as_ref())
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}

#[cfg(test)]
mod session_args_tests {
    use super::*;

    #[test]
    fn session_args_select_resume_fork_or_ephemeral() {
        let mut options = ah_ports::SessionOptions::default();
        assert_eq!(
            rpc_session_args(&options),
            vec![
                "--mode".to_owned(),
                "rpc".to_owned(),
                "--no-session".to_owned()
            ]
        );
        options.resume = Some(std::path::PathBuf::from("/s/a.jsonl"));
        assert!(rpc_session_args(&options).contains(&"--session".to_owned()));
        options.fork = Some(std::path::PathBuf::from("/s/b.jsonl"));
        let args = rpc_session_args(&options);
        assert!(args.contains(&"--fork".to_owned()));
        assert!(
            !args.contains(&"--session".to_owned()),
            "fork wins over resume"
        );
    }
}

#[cfg(test)]
mod tools_args_tests {
    use super::*;

    #[test]
    fn tools_allowlist_adds_flag() {
        let mut options = ah_ports::SessionOptions::default();
        assert!(!rpc_session_args(&options).contains(&"--tools".to_owned()));
        options.tools = Some("read,edit".into());
        let args = rpc_session_args(&options);
        assert!(args.contains(&"--tools".to_owned()));
        assert!(args.contains(&"read,edit".to_owned()));
        options.tools = Some("   ".into());
        assert!(!rpc_session_args(&options).contains(&"--tools".to_owned()));
    }
}

#[cfg(test)]
mod catalog_tests {
    use super::*;

    /// Real-kernel check: spawns a temporary RPC session and lists models.
    /// Ignored by default; run with `cargo test -p ah-kernel-pi -- --ignored`.
    #[test]
    #[ignore = "requires the pi binary installed on this machine"]
    fn real_pi_catalog_models() {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .enable_all()
            .build()
            .expect("runtime");
        let adapter = PiKernelAdapter::from_env(runtime.handle().clone());
        let models = adapter.catalog_models().expect("catalog_models");
        assert!(!models.is_empty(), "pi should expose at least one model");
        for model in models.iter().take(3) {
            println!(
                "{}/{} · {} · api={:?} reasoning={} vision={} ctx={:?}",
                model.provider,
                model.model_id,
                model.name,
                model.api,
                model.reasoning,
                model.vision,
                model.context_window
            );
        }
        assert!(
            models.iter().any(|m| m.context_window.is_some()),
            "pi reports a context window for at least one model"
        );
        assert!(
            models.iter().any(|m| m.reasoning),
            "pi reports a reasoning flag for at least one model"
        );
    }
}
