//! Generic CLI kernel adapter.
//!
//! One adapter per switchable agent CLI. Kernels without a streaming RPC
//! protocol (unlike the Pi adapter) run in *headless one-shot* mode: each
//! prompt spawns the CLI with the prompt as its final argument and streams
//! stdout back as text deltas. Detection, kernel switching and the cockpit's
//! run history work for every kernel; provider config management stays
//! kernel-specific (only kernels with a known native config implement it).

mod config;
mod sessions;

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
    /// Flag that must precede the prompt when the CLI takes it as a value
    /// (`kimi -p <msg>`, `hermes -z <msg>`). `None` = plain positional
    /// prompt after `headless_args`.
    pub prompt_flag: Option<&'static str>,
    /// Config files this kernel reads (home-relative, `~/…`), shown in the
    /// settings overview and used by provider writing.
    pub config_files: &'static [&'static str],
    /// Whether the CLI has a one-shot headless mode the app can drive.
    /// Launcher-style CLIs (dsh profiles) set this to `false`.
    pub one_shot: bool,
    /// Install / uninstall shell commands, one pair per host platform.
    pub install: InstallCommands,
}

/// Which host platform's package-manager commands to show.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HostPlatform {
    MacOs,
    Linux,
    Windows,
}

impl HostPlatform {
    /// The platform this process runs on.
    #[must_use]
    pub fn current() -> Self {
        if cfg!(target_os = "macos") {
            Self::MacOs
        } else if cfg!(target_os = "windows") {
            Self::Windows
        } else {
            Self::Linux
        }
    }

    /// Short label shown next to the commands (`macOS` / `Linux` / `Windows`).
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Self::MacOs => "macOS",
            Self::Linux => "Linux",
            Self::Windows => "Windows",
        }
    }
}

/// One platform's `(install, uninstall)` command pair.
pub type CommandPair = (&'static str, &'static str);

/// Install / uninstall commands of one kernel, per platform. The install and
/// uninstall commands always come from the same package manager (npm ↔ npm,
/// brew ↔ brew, curl ↔ curl), so the pair stays consistent.
#[derive(Debug, Clone, Copy)]
pub struct InstallCommands {
    pub macos: CommandPair,
    pub linux: CommandPair,
    pub windows: CommandPair,
}

