//! UI-facing application state: owns the kernel service and renders its
//! snapshots into plain data the Slint layer maps onto its models.

use ah_domain::{KernelDetection, KernelId, ProviderProfile, SessionSummary};
use ah_services::KernelService;

use crate::chat::ChatHub;

/// The file currently open in the editor, watched for external changes.
#[derive(Debug, Clone)]
pub struct OpenFileWatch {
    pub path: std::path::PathBuf,
    pub mtime: Option<std::time::SystemTime>,
    pub size: u64,
}

/// Services bundle passed to [`AppState::new`] (keeps the constructor's
/// arity lint-clean as services accumulate).
pub struct AppServices {
    pub kernel: std::sync::Arc<KernelService>,
    pub files: std::sync::Arc<ah_services::FileService>,
    pub git: std::sync::Arc<ah_services::GitService>,
    pub runs: std::sync::Arc<ah_services::RunService>,
    pub prompts: std::sync::Arc<ah_services::PromptService>,
    pub checkpoints: std::sync::Arc<ah_services::CheckpointService>,
    pub settings: std::sync::Arc<dyn ah_ports::UiSettingsStore>,
    /// The app config root (logs and settings.json live here).
    pub config_dir: std::path::PathBuf,
}

/// One row of the providers table: (id, name, url, model, active, native,
/// masked account, last update).
pub type ProviderRowData = (
    String,
    String,
    String,
    String,
    bool,
    bool,
    String,
    Option<u64>,
);

pub struct AppState {
    kernel: std::sync::Arc<KernelService>,
    files: std::sync::Arc<ah_services::FileService>,
    git: std::sync::Arc<ah_services::GitService>,
    runs: std::sync::Arc<ah_services::RunService>,
    prompts: std::sync::Arc<ah_services::PromptService>,
    checkpoints: std::sync::Arc<ah_services::CheckpointService>,
    settings: std::sync::Arc<dyn ah_ports::UiSettingsStore>,
    texts: std::sync::RwLock<crate::text::UiTexts>,
    tools_allowlist: std::sync::RwLock<String>,
    active_run: std::sync::Mutex<Option<u64>>,
    open_file: std::sync::Mutex<Option<OpenFileWatch>>,
    runs_cache: std::sync::Mutex<Vec<ah_domain::RunRecord>>,
    /// Last model catalog returned by the kernel, for provider table stats.
    catalog_cache: std::sync::Mutex<Vec<ah_domain::ModelInfo>>,
    current_kernel: std::sync::RwLock<KernelId>,
    /// One live chat session (controller + event stream + view model).
    pub chat: std::sync::Mutex<ChatHub>,
    /// Working directory sessions run in (a project picker arrives in M3).
    project_dir: std::sync::RwLock<std::path::PathBuf>,
    /// App config root (logs, settings.json).
    pub config_dir: std::path::PathBuf,
    /// Persisted sessions of the current kernel for `project_dir`, newest
    /// first; index-mapped to the history combo box.
    sessions: std::sync::RwLock<Vec<SessionSummary>>,
}

impl AppState {
    pub fn new(
        services: AppServices,
        default_kernel: KernelId,
        project_dir: std::path::PathBuf,
    ) -> Self {
        let mut language = services.settings.language();
        if language.is_empty() {
            language = ah_infra::system_language().unwrap_or_else(|| "zh".to_owned());
        }
        let texts = crate::text::texts_for(&language);
        let AppServices {
            kernel,
            files,
            git,
            runs,
            prompts,
            checkpoints,
            settings,
            config_dir,
        } = services;
        Self {
            config_dir,
            kernel,
            files,
            git,
            runs,
            prompts,
            checkpoints,
            tools_allowlist: std::sync::RwLock::new(settings.tools_allowlist()),
            settings,
            texts: std::sync::RwLock::new(texts),
            active_run: std::sync::Mutex::new(None),
            open_file: std::sync::Mutex::new(None),
            runs_cache: std::sync::Mutex::new(Vec::new()),
            catalog_cache: std::sync::Mutex::new(Vec::new()),
            current_kernel: std::sync::RwLock::new(default_kernel),
            chat: std::sync::Mutex::new(ChatHub::new()),
            project_dir: std::sync::RwLock::new(project_dir),
            sessions: std::sync::RwLock::new(Vec::new()),
        }
    }

    #[must_use]
    pub fn files(&self) -> &std::sync::Arc<ah_services::FileService> {
        &self.files
    }

    #[must_use]
    pub fn git(&self) -> &std::sync::Arc<ah_services::GitService> {
        &self.git
    }

    #[must_use]
    pub fn runs(&self) -> &std::sync::Arc<ah_services::RunService> {
        &self.runs
    }

