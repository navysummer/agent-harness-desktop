//! Composition root: the only place concrete infrastructure is assembled
//! (architecture.md §2, rule 1). Everything below this file works against
//! traits.

mod app_icon;
mod chat;
mod highlight;
mod pet_window;
mod platform;
mod screen_overlay;
mod skin;
mod sound;
mod state;
mod text;
mod tray;
mod wiring;

use std::sync::Arc;

use ah_infra::{GitCli, HttpProviderProbe, KeyringSecretStore, LocalFileStore, init_tracing};
use ah_kernel_pi::PiKernelAdapter;
use ah_services::{
    CheckpointService, FileService, GitService, KernelRegistry, KernelService, PetService,
    PromptService, ProviderService, RunService,
};
use state::AppState;

slint::include_modules!();

/// Orchestration service over the config root: plans plus the finished-run
/// journal.
fn orchestration_service(
    kernel: Arc<KernelService>,
    git: Arc<GitService>,
) -> Arc<ah_services::OrchestrationService> {
    Arc::new(
        ah_services::OrchestrationService::new(
            kernel,
            git,
            Arc::new(ah_infra::TomlOrchestrationStore::new(
                config_root().join("orchestrations.toml"),
            )),
            config_root().join("worktrees"),
        )
        .with_run_store(Arc::new(ah_infra::JsonlPlanRunStore::new(
            config_root().join("orchestration_runs.jsonl"),
        ))),
    )
}

/// Voice input: microphone capture (`capta`, no C dependency) + realtime
/// voice client.
fn voice_input_service() -> Arc<ah_services::VoiceInputService> {
    Arc::new(ah_services::VoiceInputService::new(
        Arc::new(ah_infra::CaptaCapture),
        Arc::new(ah_infra::WsRealtimeVoice),
    ))
}

/// The tokio runtime kernel processes are driven on (composition root only).
fn kernel_runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime")
}

/// Whether this process was started as a headless remote host (`--remote-serve`).
fn remote_serve_requested() -> bool {
    std::env::args().any(|arg| arg == "--remote-serve")
}

/// Remembered project (plan §2.1 item 10); `AH_PROJECT_DIR` still wins so
/// tests and scripted runs stay deterministic.
fn initial_project(settings_store: &Arc<dyn ah_ports::UiSettingsStore>) -> std::path::PathBuf {
    std::env::var_os("AH_PROJECT_DIR")
        .map_or_else(
            || {
                let remembered = std::path::PathBuf::from(settings_store.last_project());
                (remembered.is_dir()).then_some(remembered)
            },
            |dir| Some(std::path::PathBuf::from(dir)),
        )
        .unwrap_or_else(project_dir)
}

