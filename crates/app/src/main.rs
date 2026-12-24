//! Composition root: the only place concrete infrastructure is assembled
//! (architecture.md §2, rule 1). Everything below this file works against
//! traits.

mod state;

use ah_infra::{FsConfigStore, InMemorySecretStore, init_tracing};
use ah_kernel_pi::PiKernelAdapter;
use ah_services::{KernelRegistry, ProviderService};
use state::AppState;

slint::include_modules!();

fn main() {
    init_tracing();

    // -- composition root wiring (grows each milestone) --
    let mut registry = KernelRegistry::new();
    registry
        .register(PiKernelAdapter::from_env())
        .expect("pi adapter must register once");
    let detections = registry.detect_all();
    let default_kernel = registry
        .active()
        .map_or_else(|| ah_domain::KernelId::new("pi"), |a| a.id());

    let config_root = std::env::var_os("AH_CONFIG_DIR")
        .map_or_else(default_config_root, std::path::PathBuf::from);
    let _providers = ProviderService::new(
        std::sync::Arc::new(FsConfigStore::new(config_root)),
        std::sync::Arc::new(InMemorySecretStore::new()),
    );

    let app_state = AppState::new(default_kernel, detections);

    let app = AppWindow::new().expect("failed to create main window");
    app.set_current_page("sessions".into());
    app.set_kernel_status(app_state.kernel_status_text().into());
    app.run().expect("Slint event loop exited unexpectedly");
}

/// Default config root follows the XDG-ish convention per platform; refined
/// in M1 together with the settings UI (`dirs` stays out until then).
fn default_config_root() -> std::path::PathBuf {
    std::env::var_os("HOME").map_or_else(
        || std::path::PathBuf::from(".agent-harness"),
        |h| std::path::PathBuf::from(h).join(".agent-harness"),
    )
}