    #[must_use]
    pub fn prompts(&self) -> &std::sync::Arc<ah_services::PromptService> {
        &self.prompts
    }

    /// Whether the dark ink theme is active (drives std-widget palette).
    #[must_use]
    pub fn text_dark(&self) -> bool {
        self.ui_settings().dark_theme()
    }

    #[must_use]
    pub fn ui_settings(&self) -> &std::sync::Arc<dyn ah_ports::UiSettingsStore> {
        &self.settings
    }

    /// Persists the opened project across runs.
    pub fn remember_project(&self, dir: &std::path::Path) {
        let _ = self.settings.set_last_project(&dir.to_string_lossy());
    }

    #[must_use]
    pub fn budget_usd(&self) -> f64 {
        self.settings.budget_usd()
    }

    /// Persists the per-session spend ceiling.
    pub fn set_budget_usd(&self, budget_usd: f64) -> Result<(), String> {
        self.settings
            .set_budget_usd(budget_usd)
            .map_err(|e| e.to_string())
    }

    #[must_use]
    pub fn tools_allowlist(&self) -> String {
        self.tools_allowlist
            .read()
            .expect("poisoned tools")
            .trim()
            .to_owned()
    }

    /// Persists the tool allowlist; applies to future sessions.
    pub fn set_tools_allowlist(&self, allowlist: &str) -> Result<(), String> {
        self.settings
            .set_tools_allowlist(allowlist)
            .map_err(|e| e.to_string())?;
        allowlist
            .trim()
            .to_owned()
            .clone_into(&mut self.tools_allowlist.write().expect("poisoned tools"));
        Ok(())
    }

    #[must_use]
    pub fn checkpoints(&self) -> &std::sync::Arc<ah_services::CheckpointService> {
        &self.checkpoints
    }

    /// Snapshot of the current project directory.
    #[must_use]
    pub fn project_dir(&self) -> std::path::PathBuf {
        self.project_dir
            .read()
            .expect("poisoned project_dir")
            .clone()
    }

    /// Switches the project directory; fails on non-directories.
    pub fn set_project_dir(&self, dir: &std::path::Path) -> Result<(), String> {
        if !dir.is_dir() {
            return Err(format!("不是目录：{}", dir.display()));
        }
        *self.project_dir.write().expect("poisoned project_dir") = dir.to_path_buf();
        self.refresh_sessions();
        Ok(())
    }

    #[must_use]
    pub fn text(&self) -> crate::text::UiTexts {
        *self.texts.read().expect("poisoned texts")
    }

    /// Persists the language choice and switches the in-memory texts.
    pub fn set_language(&self, language: &str) -> Result<(), String> {
        self.settings
            .set_language(language)
            .map_err(|e| e.to_string())?;
        let resolved = if language.is_empty() {
            ah_infra::system_language().unwrap_or_else(|| "zh".to_owned())
        } else {
            language.to_owned()
        };
        *self.texts.write().expect("poisoned texts") = crate::text::texts_for(&resolved);
        Ok(())
    }

    /// Records a new run and makes it the active one.
    pub fn start_run(&self, kernel: &str, prompt: &str) -> Option<u64> {
        let id = self
            .runs
            .start_run(kernel, &self.project_dir(), None, prompt)
            .ok()?;
        *self.active_run.lock().ok()? = Some(id);
        Some(id)
    }

    /// Records the open file's stat snapshot for external-change watching.
    pub fn note_open_file(&self, path: &std::path::Path) {
        let watch = std::fs::metadata(path).ok().map(|meta| OpenFileWatch {
            path: path.to_path_buf(),
            mtime: meta.modified().ok(),
            size: meta.len(),
        });
        if let Ok(mut slot) = self.open_file.lock() {
            *slot = watch;
        }
    }

    #[must_use]
    pub fn open_file_watch(&self) -> Option<OpenFileWatch> {
        self.open_file.lock().ok()?.clone()
    }

    /// Stores the recent-run listing for the detail view.
    pub fn set_runs_cache(&self, records: Vec<ah_domain::RunRecord>) {
        if let Ok(mut cache) = self.runs_cache.lock() {
            *cache = records;
        }
    }

    /// Stores the last model catalog and returns its snapshot.
    pub fn set_model_catalog(&self, models: Vec<ah_domain::ModelInfo>) {
        if let Ok(mut cache) = self.catalog_cache.lock() {
            *cache = models;
        }
    }

    /// Snapshot of the last model catalog.
    #[must_use]
    pub fn model_catalog(&self) -> Vec<ah_domain::ModelInfo> {
        match self.catalog_cache.lock() {
            Ok(cache) => cache.clone(),
            Err(_) => Vec::new(),
        }
    }

