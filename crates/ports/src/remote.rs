//! Ports: remote host pairing, the remote wire client and the server-side
//! bridge to local kernels (设置 → 远程).

use std::path::Path;
use std::time::Duration;

use ah_domain::{
    KernelId, RemoteHealth, RemoteHost, RemoteReply, RemoteSession, Result, SessionSummary,
};

/// Persists paired remote hosts (`remote.toml`, atomic + backup). Tokens are
/// never stored here: they live in the keyring under [`RemoteHost::token_ref`].
pub trait RemoteHostStore: Send + Sync {
    fn load(&self) -> Result<Vec<RemoteHost>>;

    fn save(&self, hosts: &[RemoteHost]) -> Result<()>;
}

/// Client side of the remote protocol. Blocking by contract: callers stay
/// off the UI thread.
pub trait RemoteClient: Send + Sync {
    /// Health probe with the pairing token (also used to test a connection).
    fn health(&self, address: &str, token: &str) -> Result<RemoteHealth>;

    /// Pairs with a remote service: sends our name + the pairing token and
    /// returns the host id the server assigned.
    fn pair(&self, address: &str, token: &str, name: &str) -> Result<String>;

    /// Sessions persisted on the remote machine for one kernel/cwd.
    fn sessions(
        &self,
        address: &str,
        token: &str,
        kernel: &str,
        cwd: Option<&str>,
    ) -> Result<Vec<RemoteSession>>;

    /// Sends one prompt to a remote kernel and waits for its answer.
    fn prompt(
        &self,
        address: &str,
        token: &str,
        kernel: &str,
        cwd: &str,
        prompt: &str,
    ) -> Result<RemoteReply>;
}

/// Server-side bridge: what the headless remote service can do with the
/// local kernels. Implemented by `ah-services` on top of `KernelService`, so
/// the server crate itself never depends on the application layer.
pub trait RemoteKernelHost: Send + Sync {
    /// Installed kernels on this machine.
    fn kernels(&self) -> Vec<KernelId>;

    /// Persisted sessions of one kernel for `cwd`, newest first.
    fn sessions(&self, kernel: &KernelId, cwd: &Path) -> Result<Vec<SessionSummary>>;

    /// Runs one prompt to completion on one kernel in `cwd` and returns the
    /// assistant text plus the kernel's session id when it reports one.
    fn prompt(
        &self,
        kernel: &KernelId,
        cwd: &Path,
        prompt: &str,
        timeout: Duration,
    ) -> Result<(Option<String>, String)>;
}
