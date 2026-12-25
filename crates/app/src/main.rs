//! Composition root: the only place concrete infrastructure is assembled
//! (architecture.md §2, rule 1). Everything below this file works against
//! traits.

mod chat;
mod highlight;
mod state;
mod text;
mod wiring;

use std::sync::Arc;

use ah_infra::{
    FsConfigStore, GitCli, HttpProviderProbe, KeyringSecretStore, LocalFileStore, init_tracing,
};
use ah_kernel_pi::PiKernelAdapter;
use ah_services::{
    CheckpointService, FileService, GitService, KernelRegistry, KernelService, PromptService,
    ProviderService, RunService,
};
use state::AppState;

slint::include_modules!();

fn main() {
    init_tracing(&config_root());
    install_panic_hook();

    // -- composition root wiring --
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .expect("tokio runtime");

    let mut registry = KernelRegistry::new();
    registry
        .register(PiKernelAdapter::from_env(runtime.handle().clone()))
        .expect("pi adapter must register once");
    for spec in ah_kernel_generic::KERNEL_SPECS {
        registry
            .register(ah_kernel_generic::GenericCliAdapter::new(spec))
            .expect("generic adapter must register once");
    }
    let default_kernel = ah_domain::KernelId::new("pi");

    let secrets: Arc<dyn ah_ports::SecretStore> = Arc::new(KeyringSecretStore::new());
    let providers = Arc::new(ProviderService::new(
        Arc::new(FsConfigStore::new(config_root())),
        secrets.clone(),
    ));
    let probe: Arc<dyn ah_ports::ProviderProbe> = Arc::new(HttpProviderProbe::default());
    let kernel_service = Arc::new(KernelService::new(registry, providers, secrets, probe));

    let settings_store: Arc<dyn ah_ports::UiSettingsStore> = Arc::new(
        ah_infra::JsonSettingsStore::new(config_root().join("settings.json")),
    );
    // Remember the last opened project (plan §2.1 item 10); AH_PROJECT_DIR
    // still wins so tests and scripted runs stay deterministic.
    let project = std::env::var_os("AH_PROJECT_DIR")
        .map_or_else(
            || {
                let remembered = std::path::PathBuf::from(settings_store.last_project());
                (remembered.is_dir()).then_some(remembered)
            },
            |dir| Some(std::path::PathBuf::from(dir)),
        )
        .unwrap_or_else(project_dir);
    let files = Arc::new(FileService::new(
        Arc::new(LocalFileStore::new()),
        project.clone(),
    ));
    let git = Arc::new(GitService::new(Arc::new(GitCli::new())));
    let prompts = Arc::new(PromptService::new(Arc::new(
        ah_infra::JsonPromptStore::new(config_root().join("prompts.json")),
    )));
    let checkpoints = Arc::new(CheckpointService::new(Arc::new(
        ah_infra::JsonCheckpointStore::new(config_root().join("checkpoints")),
    )));
    let run_journal_path = config_root().join("runs.jsonl");
    let runs = Arc::new(RunService::new(Arc::new(ah_infra::JsonlRunJournal::new(
        run_journal_path,
    ))));
    let app_state = Arc::new(AppState::new(
        state::AppServices {
            kernel: kernel_service,
            files,
            git,
            runs,
            prompts,
            checkpoints,
            settings: settings_store,
            config_dir: config_root(),
        },
        default_kernel,
        project,
    ));

    let app = AppWindow::new().expect("failed to create main window");
    wiring::wire(&app, &app_state);
    app.run().expect("Slint event loop exited unexpectedly");
}

/// Working directory for sessions; overridable for tests and until the M3
/// project picker lands.
fn project_dir() -> std::path::PathBuf {
    if let Some(dir) = std::env::var_os("AH_PROJECT_DIR") {
        return std::path::PathBuf::from(dir);
    }
    std::env::var_os("HOME").map_or_else(|| std::path::PathBuf::from("."), std::path::PathBuf::from)
}

/// Default config root follows the XDG-ish convention per platform; refined
/// in M2 together with project/workspace settings.
fn config_root() -> std::path::PathBuf {
    std::env::var_os("AH_CONFIG_DIR").map_or_else(
        || {
            std::env::var_os("HOME").map_or_else(
                || std::path::PathBuf::from(".agent-harness"),
                |h| std::path::PathBuf::from(h).join(".agent-harness"),
            )
        },
        std::path::PathBuf::from,
    )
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