    /// Run record by UI row index (rows are newest-first).
    pub fn run_at(&self, index: usize) -> Option<ah_domain::RunRecord> {
        let cache = self.runs_cache.lock().ok()?;
        let len = cache.len();
        (index < len).then(|| cache[len - 1 - index].clone())
    }

    #[must_use]
    pub fn active_run_id(&self) -> Option<u64> {
        *self.active_run.lock().ok()?
    }

    /// Takes the active run id out (so a run is finished at most once).
    pub fn take_active_run(&self) -> Option<u64> {
        self.active_run.lock().ok()?.take()
    }

    /// Reloads the persisted-session list for the current kernel.
    pub fn refresh_sessions(&self) {
        let list = self.kernel.list_sessions(&self.project_dir());
        *self.sessions.write().expect("poisoned sessions") = list;
    }

    /// `(label, file)` pairs for the history combo box.
    #[must_use]
    pub fn history_rows(&self) -> Vec<(String, std::path::PathBuf)> {
        self.sessions
            .read()
            .expect("poisoned sessions")
            .iter()
            .map(|s| (history_label(&s.started_at, &s.title), s.file.clone()))
            .collect()
    }

    #[must_use]
    pub fn session_file_at(&self, index: usize) -> Option<std::path::PathBuf> {
        self.sessions
            .read()
            .expect("poisoned sessions")
            .get(index)
            .map(|s| s.file.clone())
    }

    /// The UI settings store (language, appearance, allowlist, budget).
    #[must_use]
    pub fn settings(&self) -> &std::sync::Arc<dyn ah_ports::UiSettingsStore> {
        &self.settings
    }

    #[must_use]
    pub fn kernel(&self) -> &std::sync::Arc<KernelService> {
        &self.kernel
    }

    #[must_use]
    pub fn current_kernel(&self) -> KernelId {
        self.current_kernel.read().expect("poisoned").clone()
    }

    pub fn set_current_kernel(&self, id: KernelId) {
        *self.current_kernel.write().expect("poisoned") = id;
    }

    /// `(id, display_name, status_text, is_active)` per detected kernel.
    #[must_use]
    pub fn kernel_rows(&self) -> Vec<(String, String, String, bool)> {
        self.kernel
            .detect_all()
            .iter()
            .map(|d: &KernelDetection| {
                let status = if d.installed {
                    match (&d.version, d.fully_supported) {
                        (Some(v), true) => format!("已安装 · v{v}"),
                        (Some(_), false) => "已安装 · 实验支持".to_owned(),
                        (None, true) => "已安装".to_owned(),
                        (None, false) => "已安装 · 实验支持（内核依赖受限）".to_owned(),
                    }
                } else {
                    "未检测到".to_owned()
                };
                let current = self.current_kernel();
                (d.id.0.clone(), d.id.0.clone(), status, d.id == current)
            })
            .collect()
    }

    /// `(id, name, base_url, model, is_active, native)` per provider
    /// profile — stored entries merged with the kernel's native config.
    #[must_use]
    pub fn provider_rows(&self, kernel: &KernelId) -> Vec<ProviderRowData> {
        self.kernel
            .list_providers_merged(kernel)
            .iter()
            .map(|p: &ProviderProfile| {
                (
                    p.id.clone(),
                    p.name.clone(),
                    p.base_url.clone(),
                    p.model.clone(),
                    p.active,
                    p.id.starts_with("native:"),
                    Self::masked_account(p),
                    p.updated_at,
                )
            })
            .collect()
    }

    /// Masked description of where a provider's key lives; never the secret.
    fn masked_account(profile: &ProviderProfile) -> String {
        if !profile.api_key_expr.is_empty() {
            "已配置（命令表达式）".to_owned()
        } else if !profile.api_key_ref.is_empty() {
            "已配置（钥匙串）".to_owned()
        } else {
            "未配置密钥".to_owned()
        }
    }

    /// One-line summary for the status bar.
    #[must_use]
    pub fn status_line(&self) -> String {
        let current = self.current_kernel();
        let installed: Vec<String> = self
            .kernel
            .detect_all()
            .iter()
            .map(|d| {
                if d.installed {
                    format!("{} ✓", d.id)
                } else {
                    format!("{} ✗", d.id)
                }
            })
            .collect();
        if installed.is_empty() {
            format!("内核: {current} · 未检测到任何内核")
        } else {
            format!("内核: {current} · {}", installed.join(", "))
        }
    }
}

/// `MM-DD HH:MM · title` for the history combo box; falls back to the raw
/// timestamp when parsing fails.
fn history_label(started_at: &str, title: &str) -> String {
    let stamp = started_at.get(..16).unwrap_or(started_at).replace('T', " ");
    if title.is_empty() {
        stamp
    } else {
        format!("{stamp} · {title}")
    }
}
