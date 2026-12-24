//! Port: one agent runtime (Pi, Claude Code, Codex, …) seen from the app side.
//!
//! The app never runs an agent loop itself; a kernel adapter owns spawning and
//! driving the external CLI process and translating its protocol into the
//! unified [`ah_domain::KernelEvent`] stream.

use std::path::PathBuf;

use ah_domain::{KernelDetection, KernelId};

pub trait KernelAdapter: Send + Sync {
    fn id(&self) -> KernelId;
    fn display_name(&self) -> &str;

    /// Probe PATH and common install locations for this kernel.
    fn detect(&self) -> KernelDetection;

    /// Native config file(s) this kernel reads provider settings from, used
    /// by the provider switcher (cc-switch style, see ADR-0003).
    fn config_paths(&self) -> Vec<PathBuf>;

    // Spawn / session lifecycle / event streaming arrive in M1; the trait
    // shape is fixed here so adapters can be built against it now.
}
