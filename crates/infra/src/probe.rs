//! HTTP connectivity probe for provider profiles (`reqwest::blocking` +
//! rustls, chosen for cross-arch friendless — plan §3.2 #4).
//!
//! Sync by contract: callers off the UI thread invoke it (architecture.md,
//! UI integration).

use std::time::{Duration, Instant};

use ah_domain::{Error, ProviderProfile, Result};
use ah_ports::{ProbeOutcome, ProviderProbe};
use tracing::instrument;

pub struct HttpProviderProbe {
    timeout: Duration,
}

impl HttpProviderProbe {
    #[must_use]
    pub fn new(timeout: Duration) -> Self {
        Self { timeout }
    }
}

impl Default for HttpProviderProbe {
    fn default() -> Self {
        Self::new(Duration::from_secs(10))
    }
}

impl ProviderProbe for HttpProviderProbe {
    /// Issues a minimal authenticated request. Because probe payloads differ
    /// per protocol, this performs a request to `<base_url>` with the API
    /// key as bearer (OpenAI-compatible) and treats any HTTP answer —
    /// including 401/404 — as "endpoint reachable"; only DNS/TLS/timeout
    /// failures count as unreachable. Protocol-aware deep probing is a
    /// per-kernel concern added alongside each adapter.
    #[instrument(skip(self, api_key), name = "provider.probe")]
    fn probe(&self, profile: &ProviderProfile, api_key: Option<&str>) -> Result<ProbeOutcome> {
        if profile.base_url.is_empty() {
            return Err(Error::InvalidProfile("base_url is empty".into()));
        }
        let client = reqwest::blocking::Client::builder()
            .timeout(self.timeout)
            .build()
            .map_err(|e| Error::Storage(format!("http client: {e}")))?;
        let mut request = client.get(&profile.base_url);
        if let Some(key) = api_key {
            request = request.bearer_auth(key);
        }
        let started = Instant::now();
        let outcome = match request.send() {
            Ok(response) => ProbeOutcome {
                ok: response.status().is_success() || response.status().as_u16() != 0,
                http_status: Some(response.status().as_u16()),
                latency_ms: Some(u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)),
                message: format!("endpoint reachable (HTTP {})", response.status().as_u16()),
            },
            Err(e) => ProbeOutcome {
                ok: false,
                http_status: None,
                latency_ms: None,
                message: format!("unreachable: {e}"),
            },
        };
        Ok(outcome)
    }
}