fn main() {
    init_tracing(&config_root());
    install_panic_hook();

    // Headless remote-host mode (设置 → 远程): serve this machine's kernels.
    if remote_serve_requested() {
        return run_remote_service();
    }

    // -- composition root wiring --
    let runtime = kernel_runtime();

    let secrets: Arc<dyn ah_ports::SecretStore> = Arc::new(KeyringSecretStore::new());
    let default_kernel = ah_domain::KernelId::new("pi");
    let kernel_service = kernel_stack(&runtime, Arc::clone(&secrets));

    let settings_store: Arc<dyn ah_ports::UiSettingsStore> = Arc::new(
        ah_infra::TomlSettingsStore::new(config_root().join("settings.toml")),
    );
    let project = initial_project(&settings_store);
    let files = Arc::new(FileService::new(
        Arc::new(LocalFileStore::new()),
        project.clone(),
    ));
    let git = Arc::new(GitService::new(Arc::new(GitCli::new())));
    let prompts = Arc::new(PromptService::new(Arc::new(
        ah_infra::TomlPromptStore::new(config_root().join("prompts.toml")),
    )));
    let checkpoints = Arc::new(CheckpointService::new(Arc::new(
        ah_infra::TomlCheckpointStore::new(config_root().join("checkpoints")),
    )));
    let theme_store = Arc::new(ah_infra::FsThemeStore::new(config_root().join("themes")));
    theme_store.ensure_builtins();
    let themes = Arc::new(ah_services::ThemeService::new(
        theme_store,
        Arc::clone(&settings_store),
        ah_infra::builtin_theme(),
    ));
    let pets = Arc::new(PetService::new(
        Arc::new(ah_infra::FsPetStore::new(config_root().join("pets"))),
        Arc::clone(&settings_store),
    ));
    // Resource market: a local catalog folder (no network backend), so the
    // app stays offline-first; installs reuse the theme/pet import paths.
    let market = Arc::new(ah_services::MarketService::new(
        Arc::new(ah_infra::FsMarketStore::new(config_root().join("market"))),
        Arc::clone(&themes),
        Arc::clone(&pets),
    ));
    let backup = backup_service();
    let updates = Arc::new(ah_services::UpdateService::new(
        Arc::new(ah_infra::GitHubReleases::new(
            ah_infra::update_source::DEFAULT_REPO,
        )),
        env!("CARGO_PKG_VERSION"),
    ));
    let run_journal_path = config_root().join("runs.jsonl");
    let runs = Arc::new(RunService::new(Arc::new(ah_infra::JsonlRunJournal::new(
        run_journal_path,
    ))));
    // Multi-kernel parallel orchestration (P2-13): task worktrees live under
    // the config root so the project checkout stays clean.
    let orchestrations = orchestration_service(Arc::clone(&kernel_service), Arc::clone(&git));
    // Remote hosts (设置 → 远程): hosts in TOML, tokens in the keyring, HTTP
    // client over the same rustls stack as the provider probe.
    let remote = Arc::new(ah_services::RemoteService::new(
        Arc::new(ah_infra::TomlRemoteHostStore::new(
            config_root().join("remote.toml"),
        )),
        Arc::clone(&secrets),
        Arc::new(ah_infra::HttpRemoteClient::new(
            std::time::Duration::from_secs(8),
        )),
    ));
    // Voice input: `capta` (no C dependency) captures the microphone and the
    // realtime voice service transcribes it (设置 → 实时语音 configures it).
    let voice_input = voice_input_service();
    let app_state = Arc::new(AppState::new(
        state::AppServices {
            kernel: kernel_service,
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
            settings: settings_store,
            secrets: secrets.clone(),
            text_files: Arc::new(LocalFileStore::new()),
            log_dir: ah_infra::logging::log_dir(&config_root()),
            config_dir: config_root(),
        },
        default_kernel,
        project,
    ));

    let app = AppWindow::new().expect("failed to create main window");
    // Transparent click-through screen-glow overlay (设置 → 通用 → 屏幕光圈).
    // Installed before `wire` so the initial `glow-screen` state can show it.
    screen_overlay::install(&app);
    wiring::wire(&app, &app_state);
    // macOS requires the status item on the main thread before the run loop
    // starts; the handle stays alive for the whole process (ADR-0011).
    let texts = app_state.text();
    let _ = tray::install(&app, texts.tray_show, texts.tray_quit);
    app.run().expect("Slint event loop exited unexpectedly");
}

/// Runs the remote host service in the foreground (no window). The pairing
/// token comes from `AH_REMOTE_TOKEN` (generated when absent) and the bind
/// address from `AH_REMOTE_BIND` (default `0.0.0.0:7788`).
fn run_remote_service() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(1)
        .enable_all()
        .build()
        .expect("tokio runtime");
    let secrets: Arc<dyn ah_ports::SecretStore> = Arc::new(KeyringSecretStore::new());
    let kernel = kernel_stack(&runtime, secrets);
    let host = Arc::new(ah_services::KernelHostBridge::new(
        kernel,
        Arc::new(LocalFileStore::new()),
    ));
    let token = std::env::var("AH_REMOTE_TOKEN")
        .ok()
        .filter(|token| !token.trim().is_empty())
        .unwrap_or_else(ah_remote_server::generate_token);
    let bind = std::env::var("AH_REMOTE_BIND")
        .unwrap_or_else(|_| format!("0.0.0.0:{}", ah_remote_server::DEFAULT_PORT));
    // File routes are limited to AH_REMOTE_ROOTS (one directory per line or
    // separated by `;`); empty = unrestricted.
    let roots = ah_domain::parse_roots(&std::env::var("AH_REMOTE_ROOTS").unwrap_or_default());
    let config = ah_remote_server::ServerConfig::new(token.clone())
        .with_bind(bind)
        .with_roots(roots);
    match ah_remote_server::start(&config, host) {
        Ok(handle) => {
            // Printed on stdout so a user can copy address + token over to
            // the cockpit that pairs with this machine.
            println!("agent-harness remote service");
            println!("  address: {}", handle.base_url());
            println!("  token:   {token}");
            println!("pair it from 设置 → 远程 in the cockpit on the other machine.");
            loop {
                std::thread::sleep(std::time::Duration::from_secs(1));
            }
        }
        Err(e) => {
            eprintln!("could not start the remote service: {e}");
            std::process::exit(1);
        }
    }
}

