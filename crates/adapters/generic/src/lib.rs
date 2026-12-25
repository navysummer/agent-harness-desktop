//! Generic CLI kernel adapter.
//!
//! One adapter per switchable agent CLI. Kernels without a streaming RPC
//! protocol (unlike the Pi adapter) run in *headless one-shot* mode: each
//! prompt spawns the CLI with the prompt as its final argument and streams
//! stdout back as text deltas. Detection, kernel switching and the cockpit's
//! run history work for every kernel; provider config management stays
//! kernel-specific (only kernels with a known native config implement it).

use std::io::BufRead;
use std::path::{Path, PathBuf};
use std::process::Child;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

use ah_domain::KernelEvent;
use ah_domain::{
    AgentDef, KernelDetection, KernelId, ModelInfo, ProviderProfile, Result, SessionSummary,
};
use ah_ports::adapter::{KernelAdapter, SessionOptions};
use ah_ports::session::{KernelSession, SessionError, SessionResult};

/// Static description of one switchable CLI kernel.
pub struct KernelSpec {
    /// Kernel id used across settings, runs and sessions.
    pub id: &'static str,
    /// Human-readable name shown in the kernel list.
    pub display: &'static str,
    /// Executable candidates, probed in order on `PATH`.
    pub exec_candidates: &'static [&'static str],
    /// Arguments that switch the CLI into headless/non-interactive mode.
    pub headless_args: &'static [&'static str],
    /// Arguments that print a version string, for detection.
    pub version_args: &'static [&'static str],
    /// Env var carrying the API key at session spawn.
    pub env_api_key: &'static str,
    /// Env var carrying the API base URL, when the CLI supports one.
    pub env_base_url: Option<&'static str>,
    /// Env var carrying the model id, when the CLI supports one.
    pub env_model: Option<&'static str>,
}

/// The switchable kernel catalogue (order = settings list order).
pub const KERNEL_SPECS: &[KernelSpec] = &[
    KernelSpec {
        id: "claude-code",
        display: "Claude Code",
        exec_candidates: &["claude"],
        headless_args: &["-p"],
        version_args: &["--version"],
        env_api_key: "ANTHROPIC_AUTH_TOKEN",
        env_base_url: Some("ANTHROPIC_BASE_URL"),
        env_model: Some("ANTHROPIC_MODEL"),
    },
    KernelSpec {
        id: "codex",
        display: "Codex",
        exec_candidates: &["codex"],
        headless_args: &["exec"],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
    },
    KernelSpec {
        id: "gemini-cli",
        display: "Gemini CLI",
        exec_candidates: &["gemini"],
        headless_args: &["-p"],
        version_args: &["--version"],
        env_api_key: "GEMINI_API_KEY",
        env_base_url: None,
        env_model: None,
    },
    KernelSpec {
        id: "grok-build",
        display: "Grok Build",
        exec_candidates: &["grok"],
        headless_args: &["build"],
        version_args: &["--version"],
        env_api_key: "XAI_API_KEY",
        env_base_url: Some("XAI_BASE_URL"),
        env_model: None,
    },
    KernelSpec {
        id: "opencode",
        display: "OpenCode",
        exec_candidates: &["opencode"],
        headless_args: &["run"],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
    },
    KernelSpec {
        id: "openclaw",
        display: "OpenClaw",
        exec_candidates: &["openclaw"],
        headless_args: &["run"],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
    },
    KernelSpec {
        id: "hermes",
        display: "Hermes",
        exec_candidates: &["hermes"],
        headless_args: &["run"],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
    },
    KernelSpec {
        id: "minimax-code",
        display: "MiniMax Code",
        exec_candidates: &["minimax-code", "minimax"],
        headless_args: &["run"],
        version_args: &["--version"],
        env_api_key: "MINIMAX_API_KEY",
        env_base_url: None,
        env_model: None,
    },
    KernelSpec {
        id: "kimi-code",
        display: "Kimi Code",
        exec_candidates: &["kimi-code", "kimi"],
        headless_args: &["run"],
        version_args: &["--version"],
        env_api_key: "MOONSHOT_API_KEY",
        env_base_url: Some("MOONSHOT_BASE_URL"),
        env_model: None,
    },
    KernelSpec {
        id: "deepseek-harness",
        display: "DeepSeek Harness",
        exec_candidates: &["deepseek-harness", "deepseek"],
        headless_args: &["run"],
        version_args: &["--version"],
        env_api_key: "DEEPSEEK_API_KEY",
        env_base_url: Some("DEEPSEEK_BASE_URL"),
        env_model: None,
    },
    KernelSpec {
        id: "antigravity",
        display: "Antigravity",
        exec_candidates: &["antigravity"],
        headless_args: &["run"],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
    },
    KernelSpec {
        id: "oh-my-pi",
        display: "Oh My Pi",
        exec_candidates: &["oh-my-pi", "omp"],
        headless_args: &["run"],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
    },
    KernelSpec {
        id: "zcode",
        display: "ZCode",
        exec_candidates: &["zcode"],
        headless_args: &["run"],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
    },
];