impl InstallCommands {
    /// The pair for `platform`.
    #[must_use]
    pub fn for_platform(self, platform: HostPlatform) -> CommandPair {
        match platform {
            HostPlatform::MacOs => self.macos,
            HostPlatform::Linux => self.linux,
            HostPlatform::Windows => self.windows,
        }
    }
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
        prompt_flag: None,
        config_files: &["~/.claude/settings.json", "~/.claude.json"],
        one_shot: true,
        install: InstallCommands {
            macos: (
                "brew install --cask claude-code",
                "brew uninstall --cask claude-code",
            ),
            linux: (
                "npm install -g @anthropic-ai/claude-code@latest",
                "npm uninstall -g @anthropic-ai/claude-code",
            ),
            windows: (
                "npm install -g @anthropic-ai/claude-code@latest",
                "npm uninstall -g @anthropic-ai/claude-code",
            ),
        },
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
        prompt_flag: None,
        config_files: &["~/.codex/config.toml"],
        one_shot: true,
        install: InstallCommands {
            macos: ("brew install --cask codex", "brew uninstall --cask codex"),
            linux: (
                "npm install -g @openai/codex@latest",
                "npm uninstall -g @openai/codex",
            ),
            windows: (
                "npm install -g @openai/codex@latest",
                "npm uninstall -g @openai/codex",
            ),
        },
    },
    KernelSpec {
        id: "gemini-cli",
        display: "Gemini CLI",
        exec_candidates: &["gemini"],
        headless_args: &["-p"],
        version_args: &["--version"],
        env_api_key: "GEMINI_API_KEY",
        env_base_url: Some("GOOGLE_GEMINI_BASE_URL"),
        env_model: Some("GEMINI_MODEL"),
        prompt_flag: None,
        config_files: &["~/.gemini/settings.json"],
        one_shot: true,
        install: InstallCommands {
            macos: (
                "brew install gemini-cli",
                "brew uninstall --formula gemini-cli",
            ),
            linux: (
                "npm install -g @google/gemini-cli@latest",
                "npm uninstall -g @google/gemini-cli",
            ),
            windows: (
                "npm install -g @google/gemini-cli@latest",
                "npm uninstall -g @google/gemini-cli",
            ),
        },
    },
    KernelSpec {
        id: "grok-build",
        display: "Grok Build",
        exec_candidates: &["grok", "gork"],
        headless_args: &["agent"],
        version_args: &["--version"],
        env_api_key: "XAI_API_KEY",
        env_base_url: Some("XAI_BASE_URL"),
        env_model: None,
        prompt_flag: None,
        config_files: &["~/.grok/config.toml", "~/.grok/auth.json"],
        one_shot: true,
        install: InstallCommands {
            macos: (
                "npm install -g @xai-official/grok@latest",
                "npm uninstall -g @xai-official/grok",
            ),
            linux: (
                "npm install -g @xai-official/grok@latest",
                "npm uninstall -g @xai-official/grok",
            ),
            windows: (
                "npm install -g @xai-official/grok@latest",
                "npm uninstall -g @xai-official/grok",
            ),
        },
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
        prompt_flag: None,
        config_files: &["~/.config/opencode/opencode.jsonc"],
        one_shot: true,
        install: InstallCommands {
            macos: (
                "brew install anomalyco/tap/opencode-v2",
                "brew uninstall --formula anomalyco/tap/opencode-v2",
            ),
            linux: (
                "npm install -g @opencode/cli@latest",
                "npm uninstall -g @opencode/cli",
            ),
            windows: (
                "npm install -g @opencode/cli@latest",
                "npm uninstall -g @opencode/cli",
            ),
        },
    },
    KernelSpec {
        id: "openclaw",
        display: "OpenClaw",
        exec_candidates: &["openclaw"],
        headless_args: &["agent", "--local"],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
        prompt_flag: Some("-m"),
        config_files: &["~/.openclaw"],
        one_shot: true,
        install: InstallCommands {
            macos: (
                "npm install -g openclaw@latest",
                "npm uninstall -g openclaw",
            ),
            linux: (
                "npm install -g openclaw@latest",
                "npm uninstall -g openclaw",
            ),
            windows: (
                "npm install -g openclaw@latest",
                "npm uninstall -g openclaw",
            ),
        },
    },
    KernelSpec {
        id: "hermes",
        display: "Hermes",
        exec_candidates: &["hermes"],
        headless_args: &[],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
        prompt_flag: Some("-z"),
        config_files: &["~/.hermes/config.yaml"],
        one_shot: true,
        install: InstallCommands {
            macos: (
                "curl -fsSL https://hermes-agent.nousresearch.com/install.sh | bash",
                "hermes uninstall --yes",
            ),
            linux: (
                "curl -fsSL https://hermes-agent.nousresearch.com/install.sh | bash",
                "hermes uninstall --yes",
            ),
            windows: (
                "iex (irm https://hermes-agent.nousresearch.com/install.ps1)",
                "hermes uninstall --yes",
            ),
        },
    },
    KernelSpec {
        id: "minimax-code",
        display: "MiniMax Code",
        exec_candidates: &["mcode", "minimax-code"],
        headless_args: &["exec"],
        version_args: &["--version"],
        env_api_key: "MINIMAX_API_KEY",
        env_base_url: None,
        env_model: None,
        prompt_flag: None,
        config_files: &["~/.minimax-code/install.json"],
        one_shot: true,
        install: InstallCommands {
            macos: (
                "npm install -g @minimax-ai/code@latest",
                "npm uninstall -g @minimax-ai/code",
            ),
            linux: (
                "npm install -g @minimax-ai/code@latest",
                "npm uninstall -g @minimax-ai/code",
            ),
            windows: (
                "npm install -g @minimax-ai/code@latest",
                "npm uninstall -g @minimax-ai/code",
            ),
        },
    },
    KernelSpec {
        id: "kimi-code",
        display: "Kimi Code",
        exec_candidates: &["kimi", "kimi-code"],
        headless_args: &[],
        version_args: &["--version"],
        env_api_key: "KIMI_API_KEY",
        env_base_url: Some("KIMI_BASE_URL"),
        env_model: Some("KIMI_MODEL"),
        prompt_flag: Some("-p"),
        config_files: &["~/.kimi-code/config.toml"],
        one_shot: true,
        install: InstallCommands {
            macos: (
                "npm install -g @moonshot-ai/kimi-code",
                "npm uninstall -g @moonshot-ai/kimi-code",
            ),
            linux: (
                "npm install -g @moonshot-ai/kimi-code",
                "npm uninstall -g @moonshot-ai/kimi-code",
            ),
            windows: (
                "npm install -g @moonshot-ai/kimi-code",
                "npm uninstall -g @moonshot-ai/kimi-code",
            ),
        },
    },
    KernelSpec {
        id: "deepseek-harness",
        display: "DeepSeek Harness",
        exec_candidates: &["dsh", "deepseek-harness"],
        headless_args: &[],
        version_args: &["--version"],
        env_api_key: "DEEPSEEK_API_KEY",
        env_base_url: Some("DEEPSEEK_BASE_URL"),
        env_model: None,
        prompt_flag: None,
        config_files: &["~/.dsh/.credentials.yaml", "~/.dsh/profiles"],
        one_shot: false,
        install: InstallCommands {
            macos: (
                "npm install -g @deepseek-ai/dsh@latest",
                "npm uninstall -g @deepseek-ai/dsh",
            ),
            linux: (
                "npm install -g @deepseek-ai/dsh@latest",
                "npm uninstall -g @deepseek-ai/dsh",
            ),
            windows: (
                "npm install -g @deepseek-ai/dsh@latest",
                "npm uninstall -g @deepseek-ai/dsh",
            ),
        },
    },
    KernelSpec {
        id: "antigravity",
        display: "Antigravity",
        exec_candidates: &["agy", "antigravity"],
        headless_args: &["-p"],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
        prompt_flag: None,
        config_files: &["~/.gemini/settings.json"],
        one_shot: true,
        install: InstallCommands {
            macos: (
                "brew install --cask antigravity-cli",
                "brew uninstall --cask antigravity-cli",
            ),
            linux: (
                "curl -fsSL https://antigravity.google/cli/install.sh | bash",
                "",
            ),
            windows: ("irm https://antigravity.google/cli/install.ps1 | iex", ""),
        },
    },
    KernelSpec {
        id: "oh-my-pi",
        display: "Oh My Pi",
        exec_candidates: &["omp", "oh-my-pi"],
        headless_args: &["-p"],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
        prompt_flag: None,
        config_files: &["~/.omp/agent/config.yml", "~/.omp/agent/models.yml"],
        one_shot: true,
        install: InstallCommands {
            macos: (
                "brew install can1357/tap/omp",
                "brew uninstall --formula can1357/tap/omp",
            ),
            linux: (
                "curl -fsSL https://omp.sh/install | sh",
                "curl -fsSL https://omp.sh/install | sh -s -- --uninstall",
            ),
            windows: (
                "irm https://omp.sh/install.ps1 | iex",
                "& ([scriptblock]::Create((irm https://omp.sh/install.ps1))) -Uninstall",
            ),
        },
    },
    KernelSpec {
        id: "zcode",
        display: "ZCode",
        exec_candidates: &["zcode"],
        headless_args: &[],
        version_args: &["--version"],
        env_api_key: "OPENAI_API_KEY",
        env_base_url: Some("OPENAI_BASE_URL"),
        env_model: None,
        prompt_flag: None,
        config_files: &[
            "~/.zcode/v2/setting.json",
            "~/.zcode/v2/provider_config.json",
        ],
        one_shot: false,
        install: InstallCommands {
            macos: ("npm install -g zcode-cli", "npm uninstall -g zcode-cli"),
            linux: ("npm install -g zcode-cli", "npm uninstall -g zcode-cli"),
            windows: ("npm install -g zcode-cli", "npm uninstall -g zcode-cli"),
        },
    },
    KernelSpec {
        id: "stepcode",
        display: "StepCode",
        exec_candidates: &["step"],
        headless_args: &["-p"],
        version_args: &["--version"],
        env_api_key: "STEP_API_KEY",
        env_base_url: Some("STEP_BASE_URL"),
        env_model: Some("STEP_MODEL"),
        prompt_flag: None,
        config_files: &["~/.stepcode/config.toml", "~/.stepcode/models.json"],
        one_shot: true,
        install: InstallCommands {
            macos: (
                "curl -fsSL https://static-openapi.stepfun.com/stepcode/install.sh | bash",
                "",
            ),
            linux: (
                "curl -fsSL https://static-openapi.stepfun.com/stepcode/install.sh | bash",
                "",
            ),
            windows: (
                "irm https://static-openapi.stepfun.com/stepcode/install.ps1 | iex",
                "",
            ),
        },
    },
];

