//! Ports: remote host pairing, the remote wire client and the server-side
//! bridge to local kernels (设置 → 远程).

use std::path::Path;
use std::time::Duration;

use ah_domain::{
    FileEntry, KernelId, RemoteEntry, RemoteHealth, RemoteHost, RemoteReply, RemoteSession, Result,
    SessionSummary,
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

    /// Lists a directory on the remote machine (远端文件).
    fn list_dir(&self, address: &str, token: &str, dir: &str) -> Result<Vec<RemoteEntry>> {
        let _ = (address, token, dir);
        Err(ah_domain::Error::Storage(
            "remote file listing is not supported by this client".into(),
        ))
    }

    /// Reads a text file on the remote machine.
    fn read_file(&self, address: &str, token: &str, path: &str) -> Result<String> {
        let _ = (address, token, path);
        Err(ah_domain::Error::Storage(
            "remote file reads are not supported by this client".into(),
        ))
    }

    /// Writes a text file on the remote machine (atomic on the server side).
    fn write_file(&self, address: &str, token: &str, path: &str, text: &str) -> Result<u64> {
        let _ = (address, token, path, text);
        Err(ah_domain::Error::Storage(
            "remote file writes are not supported by this client".into(),
        ))
    }

    /// Downloads a file's raw bytes (远端二进制文件).
    fn read_blob(&self, address: &str, token: &str, path: &str) -> Result<Vec<u8>> {
        let _ = (address, token, path);
        Err(ah_domain::Error::Storage(
            "remote binary downloads are not supported by this client".into(),
        ))
    }

    /// Uploads raw bytes to the remote machine.
    fn write_blob(&self, address: &str, token: &str, path: &str, bytes: &[u8]) -> Result<u64> {
        let _ = (address, token, path, bytes);
        Err(ah_domain::Error::Storage(
            "remote binary uploads are not supported by this client".into(),
        ))
    }

    /// Sends one prompt and reports incremental text through `on_delta`
    /// (streaming). The returned reply carries the full output; the default
    /// implementation is the non-streaming call with a single delta, so
    /// servers without streaming keep working.
    fn prompt_stream(
        &self,
        address: &str,
        token: &str,
        kernel: &str,
        cwd: &str,
        prompt: &str,
        on_delta: &(dyn Fn(&str) + Send),
    ) -> Result<RemoteReply> {
        let reply = self.prompt(address, token, kernel, cwd, prompt)?;
        if !reply.output.is_empty() {
            on_delta(&reply.output);
        }
        Ok(reply)
    }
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

    /// Lists a directory on this machine (远端文件).
    fn list_dir(&self, dir: &Path) -> Result<Vec<FileEntry>> {
        let _ = dir;
        Err(ah_domain::Error::Storage(
            "file listing is not available on this host".into(),
        ))
    }

    /// Reads a UTF-8 text file on this machine.
    fn read_text(&self, path: &Path) -> Result<String> {
        let _ = path;
        Err(ah_domain::Error::Storage(
            "file reads are not available on this host".into(),
        ))
    }

    /// Writes a text file on this machine; returns the number of bytes.
    fn write_text(&self, path: &Path, text: &str) -> Result<u64> {
        let _ = (path, text);
        Err(ah_domain::Error::Storage(
            "file writes are not available on this host".into(),
        ))
    }

    /// Reads raw bytes on this machine (remote download).
    fn read_bytes(&self, path: &Path, limit: u64) -> Result<Vec<u8>> {
        let _ = (path, limit);
        Err(ah_domain::Error::Storage(
            "raw byte reads are not available on this host".into(),
        ))
    }

    /// Writes raw bytes on this machine (remote upload); returns the count.
    fn write_bytes(&self, path: &Path, bytes: &[u8]) -> Result<u64> {
        let _ = (path, bytes);
        Err(ah_domain::Error::Storage(
            "raw byte writes are not available on this host".into(),
        ))
    }

    /// Same as [`RemoteKernelHost::prompt`], but reports incremental text as
    /// it arrives (remote streaming). The default emits the whole output once.
    fn prompt_stream(
        &self,
        kernel: &KernelId,
        cwd: &Path,
        prompt: &str,
        timeout: Duration,
        on_delta: &(dyn Fn(&str) + Send),
    ) -> Result<(Option<String>, String)> {
        let (session_id, output) = self.prompt(kernel, cwd, prompt, timeout)?;
        if !output.is_empty() {
            on_delta(&output);
        }
        Ok((session_id, output))
    }
}