/// Adapter for one generic CLI kernel.
pub struct GenericCliAdapter {
    spec: &'static KernelSpec,
    id: KernelId,
}

impl GenericCliAdapter {
    /// Builds the adapter for the given spec.
    #[must_use]
    pub fn new(spec: &'static KernelSpec) -> Self {
        Self {
            spec,
            id: KernelId::new(spec.id),
        }
    }

    fn resolve_executable(&self) -> Option<PathBuf> {
        self.spec
            .exec_candidates
            .iter()
            .find_map(|exec| ah_infra::find_executable(exec))
    }
}

impl KernelAdapter for GenericCliAdapter {
    fn id(&self) -> KernelId {
        self.id.clone()
    }

    fn display_name(&self) -> &str {
        self.spec.display
    }

    fn detect(&self) -> KernelDetection {
        let Some(executable) = self.resolve_executable() else {
            return KernelDetection::not_installed(self.id.clone());
        };
        let version = std::process::Command::new(&executable)
            .args(self.spec.version_args)
            .output()
            .ok()
            .map(|out| String::from_utf8_lossy(&out.stdout).trim().to_owned())
            .filter(|v| !v.is_empty());
        KernelDetection {
            id: self.id.clone(),
            installed: true,
            version,
            executable: Some(executable.display().to_string()),
            fully_supported: false,
        }
    }

    fn config_paths(&self) -> Vec<PathBuf> {
        Vec::new()
    }

    fn start_session(&self, options: &SessionOptions) -> Result<Box<dyn KernelSession>> {
        let executable = self.resolve_executable().ok_or_else(|| {
            ah_domain::Error::UnknownKernel(format!("{} (not found)", self.spec.id))
        })?;
        Ok(Box::new(GenericCliSession {
            inner: Arc::new(Inner {
                executable,
                headless_args: self.spec.headless_args,
                extra_env: options.extra_env.clone(),
                cwd: options.cwd.clone(),
                running: AtomicBool::new(false),
                child: Mutex::new(None),
                senders: Mutex::new(Vec::new()),
                closed: AtomicBool::new(false),
            }),
        }))
    }

    fn session_env(&self, profile: &ProviderProfile, api_key: &str) -> Vec<(String, String)> {
        let mut env = vec![(self.spec.env_api_key.to_owned(), api_key.to_owned())];
        if let Some(base) = self
            .spec
            .env_base_url
            .filter(|_| !profile.base_url.is_empty())
        {
            env.push((base.to_owned(), profile.base_url.clone()));
        }
        if let Some(model) = self.spec.env_model.filter(|_| !profile.model.is_empty()) {
            env.push((model.to_owned(), profile.model.clone()));
        }
        env
    }

