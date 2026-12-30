//! Port: connectivity probing for provider profiles.

use ah_domain::{ProviderProfile, Result};

/// Result of a connectivity probe against a provider endpoint.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProbeOutcome {
    pub ok: bool,
    pub http_status: Option<u16>,
    pub latency_ms: Option<u64>,
    /// Short, UI-presentable detail; never contains the API key.
    pub message: String,
}

/// Probes whether a provider profile's base URL + API key are usable.
///
/// Synchronous by design: callers that must not block the UI invoke it from
/// a dedicated thread (see architecture.md, UI integration).
pub trait ProviderProbe: Send + Sync {
    fn probe(&self, profile: &ProviderProfile, api_key: Option<&str>) -> Result<ProbeOutcome>;

    /// Lists the model ids a provider endpoint advertises (the "获取模型"
    /// button in the provider dialog). Default: unsupported.
    fn list_models(&self, _base_url: &str, _api_key: Option<&str>) -> Result<Vec<String>> {
        Err(ah_domain::Error::Storage(
            "this probe cannot list provider models".into(),
        ))
    }
}