/// Human-readable display name of a kernel id (falls back to the id).
#[must_use]
pub fn kernel_display(id: &str) -> String {
    if id == "pi" {
        return "Pi".to_owned();
    }
    KERNEL_SPECS
        .iter()
        .find(|spec| spec.id == id)
        .map_or_else(|| id.to_owned(), |spec| spec.display.to_owned())
}

/// Install / uninstall shell commands of one kernel for `platform`
/// (empty when unknown). The pair always comes from the same package
/// manager, so `npm install` is paired with `npm uninstall` and so on.
#[must_use]
pub fn kernel_commands(id: &str, platform: HostPlatform) -> (&'static str, &'static str) {
    if id == "pi" {
        // Pi is the built-in default kernel and lives in its own crate.
        return match platform {
            HostPlatform::Windows => (
                "irm https://pi.dev/install.ps1 | iex",
                "npm uninstall -g @earendil-works/pi-coding-agent",
            ),
            HostPlatform::MacOs | HostPlatform::Linux => (
                "curl -fsSL https://pi.dev/install.sh | sh",
                "npm uninstall -g @earendil-works/pi-coding-agent",
            ),
        };
    }
    KERNEL_SPECS
        .iter()
        .find(|spec| spec.id == id)
        .map_or(("", ""), |spec| spec.install.for_platform(platform))
}