    fn activate_provider(&self, _profile: &ProviderProfile, _api_key: Option<&str>) -> Result<()> {
        // Activation is recorded in the cockpit's per-kernel provider store;
        // sessions receive the credentials via `session_env`, so no native
        // config write is needed for CLIs without a known provider file.
        Ok(())
    }

    fn read_providers(&self) -> Result<Vec<ProviderProfile>> {
        Ok(Vec::new())
    }

    fn activate_native_provider(&self, _provider_key: &str, _model: &str) -> Result<()> {
        Err(ah_domain::Error::Storage(format!(
            "{} 未接入供应商配置管理",
            self.spec.display
        )))
    }

    fn list_sessions(&self, _cwd: &Path) -> Result<Vec<SessionSummary>> {
        Ok(Vec::new())
    }

    fn agent_defs(&self) -> Result<Vec<AgentDef>> {
        Ok(Vec::new())
    }

    fn save_agent_def(&self, _def: &AgentDef) -> Result<()> {
        Err(ah_domain::Error::Storage(format!(
            "{} 暂不支持子智能体定义管理",
            self.spec.display
        )))
    }

    fn remove_agent_def(&self, _name: &str) -> Result<()> {
        Err(ah_domain::Error::Storage(format!(
            "{} 暂不支持子智能体定义管理",
            self.spec.display
        )))
    }
}

struct Inner {
    executable: PathBuf,
    headless_args: &'static [&'static str],
    extra_env: Vec<(String, String)>,
    cwd: PathBuf,
    running: AtomicBool,
    child: Mutex<Option<Child>>,
    senders: Mutex<Vec<Sender<KernelEvent>>>,
    closed: AtomicBool,
}

impl Inner {
    fn broadcast(&self, event: &KernelEvent) {
        self.senders
            .lock()
            .expect("poisoned senders")
            .retain(|tx| tx.send(event.clone()).is_ok());
    }

    fn run_prompt(&self, message: &str) {
        self.running.store(true, Ordering::SeqCst);
        let spawn = std::process::Command::new(&self.executable)
            .args(self.headless_args)
            .arg(message)
            .current_dir(&self.cwd)
            .envs(self.extra_env.iter().map(|(k, v)| (k.clone(), v.clone())))
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::null())
            .spawn();
        let mut process = match spawn {
            Ok(process) => process,
            Err(e) => {
                self.broadcast(&KernelEvent::Error {
                    message: format!("启动内核失败：{e}"),
                });
                self.running.store(false, Ordering::SeqCst);
                return;
            }
        };
        let stdout_pipe = process.stdout.take();
        self.child.lock().expect("poisoned child").replace(process);
        let Some(stdout) = stdout_pipe else {
            self.broadcast(&KernelEvent::Error {
                message: "内核没有可读取的输出".to_owned(),
            });
            self.running.store(false, Ordering::SeqCst);
            return;
        };
        let reader = std::io::BufReader::new(stdout);
        for line in reader.lines().map_while(std::result::Result::ok) {
            if self.closed.load(Ordering::SeqCst) {
                break;
            }
            if !line.trim().is_empty() {
                self.broadcast(&KernelEvent::TextDelta(format!("{line}\n")));
            }
        }
        let Some(mut child) = self.child.lock().expect("poisoned child").take() else {
            self.broadcast(&KernelEvent::Exited {
                code: None,
                message: String::new(),
            });
            self.running.store(false, Ordering::SeqCst);
            return;
        };
        let status = child.wait();
        match status {
            Ok(code) if code.success() => {
                self.broadcast(&KernelEvent::UsageReported {
                    cost_usd: 0.0,
                    total_tokens: 0,
                    input_tokens: 0,
                    output_tokens: 0,
                });
                self.broadcast(&KernelEvent::TurnFinished);
            }
            Ok(code) => {
                self.broadcast(&KernelEvent::Error {
                    message: format!("内核进程退出（code {}）", code.code().unwrap_or(-1)),
                });
                self.broadcast(&KernelEvent::Exited {
                    code: code.code(),
                    message: String::new(),
                });
            }
            Err(e) => self.broadcast(&KernelEvent::Error {
                message: format!("内核进程等待失败：{e}"),
            }),
        }
        self.child.lock().expect("poisoned child").take();
        self.running.store(false, Ordering::SeqCst);
    }
}

