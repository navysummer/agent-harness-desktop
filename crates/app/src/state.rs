//! UI-facing application state (view-model seam). UI callbacks will call
//! into `ah-services` use cases through this type from M1 on; for now it
//! carries the kernel detection snapshot and the status-line text.

use ah_domain::{KernelDetection, KernelId};

pub struct AppState {
    default_kernel: KernelId,
    detections: Vec<KernelDetection>,
}

impl AppState {
    pub fn new(default_kernel: KernelId, detections: Vec<KernelDetection>) -> Self {
        Self {
            default_kernel,
            detections,
        }
    }

    /// One-line summary for the status bar / settings placeholder.
    #[must_use]
    pub fn kernel_status_text(&self) -> String {
        let installed: Vec<String> = self
            .detections
            .iter()
            .map(|d| {
                if d.installed {
                    format!("{} ✓", d.id)
                } else {
                    format!("{} 未检测到", d.id)
                }
            })
            .collect();
        if installed.is_empty() {
            format!("内核: {}（默认）· 未检测到任何内核", self.default_kernel)
        } else {
            format!(
                "内核: {}（默认）· {}",
                self.default_kernel,
                installed.join(", ")
            )
        }
    }
}