/// Expands a leading `~/` against `home`.
fn expand_home(home: &Path, raw: &str) -> PathBuf {
    match raw.strip_prefix("~/") {
        Some(rest) => home.join(rest),
        None => PathBuf::from(raw),
    }
}

/// Adapter for one generic CLI kernel.
pub struct GenericCliAdapter {
    spec: &'static KernelSpec,
    id: KernelId,
    /// Manual executable override (settings → 手动路径); wins over the search.
    executable_override: std::sync::Mutex<Option<PathBuf>>,
}

impl GenericCliAdapter {
    /// Builds the adapter for the given spec.
    #[must_use]
    pub fn new(spec: &'static KernelSpec) -> Self {
        Self {
            executable_override: std::sync::Mutex::new(None),
            spec,
            id: KernelId::new(spec.id),
        }
    }

    fn resolve_executable(&self) -> Option<PathBuf> {
        if let Ok(guard) = self.executable_override.lock()
            && let Some(path) = guard.as_ref()
            && path.is_file()
        {
            return Some(path.clone());
        }
        self.spec
            .exec_candidates
            .iter()
            .find_map(|exec| ah_infra::find_executable(exec))
    }

    /// The config file the native-settings page edits: the first configured
    /// file that exists, else the first one listed.
    fn primary_config(&self) -> Option<PathBuf> {
        let home = ah_infra::home_dir()?;
        let paths: Vec<PathBuf> = self
            .spec
            .config_files
            .iter()
            .map(|raw| expand_home(&home, raw))
            .collect();
        paths
            .iter()
            .find(|path| path.exists())
            .cloned()
            .or_else(|| paths.first().cloned())
    }

    /// Directory holding this kernel's `*.md` subagent definitions, when the
    /// kernel supports them.
    fn agents_dir(&self) -> Option<PathBuf> {
        let home = ah_infra::home_dir()?;
        config::agents_dir(self.spec.id).map(|raw| expand_home(&home, raw))
    }

    /// File + format of this kernel's MCP configuration for one scope.
    fn mcp_target(
        &self,
        project_dir: Option<&std::path::Path>,
    ) -> Result<(PathBuf, config::McpConfig)> {
        // dsh has no global file: its MCP servers live in the active
        // profile's `cordis.patch.yml` loader list.
        if self.spec.id == "deepseek-harness" {
            let home = ah_infra::home_dir()
                .ok_or_else(|| ah_domain::Error::Storage("找不到用户主目录".into()))?;
            let path = config::dsh_profile_patch(&home).ok_or_else(|| {
                ah_domain::Error::Storage(
                    "未找到 dsh profile（~/.dsh/profiles/），无法管理 MCP 配置".into(),
                )
            })?;
            return Ok((path, config::dsh_mcp_config()));
        }
        let config = config::mcp_config(self.spec.id).ok_or_else(|| {
            ah_domain::Error::Storage(format!("{} 暂不支持 MCP 配置管理", self.spec.display))
        })?;
        if let Some(dir) = project_dir
            && let Some(file) = config::project_mcp_file(self.spec.id)
        {
            return Ok((dir.join(file), config));
        }
        let home = ah_infra::home_dir()
            .ok_or_else(|| ah_domain::Error::Storage("找不到用户主目录".into()))?;
        Ok((expand_home(&home, config.file), config))
    }
}

