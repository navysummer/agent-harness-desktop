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
    pub pets: std::sync::Arc<ah_services::PetService>,
    pub themes: std::sync::Arc<ah_services::ThemeService>,
    pub market: std::sync::Arc<ah_services::MarketService>,
    pub backup: std::sync::Arc<ah_services::BackupService>,
    pub updates: std::sync::Arc<ah_services::UpdateService>,
    /// Multi-kernel parallel session orchestration (P2-13).
    pub orchestrations: std::sync::Arc<ah_services::OrchestrationService>,
    /// Remote host pairing + remote session control (设置 → 远程).
    pub remote: std::sync::Arc<ah_services::RemoteService>,
    /// Voice input: microphone capture + realtime voice service (语音输入).
    pub voice_input: std::sync::Arc<ah_services::VoiceInputService>,
    pub settings: std::sync::Arc<dyn ah_ports::UiSettingsStore>,
    /// Keyring-backed secrets (provider keys, realtime voice key).
    pub secrets: std::sync::Arc<dyn ah_ports::SecretStore>,
    /// Raw file store for files outside the project root (`AGENTS.md`).
    pub text_files: std::sync::Arc<dyn ah_ports::FileStore>,
    /// The app config root (logs and settings.json live here).
    pub config_dir: std::path::PathBuf,
    /// Where `tracing` writes its daily log files (resolved by the
    /// composition root, so this layer never reaches into infra).
    pub log_dir: std::path::PathBuf,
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
    KeySource,
    Option<u64>,
    // Number of kernels this provider was authorized into (0 = none).
    usize,
);

/// Where a profile's secret comes from (drives the masked badge).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KeySource {
    Keyring,
    Expression,
    Missing,
}

/// Disk-backed facts the console panes render. Refreshed off the UI thread
/// (see [`AppState::refresh_console_facts`]) so the 60 ms chat poll never
/// reads the run journal from the event loop.
#[derive(Debug, Default, Clone)]
pub struct ConsoleFacts {
    /// Newest-last run records, as loaded from the journal.
    pub records: Vec<ah_domain::RunRecord>,
    /// Checkpoints, oldest first.
    pub checkpoints: Vec<ah_domain::Checkpoint>,
    /// Number of prompt templates.
    pub prompts: usize,
}

