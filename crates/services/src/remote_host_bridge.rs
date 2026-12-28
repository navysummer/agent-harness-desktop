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
    cache: Mutex<Option<(Instant, Vec<KernelId>)>>,
}

impl KernelHostBridge {
    #[must_use]
    pub fn new(kernel: std::sync::Arc<KernelService>) -> Self {
        Self {
            kernel,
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
}