impl KernelAdapter for GenericCliAdapter {
    fn id(&self) -> KernelId {
        self.id.clone()
    }

    fn display_name(&self) -> &str {
        self.spec.display
    }

    fn set_executable_override(&self, path: Option<PathBuf>) {
        if let Ok(mut guard) = self.executable_override.lock() {
            *guard = path;
        }
    }

    fn detect(&self) -> KernelDetection {
        let Some(executable) = self.resolve_executable() else {
            return KernelDetection::not_installed(self.id.clone());
        };
        // Never block the caller: some CLIs hang on `--version`.
        let version = ah_infra::probe_version(
            &executable,
            self.spec.version_args,
            std::time::Duration::from_millis(1_500),
        );
        KernelDetection {
            id: self.id.clone(),
            installed: true,
            version,
            executable: Some(executable.display().to_string()),
            fully_supported: false,
        }
    }

    fn config_paths(&self) -> Vec<PathBuf> {
        let Some(home) = ah_infra::home_dir() else {
            return Vec::new();
        };
        self.spec
            .config_files
            .iter()
            .map(|raw| expand_home(&home, raw))
            .collect()
    }

    fn start_session(&self, options: &SessionOptions) -> Result<Box<dyn KernelSession>> {
        if !self.spec.one_shot {
            return Err(ah_domain::Error::Storage(format!(
                "{} 没有一次性无头模式（启动器型 CLI），仅支持检测与配置查看",
                self.spec.display
            )));
        }
        let executable = self.resolve_executable().ok_or_else(|| {
            ah_domain::Error::UnknownKernel(format!("{} (not found)", self.spec.id))
        })?;
        Ok(Box::new(GenericCliSession {
            inner: Arc::new(Inner {
                executable,
                headless_args: self.spec.headless_args,
                prompt_flag: self.spec.prompt_flag,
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

    fn activate_provider(&self, profile: &ProviderProfile, api_key: Option<&str>) -> Result<()> {
        // Kernels whose provider file is known get the profile written into
        // it (atomic + backup). The others receive the credentials through
        // `session_env` at spawn time, so there is nothing to write.
        let Some(flavor) = config::provider_flavor(self.spec.id) else {
            return Ok(());
        };
        let Some(home) = ah_infra::home_dir() else {
            return Ok(());
        };
        config::write_provider(
            flavor,
            &config::provider_path(flavor, &home),
            profile,
            api_key,
        )
    }

    fn read_providers(&self) -> Result<Vec<ProviderProfile>> {
        let Some(flavor) = config::provider_flavor(self.spec.id) else {
            return Ok(Vec::new());
        };
        let Some(home) = ah_infra::home_dir() else {
            return Ok(Vec::new());
        };
        config::read_providers(flavor, &config::provider_path(flavor, &home))
    }

    fn activate_native_provider(&self, provider_key: &str, model: &str) -> Result<()> {
        let Some(flavor) = config::provider_flavor(self.spec.id) else {
            return Err(ah_domain::Error::Storage(format!(
                "{} 未接入供应商配置管理",
                self.spec.display
            )));
        };
        let Some(home) = ah_infra::home_dir() else {
            return Err(ah_domain::Error::Storage(format!(
                "{} 没有已知的配置文件",
                self.spec.display
            )));
        };
        config::activate_native_provider(
            flavor,
            &config::provider_path(flavor, &home),
            provider_key,
            model,
        )
    }

    fn list_sessions(&self, cwd: &Path) -> Result<Vec<SessionSummary>> {
        let Some(format) = sessions::session_format(self.spec.id) else {
            return Ok(Vec::new());
        };
        let Some(home) = ah_infra::home_dir() else {
            return Ok(Vec::new());
        };
        Ok(sessions::list_sessions(format, &home, cwd))
    }

    fn session_transcript(
        &self,
        path: &std::path::Path,
    ) -> Result<Vec<ah_domain::TranscriptEntry>> {
        let Some(format) = sessions::session_format(self.spec.id) else {
            return Ok(Vec::new());
        };
        Ok(sessions::transcript(format, path))
    }

    fn session_runs(&self, cwd: &Path) -> Result<Vec<ah_domain::RunRecord>> {
        let Some(format) = sessions::session_format(self.spec.id) else {
            return Ok(Vec::new());
        };
        let Some(home) = ah_infra::home_dir() else {
            return Ok(Vec::new());
        };
        Ok(sessions::runs(format, self.spec.id, &home, cwd))
    }

    fn agent_defs(&self) -> Result<Vec<AgentDef>> {
        Ok(self
            .agents_dir()
            .map_or_else(Vec::new, |dir| config::read_agent_defs(&dir)))
    }

    fn save_agent_def(&self, def: &AgentDef) -> Result<()> {
        let dir = self.agents_dir().ok_or_else(|| {
            ah_domain::Error::Storage(format!("{} 暂不支持子智能体定义管理", self.spec.display))
        })?;
        config::write_agent_def(&dir, def)
    }

    fn remove_agent_def(&self, name: &str) -> Result<()> {
        let dir = self.agents_dir().ok_or_else(|| {
            ah_domain::Error::Storage(format!("{} 暂不支持子智能体定义管理", self.spec.display))
        })?;
        config::delete_agent_def(&dir, name)
    }

    fn supports_mcp(&self) -> bool {
        if self.spec.id == "deepseek-harness" {
            return ah_infra::home_dir()
                .is_some_and(|home| config::dsh_profile_patch(&home).is_some());
        }
        config::mcp_config(self.spec.id).is_some()
    }

    fn mcp_servers(&self) -> Result<Vec<ah_domain::McpServer>> {
        let (path, config) = self.mcp_target(None)?;
        config::read_servers(&path, &config)
    }

    fn add_mcp_server(&self, server: &ah_domain::McpServer) -> Result<()> {
        let (path, config) = self.mcp_target(None)?;
        config::write_server(&path, &config, server)
    }

    fn remove_mcp_server(&self, name: &str) -> Result<()> {
        let (path, config) = self.mcp_target(None)?;
        config::remove_server(&path, &config, name)
    }

    fn mcp_servers_scoped(
        &self,
        project_dir: Option<&std::path::Path>,
    ) -> Result<Vec<ah_domain::McpServer>> {
        let (path, config) = self.mcp_target(project_dir)?;
        config::read_servers(&path, &config)
    }

    fn add_mcp_server_scoped(
        &self,
        project_dir: Option<&std::path::Path>,
        server: &ah_domain::McpServer,
    ) -> Result<()> {
        let (path, config) = self.mcp_target(project_dir)?;
        config::write_server(&path, &config, server)
    }

    fn remove_mcp_server_scoped(
        &self,
        project_dir: Option<&std::path::Path>,
        name: &str,
    ) -> Result<()> {
        let (path, config) = self.mcp_target(project_dir)?;
        config::remove_server(&path, &config, name)
    }

    fn mcp_config_path(&self, project_dir: Option<&std::path::Path>) -> Result<std::path::PathBuf> {
        let (path, _) = self.mcp_target(project_dir)?;
        Ok(path)
    }

    fn scan_external_mcp(&self) -> Result<Vec<ah_domain::ScannedMcp>> {
        Ok(config::scan_external_mcp())
    }

    fn supports_model_editing(&self) -> bool {
        true
    }

    /// The model this kernel is configured to use: for the generic CLIs the
    /// "model registry" is the kernel's own `model` setting.
    fn config_models(&self) -> Result<Vec<ah_domain::ModelSpec>> {
        let settings = self.native_settings()?;
        let Some(model) = settings
            .get(config::model_key(self.spec.id))
            .and_then(serde_json::Value::as_str)
        else {
            return Ok(Vec::new());
        };
        let model = model.trim();
        if model.is_empty() {
            return Ok(Vec::new());
        }
        Ok(vec![ah_domain::ModelSpec {
            provider: self.spec.id.to_owned(),
            id: model.to_owned(),
            name: model.to_owned(),
            api: None,
            reasoning: false,
            vision: false,
            context_window: None,
            max_tokens: None,
        }])
    }

    fn save_model(&self, spec: &ah_domain::ModelSpec) -> Result<()> {
        spec.validate().map_err(ah_domain::Error::InvalidProfile)?;
        self.write_native_setting(config::model_key(self.spec.id), &serde_json::json!(spec.id))
    }

    fn delete_model(&self, _provider: &str, _id: &str) -> Result<()> {
        let path = self.primary_config().ok_or_else(|| {
            ah_domain::Error::Storage(format!("{} 没有已知的配置文件", self.spec.display))
        })?;
        config::remove_setting(&path, config::model_key(self.spec.id))
    }

    fn catalog_models(&self) -> Result<Vec<ah_domain::ModelInfo>> {
        Ok(self
            .config_models()?
            .into_iter()
            .map(|spec| ah_domain::ModelInfo {
                provider: spec.provider,
                model_id: spec.id,
                name: spec.name,
                api: spec.api,
                reasoning: spec.reasoning,
                vision: spec.vision,
                context_window: spec.context_window,
            })
            .collect())
    }

    fn native_settings(&self) -> Result<serde_json::Value> {
        let path = self.primary_config().ok_or_else(|| {
            ah_domain::Error::Storage(format!("{} 没有已知的配置文件", self.spec.display))
        })?;
        config::read_settings(&path)
    }

    fn write_native_setting(&self, key: &str, value: &serde_json::Value) -> Result<()> {
        let path = self.primary_config().ok_or_else(|| {
            ah_domain::Error::Storage(format!("{} 没有已知的配置文件", self.spec.display))
        })?;
        config::write_setting(&path, key, value)
    }
}

struct Inner {
    executable: PathBuf,
    headless_args: &'static [&'static str],
    /// Flag taking the prompt as its value (`-p`, `-z`, `-m`), if any.
    prompt_flag: Option<&'static str>,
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
        let mut command = std::process::Command::new(&self.executable);
        command.args(self.headless_args);
        if let Some(flag) = self.prompt_flag {
            command.arg(flag);
        }
        let spawn = command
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
        assert_eq!(KERNEL_SPECS.len(), 14);
    }

    #[test]
    fn env_vars_match_what_the_clis_read() {
        // Verified against the installed binaries (2026-12-28).
        let spec = |id: &str| {
            KERNEL_SPECS
                .iter()
                .find(|spec| spec.id == id)
                .unwrap_or_else(|| panic!("spec {id}"))
        };
        let gemini = spec("gemini-cli");
        assert_eq!(gemini.env_api_key, "GEMINI_API_KEY");
        assert_eq!(gemini.env_base_url, Some("GOOGLE_GEMINI_BASE_URL"));
        assert_eq!(gemini.env_model, Some("GEMINI_MODEL"));
        let kimi = spec("kimi-code");
        assert_eq!(kimi.env_api_key, "KIMI_API_KEY");
        assert_eq!(kimi.env_base_url, Some("KIMI_BASE_URL"));
        assert_eq!(kimi.env_model, Some("KIMI_MODEL"));
        let stepcode = spec("stepcode");
        assert_eq!(stepcode.env_api_key, "STEP_API_KEY");
        assert_eq!(stepcode.env_base_url, Some("STEP_BASE_URL"));
        assert_eq!(stepcode.env_model, Some("STEP_MODEL"));
    }

    #[test]
    fn adapter_id_matches_spec() {
        let adapter = GenericCliAdapter::new(spec());
        assert_eq!(adapter.id().0, "claude-code");
        assert_eq!(adapter.display_name(), "Claude Code");
    }

    /// Real-machine probe: prints what is installed and where. Run with
    /// `cargo test -p ah-kernel-generic -- --ignored --nocapture`.
    #[test]
    #[ignore = "probes the local machine's installed CLIs"]
    fn detect_installed_kernels_on_this_machine() {
        for spec in KERNEL_SPECS {
            let adapter = GenericCliAdapter::new(spec);
            let detection = adapter.detect();
            let paths = adapter
                .config_paths()
                .iter()
                .map(|p| {
                    format!(
                        "{} {}",
                        p.display(),
                        if p.exists() { "[ok]" } else { "[missing]" }
                    )
                })
                .collect::<Vec<_>>()
                .join(", ");
            println!(
                "{:<17} {:<10} {:<40} one_shot={:<5} config: {paths}",
                spec.id,
                if detection.installed {
                    "installed"
                } else {
                    "NOT FOUND"
                },
                detection.executable.as_deref().unwrap_or("-"),
                spec.one_shot,
            );
        }
    }

    #[test]
    fn read_providers_is_empty() {
        let adapter = GenericCliAdapter::new(spec());
        assert_eq!(adapter.read_providers().unwrap().len(), 0);
    }
}