pub struct AppState {
    kernel: std::sync::Arc<KernelService>,
    files: std::sync::Arc<ah_services::FileService>,
    git: std::sync::Arc<ah_services::GitService>,
    runs: std::sync::Arc<ah_services::RunService>,
    prompts: std::sync::Arc<ah_services::PromptService>,
    checkpoints: std::sync::Arc<ah_services::CheckpointService>,
    pets: std::sync::Arc<ah_services::PetService>,
    themes: std::sync::Arc<ah_services::ThemeService>,
    market: std::sync::Arc<ah_services::MarketService>,
    backup: std::sync::Arc<ah_services::BackupService>,
    updates: std::sync::Arc<ah_services::UpdateService>,
    orchestrations: std::sync::Arc<ah_services::OrchestrationService>,
    remote: std::sync::Arc<ah_services::RemoteService>,
    voice_input: std::sync::Arc<ah_services::VoiceInputService>,
    /// The dictation session in progress, if any (composer microphone).
    voice_session: std::sync::Mutex<Option<ah_services::VoiceSession>>,
    /// The in-process remote service, when the user started it from
    /// 设置 → 远程 on this machine.
    local_remote: std::sync::Mutex<Option<LocalRemoteServer>>,
    settings: std::sync::Arc<dyn ah_ports::UiSettingsStore>,
    secrets: std::sync::Arc<dyn ah_ports::SecretStore>,
    text_files: std::sync::Arc<dyn ah_ports::FileStore>,
    texts: std::sync::RwLock<crate::text::UiTexts>,
    tools_allowlist: std::sync::RwLock<String>,
    active_run: std::sync::Mutex<Option<u64>>,
    open_file: std::sync::Mutex<Option<OpenFileWatch>>,
    facts: std::sync::Mutex<ConsoleFacts>,
    /// Last model catalog returned by the kernel, for provider table stats.
    catalog_cache: std::sync::Mutex<Vec<ah_domain::ModelInfo>>,
    current_kernel: std::sync::RwLock<KernelId>,
    /// Cached kernel detections (probing spawns processes; never on the UI
    /// thread more than once).
    detections: std::sync::RwLock<Vec<KernelDetection>>,
    /// One live chat session (controller + event stream + view model).
    pub chat: std::sync::Mutex<ChatHub>,
    /// Working directory sessions run in (a project picker arrives in M3).
    project_dir: std::sync::RwLock<std::path::PathBuf>,
    /// App config root (logs, settings.json).
    pub config_dir: std::path::PathBuf,
    /// Directory of the daily log files (settings page "open logs").
    log_dir: std::path::PathBuf,
    /// Images attached to the next prompt (composer chips) + display names.
    pending_images: std::sync::Mutex<Vec<(String, ah_domain::ImageAttachment)>>,
    /// Project whose MCP config the settings page edits.
    mcp_project: std::sync::RwLock<std::path::PathBuf>,
    /// Orchestration plan being edited in the UI (P2-13).
    orch_draft: std::sync::Mutex<OrchDraft>,
    /// Id of the plan selected in the plan list (empty = none).
    orch_selected: std::sync::RwLock<String>,
    /// Finished runs loaded from the journal (newest first).
    orch_history: std::sync::Mutex<Vec<ah_domain::PlanRunRecord>>,
    /// Index into [`Self::orch_history`] currently shown in the results list.
    orch_history_selected: std::sync::RwLock<Option<usize>>,
    /// Remote host selected in 设置 → 远程 (empty = none).
    remote_selected: std::sync::RwLock<String>,
    /// Incremental text of the remote prompt currently streaming.
    remote_stream: std::sync::Mutex<RemoteStream>,
    /// Last remote directory listing (远端文件), kept so a row click knows
    /// whether the entry is a directory without another round trip.
    remote_entries: std::sync::Mutex<Vec<ah_domain::RemoteEntry>>,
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
            pets,
            themes,
            market,
            backup,
            updates,
            orchestrations,
            remote,
            voice_input,
            settings,
            secrets,
            text_files,
            config_dir,
            log_dir,
        } = services;
        Self {
            config_dir,
            log_dir,
            kernel,
            files,
            git,
            runs,
            prompts,
            checkpoints,
            pets,
            themes,
            market,
            backup,
            updates,
            orchestrations,
            remote,
            voice_input,
            voice_session: std::sync::Mutex::new(None),
            local_remote: std::sync::Mutex::new(None),
            tools_allowlist: std::sync::RwLock::new(settings.tools_allowlist()),
            settings,
            secrets,
            text_files,
            texts: std::sync::RwLock::new(texts),
            active_run: std::sync::Mutex::new(None),
            open_file: std::sync::Mutex::new(None),
            facts: std::sync::Mutex::new(ConsoleFacts::default()),
            catalog_cache: std::sync::Mutex::new(Vec::new()),
            current_kernel: std::sync::RwLock::new(default_kernel),
            detections: std::sync::RwLock::new(Vec::new()),
            chat: std::sync::Mutex::new(ChatHub::new()),
            project_dir: std::sync::RwLock::new(project_dir.clone()),
            pending_images: std::sync::Mutex::new(Vec::new()),
            mcp_project: std::sync::RwLock::new(project_dir),
            orch_draft: std::sync::Mutex::new(OrchDraft::default()),
            orch_selected: std::sync::RwLock::new(String::new()),
            orch_history: std::sync::Mutex::new(Vec::new()),
            orch_history_selected: std::sync::RwLock::new(None),
            remote_selected: std::sync::RwLock::new(String::new()),
            remote_stream: std::sync::Mutex::new(RemoteStream::default()),
            remote_entries: std::sync::Mutex::new(Vec::new()),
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

    #[must_use]
    pub fn pets(&self) -> &std::sync::Arc<ah_services::PetService> {
        &self.pets
    }

    #[must_use]
    pub fn themes(&self) -> &std::sync::Arc<ah_services::ThemeService> {
        &self.themes
    }

    #[must_use]
    pub fn market(&self) -> &std::sync::Arc<ah_services::MarketService> {
        &self.market
    }

    #[must_use]
    pub fn backup(&self) -> &std::sync::Arc<ah_services::BackupService> {
        &self.backup
    }

    #[must_use]
    pub fn updates(&self) -> &std::sync::Arc<ah_services::UpdateService> {
        &self.updates
    }

    /// Multi-kernel orchestration (P2-13).
    #[must_use]
    pub fn orchestrations(&self) -> &std::sync::Arc<ah_services::OrchestrationService> {
        &self.orchestrations
    }

    /// Remote host pairing + remote session control.
    #[must_use]
    pub fn remote(&self) -> &std::sync::Arc<ah_services::RemoteService> {
        &self.remote
    }

    /// Voice input (microphone + realtime voice service).
    #[must_use]
    pub fn voice_input(&self) -> &std::sync::Arc<ah_services::VoiceInputService> {
        &self.voice_input
    }

    /// Whether a dictation session is running.
    #[must_use]
    pub fn is_listening(&self) -> bool {
        self.voice_session.lock().is_ok_and(|slot| slot.is_some())
    }

    /// Starts a dictation session (blocking: call from a worker thread) and
    /// remembers it.
    pub fn start_listening(
        &self,
        settings: &ah_domain::VoiceSettings,
        api_key: Option<&str>,
    ) -> Result<(), String> {
        let session = self
            .voice_input()
            .start(settings, api_key, std::time::Duration::from_secs(120))
            .map_err(|e| e.to_string())?;
        if let Ok(mut slot) = self.voice_session.lock() {
            *slot = Some(session);
        }
        Ok(())
    }

    /// Takes the running dictation session (stops it at the caller's leisure).
    pub fn take_voice_session(&self) -> Option<ah_services::VoiceSession> {
        self.voice_session.lock().ok()?.take()
    }

    /// Starts the in-process remote service (this machine as a remote host)
    /// and returns its base URL plus the pairing token. Idempotent: starting
    /// twice returns the running instance.
    pub fn start_local_remote(
        &self,
        bind: &str,
        token: Option<String>,
    ) -> Result<(String, String), String> {
        if let Ok(slot) = self.local_remote.lock()
            && let Some(server) = slot.as_ref()
        {
            return Ok((server.url.clone(), server.token.clone()));
        }
        let token = token
            .filter(|token| !token.trim().is_empty())
            .unwrap_or_else(ah_remote_server::generate_token);
        let host = std::sync::Arc::new(ah_services::KernelHostBridge::new(
            std::sync::Arc::clone(&self.kernel),
            std::sync::Arc::clone(&self.text_files),
        ));
        // The file routes are limited to the configured roots (设置 → 远程).
        let roots = ah_domain::parse_roots(&self.settings.remote_roots());
        let config = ah_remote_server::ServerConfig::new(token.clone())
            .with_bind(bind)
            .with_roots(roots);
        let handle = ah_remote_server::start(&config, host).map_err(|e| e.to_string())?;
        let url = handle.base_url();
        if let Ok(mut slot) = self.local_remote.lock() {
            *slot = Some(LocalRemoteServer {
                url: url.clone(),
                token: token.clone(),
                handle,
            });
        }
        Ok((url, token))
    }

    /// Stops the in-process remote service (no-op when it is not running).
    pub fn stop_local_remote(&self) {
        if let Ok(mut slot) = self.local_remote.lock()
            && let Some(server) = slot.take()
        {
            server.handle.shutdown();
        }
    }

    /// `(url, token)` of the in-process remote service, when running.
    #[must_use]
    pub fn local_remote_info(&self) -> Option<(String, String)> {
        self.local_remote.lock().ok().and_then(|slot| {
            slot.as_ref()
                .map(|server| (server.url.clone(), server.token.clone()))
        })
    }

    /// Directory the daily log files live in (settings page "open logs").
    #[must_use]
    pub fn log_dir(&self) -> &std::path::Path {
        &self.log_dir
    }

    /// Snapshot of the current project directory.
    #[must_use]
    pub fn project_dir(&self) -> std::path::PathBuf {
        self.project_dir
            .read()
            .expect("poisoned project_dir")
            .clone()
    }

    /// Adds one image to the next prompt (`name` is the chip label).
    pub fn push_pending_image(&self, name: String, image: ah_domain::ImageAttachment) {
        if let Ok(mut images) = self.pending_images.lock() {
            images.push((name, image));
        }
    }

    /// Display names of the pending images (composer chips).
    #[must_use]
    pub fn pending_image_names(&self) -> Vec<String> {
        self.pending_images.lock().map_or_else(
            |_| Vec::new(),
            |images| images.iter().map(|(name, _)| name.clone()).collect(),
        )
    }

    /// Drops the pending images (chip clear button).
    pub fn clear_pending_images(&self) {
        if let Ok(mut images) = self.pending_images.lock() {
            images.clear();
        }
    }

    /// Takes the pending images (called when a prompt is sent).
    pub fn take_pending_images(&self) -> Vec<ah_domain::ImageAttachment> {
        self.pending_images.lock().map_or_else(
            |_| Vec::new(),
            |mut images| images.drain(..).map(|(_, image)| image).collect(),
        )
    }

    /// Snapshot of the project whose MCP config the settings page edits.
    #[must_use]
    pub fn mcp_project(&self) -> std::path::PathBuf {
        self.mcp_project
            .read()
            .expect("poisoned mcp_project")
            .clone()
    }

    /// Switches the project the MCP settings page edits; fails on
    /// non-directories.
    pub fn set_mcp_project(&self, dir: &std::path::Path) -> Result<(), String> {
        if !dir.is_dir() {
            return Err(format!("不是目录：{}", dir.display()));
        }
        *self.mcp_project.write().expect("poisoned mcp_project") = dir.to_path_buf();
        Ok(())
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
    pub fn set_cached_runs(&self, records: Vec<ah_domain::RunRecord>) {
        if let Ok(mut facts) = self.facts.lock() {
            facts.records = records;
        }
    }

    /// Reloads every disk-backed console fact. Blocking: call it from a
    /// worker thread, never from the UI thread.
    ///
    /// Runs come from two sources, exactly like pi-harness: the app's own
    /// journal plus the runs reconstructed from the kernel's session logs
    /// (which covers history created outside this app). A journal run wins
    /// when both describe the same turn.
    pub fn refresh_console_facts(&self) {
        let cwd = self.project_dir();
        let kernel = self.current_kernel();
        let mut records = self.runs.recent(50);
        let derived = self.kernel.session_runs(&kernel, &cwd);
        for run in derived {
            let duplicate = records.iter().any(|existing| {
                existing.session_file == run.session_file
                    && existing.started_at.abs_diff(run.started_at) < 5_000
            });
            if !duplicate {
                records.push(run);
            }
        }
        records.sort_by_key(|run| std::cmp::Reverse(run.started_at));
        records.truncate(50);
        let checkpoints = self.checkpoints.list();
        let prompts = self.prompts.list().len();
        if let Ok(mut facts) = self.facts.lock() {
            facts.records = records;
            facts.checkpoints = checkpoints;
            facts.prompts = prompts;
        }
    }

    /// Snapshot of the cached console facts.
    #[must_use]
    pub fn console_facts(&self) -> ConsoleFacts {
        self.facts
            .lock()
            .map_or_else(|_| ConsoleFacts::default(), |facts| facts.clone())
    }

    /// Cached checkpoint list (oldest first), for the checkpoints strip.
    #[must_use]
    pub fn cached_checkpoints(&self) -> Vec<ah_domain::Checkpoint> {
        self.console_facts().checkpoints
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

    /// Run record by UI row index (the cache is stored newest-first).
    pub fn run_at(&self, index: usize) -> Option<ah_domain::RunRecord> {
        self.console_facts().records.get(index).cloned()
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

    /// Lists any directory (not restricted to the project root).
    pub fn list_dir(&self, path: &std::path::Path) -> Result<Vec<ah_domain::FileEntry>, String> {
        self.text_files.list_dir(path).map_err(|e| e.to_string())
    }

    /// Reads any text file (not restricted to the project root).
    pub fn read_any_text(&self, path: &std::path::Path) -> Result<String, String> {
        self.text_files.read_text(path).map_err(|e| e.to_string())
    }

    /// Writes any text file atomically (temp + fsync + rename, `.bak` kept).
    pub fn write_any_text(&self, path: &std::path::Path, text: &str) -> Result<(), String> {
        self.text_files
            .write_text(path, text)
            .map_err(|e| e.to_string())
    }

    /// Keyring ref of the realtime-voice API key.
    pub const VOICE_KEY_REF: &'static str = "ah/voice/api-key";

    /// Reads the voice API key from the keyring (never from settings).
    pub fn voice_api_key(&self) -> Option<String> {
        self.secrets.get(Self::VOICE_KEY_REF).ok().flatten()
    }

    /// Stores/clears the voice API key in the keyring.
    pub fn set_voice_api_key(&self, key: &str) -> Result<(), String> {
        let key = key.trim();
        if key.is_empty() {
            self.secrets
                .delete(Self::VOICE_KEY_REF)
                .map_err(|e| e.to_string())
        } else {
            self.secrets
                .set(Self::VOICE_KEY_REF, key)
                .map_err(|e| e.to_string())
        }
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

    /// Re-probes every kernel (spawns processes: worker threads only).
    pub fn refresh_detections(&self) {
        let detected = self.kernel.detect_all();
        *self.detections.write().expect("poisoned detections") = detected;
    }

    /// Cached detections; empty until [`Self::refresh_detections`] ran.
    #[must_use]
    pub fn detections(&self) -> Vec<KernelDetection> {
        self.detections.read().expect("poisoned detections").clone()
    }

    /// `(id, display_name, status_text, is_active)` per detected kernel.
    #[must_use]
    pub fn kernel_rows(&self) -> Vec<(String, String, String, bool)> {
        self.detections()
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
                let name = ah_kernel_generic::kernel_display(&d.id.0);
                (d.id.0.clone(), name, status, d.id == current)
            })
            .collect()
    }

    /// `(id, name, base_url, model, is_active, native)` per provider
    /// profile — stored entries merged with the kernel's native config.
    #[must_use]
    pub fn provider_rows(&self, kernel: &KernelId) -> Vec<ProviderRowData> {
        let authorized = self.kernel.provider_authorizations();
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
                    Self::key_source(p),
                    p.updated_at,
                    authorized.get(&p.id).map_or(0, Vec::len),
                )
            })
            .collect()
    }

    /// Masked description of where a provider's key lives; never the secret.
    fn key_source(profile: &ProviderProfile) -> KeySource {
        if !profile.api_key_expr.is_empty() {
            KeySource::Expression
        } else if !profile.api_key_ref.is_empty() {
            KeySource::Keyring
        } else {
            KeySource::Missing
        }
    }

    /// One-line summary for the status bar: current kernel plus its
    /// detection mark (the full kernel list lives in the settings page).
    #[must_use]
    pub fn status_line(&self) -> String {
        let texts = self.text();
        let current = self.current_kernel();
        let installed = self
            .detections()
            .iter()
            .any(|d| d.id == current && d.installed);
        let mark = if installed { "✓" } else { "✗" };
        format!("{}: {current} {mark}", texts.lbl_kernel)
    }

    /// Snapshot of the orchestration draft being edited (P2-13).
    #[must_use]
    pub fn orch_draft(&self) -> OrchDraft {
        self.orch_draft
            .lock()
            .map_or_else(|_| OrchDraft::default(), |draft| draft.clone())
    }

    /// Sets the draft's name.
    pub fn set_orch_draft_name(&self, name: &str) {
        if let Ok(mut draft) = self.orch_draft.lock() {
            name.clone_into(&mut draft.name);
        }
    }

    /// Sets the draft's working directory.
    pub fn set_orch_draft_cwd(&self, cwd: &str) {
        if let Ok(mut draft) = self.orch_draft.lock() {
            cwd.clone_into(&mut draft.cwd);
        }
    }

    /// Sets the draft's spend ceiling (USD, empty = no limit).
    pub fn set_orch_draft_budget(&self, budget: &str) {
        if let Ok(mut draft) = self.orch_draft.lock() {
            budget.trim().clone_into(&mut draft.max_cost_usd);
        }
    }

    /// Sets the draft's fix-round budget (empty = 0 = no automatic fix).
    pub fn set_orch_draft_fix_rounds(&self, rounds: &str) {
        if let Ok(mut draft) = self.orch_draft.lock() {
            rounds.trim().clone_into(&mut draft.fix_rounds);
        }
    }

    /// Clears the draft ("新建计划").
    pub fn reset_orch_draft(&self) {
        if let Ok(mut draft) = self.orch_draft.lock() {
            *draft = OrchDraft::default();
        }
        self.set_orch_selected("");
    }

    /// Appends one task to the draft; the id is derived from the title and
    /// deduplicated so parallel worktrees never collide.
    pub fn add_orch_task(
        &self,
        title: &str,
        kernel: &str,
        prompt: &str,
        isolate: bool,
        depends_on: Vec<String>,
        role: &str,
    ) -> String {
        let taken: Vec<String> = self
            .orch_draft()
            .tasks
            .iter()
            .map(|t| t.id.clone())
            .collect();
        let id = ah_domain::slug_id(title, &taken);
        if let Ok(mut draft) = self.orch_draft.lock() {
            draft.tasks.push(ah_domain::OrchestrationTask {
                id: id.clone(),
                title: title.to_owned(),
                kernel: KernelId::new(kernel),
                prompt: prompt.to_owned(),
                isolate,
                depends_on,
                role: role.to_owned(),
            });
        }
        id
    }

    /// Removes one task from the draft by position.
    pub fn remove_orch_task(&self, index: usize) {
        if let Ok(mut draft) = self.orch_draft.lock()
            && index < draft.tasks.len()
        {
            draft.tasks.remove(index);
        }
    }

    /// Loads a saved plan into the draft ("编辑计划").
    pub fn load_orch_plan(&self, id: &str) -> bool {
        let Some(plan) = self
            .orchestrations()
            .plans()
            .into_iter()
            .find(|plan| plan.id == id)
        else {
            return false;
        };
        if let Ok(mut draft) = self.orch_draft.lock() {
            *draft = OrchDraft {
                name: plan.name.clone(),
                cwd: plan.cwd.to_string_lossy().into_owned(),
                max_cost_usd: if plan.max_cost_usd > 0.0 {
                    format!("{:.2}", plan.max_cost_usd)
                } else {
                    String::new()
                },
                fix_rounds: if plan.fix_rounds > 0 {
                    plan.fix_rounds.to_string()
                } else {
                    String::new()
                },
                tasks: plan.tasks.clone(),
            };
        }
        self.set_orch_selected(&plan.id);
        true
    }

    /// Id of the selected plan (empty = none).
    #[must_use]
    pub fn orch_selected(&self) -> String {
        self.orch_selected.read().expect("poisoned").clone()
    }

    /// Selects (or clears) the plan in the list.
    pub fn set_orch_selected(&self, id: &str) {
        id.clone_into(&mut self.orch_selected.write().expect("poisoned"));
    }

    /// Turns the draft into a plan ready to save/run. The id is kept when an
    /// existing plan is being edited, otherwise derived from the name.
    #[must_use]
    pub fn draft_plan(&self) -> ah_domain::OrchestrationPlan {
        let draft = self.orch_draft();
        let existing = self.orch_selected();
        let taken: Vec<String> = self
            .orchestrations()
            .plans()
            .into_iter()
            .map(|plan| plan.id)
            .filter(|id| *id != existing)
            .collect();
        let id = if existing.is_empty() {
            ah_domain::slug_id(&draft.name, &taken)
        } else {
            existing
        };
        let cwd = if draft.cwd.trim().is_empty() {
            self.project_dir()
        } else {
            std::path::PathBuf::from(draft.cwd.trim())
        };
        let max_cost_usd = draft
            .max_cost_usd
            .trim()
            .parse::<f64>()
            .ok()
            .filter(|budget| budget.is_finite() && *budget >= 0.0)
            .unwrap_or(0.0);
        let fix_rounds = draft.fix_rounds.trim().parse::<u32>().unwrap_or(0);
        ah_domain::OrchestrationPlan {
            id,
            name: draft.name.trim().to_owned(),
            cwd,
            tasks: draft.tasks,
            created_at: now_millis(),
            max_cost_usd,
            fix_rounds,
        }
    }

    /// Clears the remote stream buffer (a new remote prompt starts).
    pub fn reset_remote_stream(&self) {
        if let Ok(mut stream) = self.remote_stream.lock() {
            stream.text.clear();
            stream.version = stream.version.wrapping_add(1);
        }
    }

    /// Appends one incremental chunk from a streaming remote prompt.
    pub fn push_remote_stream(&self, delta: &str) {
        if let Ok(mut stream) = self.remote_stream.lock() {
            stream.text.push_str(delta);
            stream.version = stream.version.wrapping_add(1);
        }
    }

    /// `(text, version)` of the remote stream buffer.
    #[must_use]
    pub fn remote_stream(&self) -> (String, u64) {
        self.remote_stream.lock().map_or_else(
            |_| (String::new(), 0),
            |stream| (stream.text.clone(), stream.version),
        )
    }

    /// Replaces the cached remote directory listing.
    pub fn set_remote_entries(&self, entries: Vec<ah_domain::RemoteEntry>) {
        if let Ok(mut slot) = self.remote_entries.lock() {
            *slot = entries;
        }
    }

    /// Looks up one entry of the last remote listing.
    #[must_use]
    pub fn remote_entry(&self, path: &str) -> Option<ah_domain::RemoteEntry> {
        self.remote_entries
            .lock()
            .ok()?
            .iter()
            .find(|entry| entry.path == path)
            .cloned()
    }

    /// Reloads the finished-run journal (newest first) and returns it.
    pub fn refresh_orch_history(&self) -> Vec<ah_domain::PlanRunRecord> {
        let history = self.orchestrations().history(20);
        if let Ok(mut slot) = self.orch_history.lock() {
            slot.clone_from(&history);
        }
        if let Ok(mut selected) = self.orch_history_selected.write()
            && selected.is_some_and(|index| index >= history.len())
        {
            *selected = None;
        }
        history
    }

    /// Shows one historical run in the results list (`None` = live run).
    pub fn select_orch_history(&self, index: Option<usize>) {
        if let Ok(mut selected) = self.orch_history_selected.write() {
            *selected = index;
        }
    }

    /// The historical run currently shown, if any.
    #[must_use]
    pub fn selected_orch_history(&self) -> Option<ah_domain::PlanRunRecord> {
        let index = (*self.orch_history_selected.read().ok()?)?;
        self.orch_history.lock().ok()?.get(index).cloned()
    }

    /// Id of the remote host selected in 设置 → 远程 (empty = none).
    #[must_use]
    pub fn remote_selected(&self) -> String {
        self.remote_selected.read().expect("poisoned").clone()
    }

    /// Selects (or clears) the remote host in the page.
    pub fn set_remote_selected(&self, id: &str) {
        id.clone_into(&mut self.remote_selected.write().expect("poisoned"));
    }
}

/// Text streamed back by a remote kernel prompt (设置 → 远程).
#[derive(Debug, Default, Clone)]
struct RemoteStream {
    text: String,
    /// Bumped on every change so the UI poll can skip unchanged snapshots.
    version: u64,
}

/// The orchestration plan currently being edited in the UI.
#[derive(Debug, Default, Clone)]
pub struct OrchDraft {
    pub name: String,
    pub cwd: String,
    /// Spend ceiling in USD as typed (empty / 0 = no limit).
    pub max_cost_usd: String,
    /// Fix rounds as typed (empty / 0 = no automatic fix).
    pub fix_rounds: String,
    pub tasks: Vec<ah_domain::OrchestrationTask>,
}

/// The in-process remote service started from 设置 → 远程.
struct LocalRemoteServer {
    url: String,
    token: String,
    handle: ah_remote_server::RemoteServerHandle,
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

/// Millisecond epoch (plan creation stamps).
fn now_millis() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0))
}
