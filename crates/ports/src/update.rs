//! Port: release feed for the "检查更新" settings page.

use ah_domain::Result;

/// Latest published release of the app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReleaseInfo {
    /// Tag as published (e.g. `v1.2.0`).
    pub tag: String,
    /// Human page for the release (opened in the browser).
    pub url: String,
}

pub trait UpdateSource: Send + Sync {
    /// Fetches the latest release; implementations must time out quickly so
    /// the UI never hangs on a slow network.
    fn latest_release(&self) -> Result<ReleaseInfo>;
}
