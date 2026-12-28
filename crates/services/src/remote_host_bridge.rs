//! Bridge between the headless remote service and this machine's kernels.
//!
//! The server crate (`ah-remote-server`) only knows the
//! [`ah_ports::RemoteKernelHost`] port; this adapter implements it on top of
//! [`KernelService`], so the protocol implementation stays free of the
//! application layer.

use std::path::Path;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use ah_domain::{KernelId, Result, SessionSummary};
use ah_ports::RemoteKernelHost;

use crate::kernel_service::KernelService;

/// How long the installed-kernel list is cached (probing spawns processes).
const DETECTION_TTL: Duration = Duration::from_secs(60);

pub struct KernelHostBridge {
    kernel: std::sync::Arc<KernelService>,
    /// File access for the remote file routes (list / read / write).
    files: std::sync::Arc<dyn ah_ports::FileStore>,
    cache: Mutex<Option<(Instant, Vec<KernelId>)>>,
}

impl KernelHostBridge {
    #[must_use]
    pub fn new(
        kernel: std::sync::Arc<KernelService>,
        files: std::sync::Arc<dyn ah_ports::FileStore>,
    ) -> Self {
        Self {
            kernel,
            files,
            cache: Mutex::new(None),
        }
    }

    /// Installed kernels, cached for [`DETECTION_TTL`] so repeated health
    /// checks from a client do not spawn a version probe each time.
    fn installed(&self) -> Vec<KernelId> {
        if let Ok(cache) = self.cache.lock()
            && let Some((stamp, kernels)) = cache.as_ref()
            && stamp.elapsed() < DETECTION_TTL
        {
            return kernels.clone();
        }
        let kernels: Vec<KernelId> = self
            .kernel
            .detect_all()
            .into_iter()
            .filter(|detection| detection.installed)
            .map(|detection| detection.id)
            .collect();
        if let Ok(mut cache) = self.cache.lock() {
            *cache = Some((Instant::now(), kernels.clone()));
        }
        kernels
    }
}

impl RemoteKernelHost for KernelHostBridge {
    fn kernels(&self) -> Vec<KernelId> {
        self.installed()
    }

    fn sessions(&self, kernel: &KernelId, cwd: &Path) -> Result<Vec<SessionSummary>> {
        self.kernel
            .list_sessions_for(kernel, cwd)
            .ok_or_else(|| ah_domain::Error::UnknownKernel(kernel.0.clone()))
    }

    fn prompt(
        &self,
        kernel: &KernelId,
        cwd: &Path,
        prompt: &str,
        timeout: Duration,
    ) -> Result<(Option<String>, String)> {
        self.kernel.run_prompt_once(kernel, cwd, prompt, timeout)
    }

    fn prompt_stream(
        &self,
        kernel: &KernelId,
        cwd: &Path,
        prompt: &str,
        timeout: Duration,
        on_delta: &(dyn Fn(&str) + Send),
    ) -> Result<(Option<String>, String)> {
        self.kernel
            .run_prompt_streaming(kernel, cwd, prompt, timeout, on_delta)
    }

    fn list_dir(&self, dir: &Path) -> Result<Vec<ah_domain::FileEntry>> {
        self.files.list_dir(dir)
    }

    fn read_text(&self, path: &Path) -> Result<String> {
        self.files.read_text(path)
    }

    fn write_text(&self, path: &Path, text: &str) -> Result<u64> {
        self.files.write_text(path, text)?;
        Ok(u64::try_from(text.len()).unwrap_or(u64::MAX))
    }

    fn read_bytes(&self, path: &Path, limit: u64) -> Result<Vec<u8>> {
        self.files.read_bytes(path, limit)
    }

    fn write_bytes(&self, path: &Path, bytes: &[u8]) -> Result<u64> {
        self.files.write_bytes(path, bytes)?;
        Ok(u64::try_from(bytes.len()).unwrap_or(u64::MAX))
    }
}
