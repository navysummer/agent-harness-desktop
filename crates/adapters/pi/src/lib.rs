//! Pi coding agent kernel adapter (M0: detection + config metadata).
//!
//! Spawn and the JSONL event protocol land in M1 behind the same port.

use std::path::PathBuf;

use ah_domain::{KernelDetection, KernelId};
use ah_ports::KernelAdapter;
use tracing::instrument;

/// Detects and drives the `pi` CLI. Search roots are injectable for tests.
pub struct PiKernelAdapter {
    search_paths: Vec<PathBuf>,
    config_dir: PathBuf,
}

impl PiKernelAdapter {
    /// Production constructor: search the system `PATH`.
    #[must_use]
    pub fn from_env() -> Self {
        let search_paths =
            std::env::var_os("PATH").map_or_default(|p| std::env::split_paths(&p).collect());
        Self::new(search_paths, default_config_dir())
    }

    /// Test/sealed constructor with explicit search roots and config dir.
    #[must_use]
    pub fn new(search_paths: Vec<PathBuf>, config_dir: PathBuf) -> Self {
        Self {
            search_paths,
            config_dir,
        }
    }
}

fn default_config_dir() -> PathBuf {
    std::env::var_os("HOME").map_or_else(|| PathBuf::from(".pi"), |h| PathBuf::from(h).join(".pi"))
}

fn executable_name() -> &'static str {
    if cfg!(windows) { "pi.exe" } else { "pi" }
}

impl KernelAdapter for PiKernelAdapter {
    fn id(&self) -> KernelId {
        KernelId::new("pi")
    }

    fn display_name(&self) -> &'static str {
        "Pi Coding Agent"
    }

    #[instrument(skip(self), name = "kernel.detect")]
    fn detect(&self) -> KernelDetection {
        let exe_name = executable_name();
        let found = self.search_paths.iter().find_map(|dir| {
            let candidate = dir.join(exe_name);
            candidate.is_file().then_some(candidate)
        });
        match found {
            Some(executable) => {
                tracing::info!(executable = %executable.display(), "pi kernel found");
                KernelDetection {
                    id: self.id(),
                    installed: true,
                    version: None, // `pi --version` probing arrives with M1
                    executable: Some(executable.to_string_lossy().into_owned()),
                    // Node-based kernels on arm32 are best-effort (see plan §2.4).
                    fully_supported: !cfg!(all(target_os = "linux", target_arch = "arm")),
                }
            }
            None => KernelDetection::not_installed(self.id()),
        }
    }

    fn config_paths(&self) -> Vec<PathBuf> {
        // Refined in M1 against the actual Pi config layout; the provider
        // switcher writes only these files (atomic + backup, ADR-0003).
        vec![self.config_dir.join("config.json")]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detect_reports_missing_kernel() {
        let adapter = PiKernelAdapter::new(
            vec![PathBuf::from("/nonexistent-ah-test")],
            PathBuf::from("/tmp"),
        );
        let detection = adapter.detect();
        assert!(!detection.installed);
        assert_eq!(detection.id, adapter.id());
    }

    #[test]
    fn detect_finds_executable_in_search_path() {
        // A regular file named like the executable is enough for detection.
        let dir = std::env::temp_dir().join(format!("ah-pi-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("create temp dir");
        let exe = dir.join(executable_name());
        std::fs::write(&exe, b"").expect("write fake exe");
        let adapter = PiKernelAdapter::new(vec![dir.clone()], dir.clone());
        let detection = adapter.detect();
        assert!(detection.installed);
        assert_eq!(
            detection.executable.as_deref(),
            Some(exe.to_string_lossy().as_ref())
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
