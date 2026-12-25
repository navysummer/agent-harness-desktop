//! Infrastructure: implementations of the `ah-ports` traits.

pub mod config_store;
pub mod fs_util;
pub mod git_cli;
pub mod json_checkpoint_store;
pub mod json_prompt_store;
pub mod jsonl_run_journal;
pub mod keyring_store;
pub mod local_file_store;
pub mod logging;
pub mod probe;
pub mod secret_store;
pub mod settings_store;

pub use config_store::FsConfigStore;
pub use fs_util::{atomic_write_with_backup, read_optional};
pub use git_cli::GitCli;
pub use json_checkpoint_store::JsonCheckpointStore;
pub use json_prompt_store::JsonPromptStore;
pub use jsonl_run_journal::JsonlRunJournal;
pub use keyring_store::KeyringSecretStore;
pub use local_file_store::LocalFileStore;
pub use logging::init_tracing;
pub use probe::HttpProviderProbe;
pub use secret_store::InMemorySecretStore;
pub use settings_store::JsonSettingsStore;

/// Re-export so the composition root can initialize logging through infra
/// without depending on tracing-subscriber directly.
pub use tracing_subscriber::EnvFilter;

/// Extra probe dirs for GUI-launched apps (macOS gives them a minimal `PATH`).
#[must_use]
pub fn executable_probe_dirs() -> Vec<std::path::PathBuf> {
    let home = std::env::var_os("HOME")
        .map_or_else(|| std::path::PathBuf::from("."), std::path::PathBuf::from);
    let mut dirs = vec![
        home.join(".local/bin"),
        home.join("bin"),
        home.join(".cargo/bin"),
        home.join(".kimi-code/bin"),
        home.join("Library/pnpm"),
        home.join(".volta/bin"),
        std::path::PathBuf::from("/opt/homebrew/bin"),
        std::path::PathBuf::from("/usr/local/bin"),
    ];
    let fnm_root = home.join(".local/share/fnm/node-versions");
    if let Ok(entries) = std::fs::read_dir(&fnm_root) {
        for entry in entries.flatten() {
            dirs.push(entry.path().join("installation/bin"));
        }
    }
    dirs
}

/// Finds `name` on `PATH` plus the common user-level install locations.
#[must_use]
pub fn find_executable(name: &str) -> Option<std::path::PathBuf> {
    if let Some(hit) = std::env::var_os("PATH").and_then(|path| {
        std::env::split_paths(&path)
            .map(|dir| dir.join(name))
            .find(|candidate| candidate.is_file())
    }) {
        return Some(hit);
    }
    executable_probe_dirs()
        .into_iter()
        .map(|dir| dir.join(name))
        .find(|candidate| candidate.is_file())
}

/// Best-effort system locale tag ("zh"/"en"/…); `None` when undetectable.
#[must_use]
pub fn system_language() -> Option<String> {
    let locale = sys_locale::get_locale()?;
    let lang = locale.split(['-', '_']).next()?.to_lowercase();
    (!lang.is_empty()).then_some(lang)
}