/// One headless CLI session: each `prompt()` runs the CLI once and streams
/// its stdout back as text deltas.
pub struct GenericCliSession {
    inner: Arc<Inner>,
}

impl KernelSession for GenericCliSession {
    fn prompt(&self, message: String) -> SessionResult<()> {
        if self.inner.closed.load(Ordering::SeqCst) {
            return Err(SessionError::Closed);
        }
        if self.inner.running.load(Ordering::SeqCst) {
            return Err(SessionError::CommandRejected(
                "上一条提示仍在运行".to_owned(),
            ));
        }
        let inner = Arc::clone(&self.inner);
        std::thread::spawn(move || inner.run_prompt(&message));
        Ok(())
    }

    fn abort(&self) -> SessionResult<()> {
        if let Some(child) = self.inner.child.lock().expect("poisoned child").as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.inner.running.store(false, Ordering::SeqCst);
        Ok(())
    }

    fn set_model(&self, _provider: &str, _model_id: &str) -> SessionResult<()> {
        Err(SessionError::CommandRejected(
            "该内核不支持会话内切换模型".to_owned(),
        ))
    }

    fn request_state(&self) -> SessionResult<ah_domain::KernelState> {
        Ok(ah_domain::KernelState {
            session_id: None,
            session_file: None,
            model: None,
            thinking_level: None,
            is_streaming: self.inner.running.load(Ordering::SeqCst),
        })
    }

    fn available_models(&self) -> SessionResult<Vec<ModelInfo>> {
        Ok(Vec::new())
    }

    fn set_thinking_level(&self, _level: &str) -> SessionResult<()> {
        Err(SessionError::CommandRejected(
            "该内核不支持会话内切换思考级别".to_owned(),
        ))
    }

    fn new_session(&self) -> SessionResult<()> {
        Ok(())
    }

    fn subscribe(&self) -> SessionResult<std::sync::mpsc::Receiver<KernelEvent>> {
        let (tx, rx) = std::sync::mpsc::channel();
        self.inner
            .senders
            .lock()
            .expect("poisoned senders")
            .push(tx);
        Ok(rx)
    }

    fn shutdown(&mut self) {
        self.inner.closed.store(true, Ordering::SeqCst);
        if let Some(child) = self.inner.child.lock().expect("poisoned child").as_mut() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec() -> &'static KernelSpec {
        KERNEL_SPECS
            .iter()
            .find(|s| s.id == "claude-code")
            .expect("claude-code spec")
    }

    #[test]
    fn ids_are_unique_and_non_empty() {
        let mut seen = std::collections::HashSet::new();
        for kernel in KERNEL_SPECS {
            assert!(!kernel.id.is_empty(), "empty kernel id");
            assert!(
                !kernel.exec_candidates.is_empty(),
                "no exec candidates for {}",
                kernel.id
            );
            assert!(seen.insert(kernel.id), "duplicate kernel id {}", kernel.id);
        }
        assert_eq!(KERNEL_SPECS.len(), 13);
    }

    #[test]
    fn adapter_id_matches_spec() {
        let adapter = GenericCliAdapter::new(spec());
        assert_eq!(adapter.id().0, "claude-code");
        assert_eq!(adapter.display_name(), "Claude Code");
    }

    #[test]
    fn read_providers_is_empty() {
        let adapter = GenericCliAdapter::new(spec());
        assert_eq!(adapter.read_providers().unwrap().len(), 0);
    }
}