/// Kernel registry + provider book + kernel service (kept out of `main`).
fn kernel_stack(
    runtime: &tokio::runtime::Runtime,
    secrets: Arc<dyn ah_ports::SecretStore>,
) -> Arc<KernelService> {
    let mut registry = KernelRegistry::new();
    registry
        .register(PiKernelAdapter::from_env(runtime.handle().clone()))
        .expect("pi adapter must register once");
    for spec in ah_kernel_generic::KERNEL_SPECS {
        registry
            .register(ah_kernel_generic::GenericCliAdapter::new(spec))
            .expect("generic adapter must register once");
    }
    // Providers belong to the app (one book); "authorizing" a provider writes
    // it into the selected kernels' native config.
    let providers = Arc::new(ProviderService::new(
        Arc::new(ah_infra::TomlProviderBookStore::new(
            ah_infra::provider_book_path(&config_root()),
        )),
        Arc::clone(&secrets),
    ));
    let probe: Arc<dyn ah_ports::ProviderProbe> = Arc::new(HttpProviderProbe::default());
    Arc::new(KernelService::new(registry, providers, secrets, probe))
}

/// Backup service over the config root (kept out of `main` for readability).
fn backup_service() -> Arc<ah_services::BackupService> {
    Arc::new(ah_services::BackupService::new(Arc::new(
        ah_infra::FsBackupStore::new(config_root()),
    )))
}

/// Working directory for sessions; overridable for tests and until the M3
/// project picker lands.
fn project_dir() -> std::path::PathBuf {
    if let Some(dir) = std::env::var_os("AH_PROJECT_DIR") {
        return std::path::PathBuf::from(dir);
    }
    ah_infra::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."))
}

/// Default config root: `~/.agent-harness-desktop` (TOML config files,
/// checkpoints, logs, run journal). `AH_CONFIG_DIR` overrides it for tests
/// and scripted runs.
fn config_root() -> std::path::PathBuf {
    std::env::var_os("AH_CONFIG_DIR").map_or_else(
        || {
            let home = ah_infra::home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
            let root = home.join(".agent-harness-desktop");
            migrate_legacy_root(&home, &root);
            root
        },
        std::path::PathBuf::from,
    )
}

/// Copies a pre-TOML `~/.agent-harness` config tree into the new
/// `.agent-harness-desktop` root on first run, so settings, prompts and
/// checkpoints survive the move. The old directory is left untouched.
fn migrate_legacy_root(home: &std::path::Path, root: &std::path::Path) {
    let legacy = home.join(".agent-harness");
    if root.exists() || !legacy.is_dir() {
        return;
    }
    if std::fs::create_dir_all(root).is_err() {
        return;
    }
    let Ok(entries) = std::fs::read_dir(&legacy) else {
        return;
    };
    for entry in entries.flatten() {
        let from = entry.path();
        let Some(name) = from.file_name() else {
            continue;
        };
        let to = root.join(name);
        if from.is_dir() {
            let _ = copy_dir(&from, &to);
        } else {
            let _ = std::fs::copy(&from, &to);
        }
    }
    tracing::info!(from = %legacy.display(), to = %root.display(), "migrated legacy config root");
}

/// Recursively copies a directory (best effort; failures are logged by the
/// caller's return value being ignored).
fn copy_dir(from: &std::path::Path, to: &std::path::Path) -> std::io::Result<()> {
    std::fs::create_dir_all(to)?;
    for entry in std::fs::read_dir(from)? {
        let entry = entry?;
        let target = to.join(entry.file_name());
        if entry.path().is_dir() {
            copy_dir(&entry.path(), &target)?;
        } else {
            std::fs::copy(entry.path(), &target)?;
        }
    }
    Ok(())
}

// The memory secret store stays the test/dev seam (see infra docs); the
// composition root above wires the OS keyring backend.
#[cfg(test)]
#[allow(unused_imports)]
use ah_infra::InMemorySecretStore as _;

/// Writes panics to `<config root>/panic.log` (M5) so crashes survive the
/// window closing; the previous hook still runs for stdio output.
fn install_panic_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let stamp = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or_else(|_| "unknown".to_owned(), |d| d.as_secs().to_string());
        let location = info
            .location()
            .map_or_else(|| "unknown".to_owned(), std::panic::Location::to_string);
        let message = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| (*s).to_owned())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "unknown panic payload".to_owned());
        let entry = format!("[{stamp}] panic at {location}: {message}\n");
        let _ = std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(config_root().join("panic.log"))
            .and_then(|mut file| std::io::Write::write_all(&mut file, entry.as_bytes()));
        previous(info);
    }));
}
