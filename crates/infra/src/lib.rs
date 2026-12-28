//! Infrastructure: implementations of the `ah-ports` traits.

pub mod backup_store;
pub mod checkpoint_store;
pub mod config_store;
pub mod fs_util;
pub mod git_cli;
pub mod jsonl_run_journal;
pub mod keyring_store;
pub mod local_file_store;
pub mod logging;
pub mod market_store;
pub mod orchestration_runs;
pub mod orchestration_store;
pub mod pet_store;
pub mod probe;
pub mod prompt_store;
pub mod provider_book_store;
pub mod remote_client;
pub mod remote_store;
pub mod secret_store;
pub mod settings_store;
pub mod theme_store;
pub mod update_source;
pub mod voice;

pub use backup_store::FsBackupStore;
pub use checkpoint_store::TomlCheckpointStore;
pub use config_store::FsConfigStore;
pub use fs_util::{
    atomic_write_with_backup, read_legacy_json, read_optional, read_toml, write_toml_atomic,
};
pub use git_cli::GitCli;
pub use jsonl_run_journal::JsonlRunJournal;
pub use keyring_store::KeyringSecretStore;
pub use local_file_store::LocalFileStore;
pub use logging::init_tracing;
pub use market_store::FsMarketStore;
pub use orchestration_runs::JsonlPlanRunStore;
pub use orchestration_store::TomlOrchestrationStore;
pub use pet_store::FsPetStore;
pub use probe::HttpProviderProbe;
pub use prompt_store::TomlPromptStore;
pub use provider_book_store::{TomlProviderBookStore, provider_book_path};
pub use remote_client::HttpRemoteClient;
pub use remote_store::TomlRemoteHostStore;
pub use secret_store::InMemorySecretStore;
pub use settings_store::TomlSettingsStore;
pub use theme_store::{BUILTIN_THEMES, FsThemeStore, builtin_theme};
pub use update_source::GitHubReleases;
pub use voice::{CaptaCapture, WsRealtimeVoice};

/// Re-export so the composition root can initialize logging through infra
/// without depending on tracing-subscriber directly.
pub use tracing_subscriber::EnvFilter;

/// Runs `<exe> <args>` with a hard timeout and returns trimmed stdout.
///
/// Kernel version probes must never block the UI thread: several CLIs hang
/// on `--version` (waiting on stdin, network or a keychain prompt), so the
/// child is killed once `timeout` elapses and `None` is returned.
#[must_use]
pub fn probe_version(
    exe: &std::path::Path,
    args: &[&str],
    timeout: std::time::Duration,
) -> Option<String> {
    use std::process::{Command, Stdio};
    let mut child = Command::new(exe)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let deadline = std::time::Instant::now() + timeout;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) => {
                if std::time::Instant::now() >= deadline {
                    let _ = child.kill();
                    let _ = child.wait();
                    tracing::debug!(exe = %exe.display(), "version probe timed out");
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
            Err(_) => {
                let _ = child.kill();
                return None;
            }
        }
    }
    let output = child.wait_with_output().ok()?;
    let text = String::from_utf8_lossy(&output.stdout).trim().to_owned();
    (!text.is_empty()).then_some(text)
}

/// The user's home directory (`$HOME`, or `%USERPROFILE%` on Windows).
#[must_use]
pub fn home_dir() -> Option<std::path::PathBuf> {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(std::path::PathBuf::from)
        .filter(|dir| !dir.as_os_str().is_empty())
}

/// Extra probe dirs for GUI-launched apps (macOS gives them a minimal `PATH`).
///
/// Everything here is a *candidate*: directories that do not exist on the
/// current platform are skipped by the caller, so the list stays
/// cross-platform (`Windows` / `Linux` / `macOS` × x86, `x86_64`, arm64, armv7).
#[must_use]
pub fn executable_probe_dirs() -> Vec<std::path::PathBuf> {
    let home = home_dir().unwrap_or_else(|| std::path::PathBuf::from("."));
    // Verified against a real install (macOS, 2026-12): each entry is where
    // the corresponding CLI actually lives on that machine.
    let mut dirs = vec![
        home.join(".local/bin"),
        home.join("bin"),
        home.join(".cargo/bin"),
        // pi installs its own binary inside its agent dir.
        home.join(".pi/agent/bin"),
        home.join(".stepcode/bin"),
        home.join(".grok/bin"),
        home.join(".opencode/bin"),
        home.join(".kimi-code/bin"),
        home.join(".minimax-code/bin"),
        home.join(".hermes/bin"),
        home.join(".bun/bin"),
        home.join("Library/pnpm/bin"),
        home.join("Library/pnpm"),
        home.join(".volta/bin"),
        home.join(".nvm/current/bin"),
        home.join("AppData/Roaming/npm"),
        home.join("AppData/Local/pnpm"),
        home.join("scoop/shims"),
        std::path::PathBuf::from("/opt/homebrew/bin"),
        std::path::PathBuf::from("/opt/local/bin"),
        std::path::PathBuf::from("/usr/local/bin"),
        std::path::PathBuf::from("/snap/bin"),
        std::path::PathBuf::from("/usr/bin"),
    ];
    let fnm_root = home.join(".local/share/fnm/node-versions");
    if let Ok(entries) = std::fs::read_dir(&fnm_root) {
        for entry in entries.flatten() {
            dirs.push(entry.path().join("installation/bin"));
        }
    }
    dirs
}

/// Executable file name candidates for `name` on the current platform:
/// `name`, `name.exe`, `name.cmd`, `name.bat` (Windows resolves shims this
/// way; Unix only needs the bare name).
#[must_use]
pub fn executable_names(name: &str) -> Vec<String> {
    if cfg!(windows) {
        vec![
            name.to_owned(),
            format!("{name}.exe"),
            format!("{name}.cmd"),
            format!("{name}.bat"),
        ]
    } else {
        vec![name.to_owned()]
    }
}

/// Finds `name` on `PATH` plus the common user-level install locations.
#[must_use]
pub fn find_executable(name: &str) -> Option<std::path::PathBuf> {
    let names = executable_names(name);
    let search = |dirs: &mut dyn Iterator<Item = std::path::PathBuf>| {
        dirs.flat_map(|dir| names.iter().map(move |n| dir.join(n)))
            .find(|candidate| candidate.is_file())
    };
    if let Some(hit) =
        std::env::var_os("PATH").and_then(|path| search(&mut std::env::split_paths(&path)))
    {
        return Some(hit);
    }
    search(&mut executable_probe_dirs().into_iter())
}

/// Best-effort system locale tag ("zh"/"en"/…); `None` when undetectable.
#[must_use]
pub fn system_language() -> Option<String> {
    let locale = sys_locale::get_locale()?;
    let lang = locale.split(['-', '_']).next()?.to_lowercase();
    (!lang.is_empty()).then_some(lang)
}
