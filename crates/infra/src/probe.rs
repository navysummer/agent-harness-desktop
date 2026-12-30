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
    fn list_models(&self, base_url: &str, api_key: Option<&str>) -> Result<Vec<String>> {
        fetch_model_ids(base_url, api_key)
    }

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

/// Lists the model ids a provider advertises (`GET <base>/models`, the
/// OpenAI-compatible shape `{ "data": [{ "id": … }] }`).
///
/// Blocking by contract: the UI runs it on a worker thread. A provider whose
/// base URL carries no `/v1` suffix gets one retry against `<base>/v1/models`
/// because most relays mount the listing there.
pub fn fetch_model_ids(base_url: &str, api_key: Option<&str>) -> Result<Vec<String>> {
    let base = base_url.trim().trim_end_matches('/');
    if base.is_empty() {
        return Err(Error::InvalidProfile("base_url is empty".into()));
    }
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .build()
        .map_err(|e| Error::Storage(format!("http client: {e}")))?;
    let mut urls = vec![format!("{base}/models")];
    if !base.ends_with("/v1") {
        urls.push(format!("{base}/v1/models"));
    }
    let mut last_error = None;
    for url in urls {
        let mut request = client.get(&url);
        if let Some(key) = api_key.filter(|key| !key.is_empty()) {
            request = request.bearer_auth(key);
        }
        match request.send() {
            Ok(response) if response.status().is_success() => {
                let body: serde_json::Value = response
                    .json()
                    .map_err(|e| Error::Storage(format!("{url}: invalid JSON ({e})")))?;
                let ids = parse_model_ids(&body);
                if ids.is_empty() {
                    last_error = Some(Error::Storage(format!("{url}: no models listed")));
                    continue;
                }
                return Ok(ids);
            }
            Ok(response) => {
                last_error = Some(Error::Storage(format!(
                    "{url}: HTTP {}",
                    response.status().as_u16()
                )));
            }
            Err(e) => last_error = Some(Error::Storage(format!("{url}: {e}"))),
        }
    }
    Err(last_error.unwrap_or_else(|| Error::Storage("model listing failed".into())))
}

/// Extracts model ids from either the `OpenAI` shape (`data[].id`) or the
/// `{ "models": [{ "name": "models/…" }] }` shape Gemini uses.
fn parse_model_ids(body: &serde_json::Value) -> Vec<String> {
    let list = body
        .get("data")
        .and_then(serde_json::Value::as_array)
        .or_else(|| body.get("models").and_then(serde_json::Value::as_array));
    let Some(list) = list else {
        return Vec::new();
    };
    let mut ids: Vec<String> = list
        .iter()
        .filter_map(|entry| {
            entry
                .get("id")
                .and_then(serde_json::Value::as_str)
                .or_else(|| entry.get("name").and_then(serde_json::Value::as_str))
                .map(str::to_owned)
        })
        .map(|id| id.trim().trim_start_matches("models/").to_owned())
        .filter(|id| !id.is_empty())
        .collect();
    ids.sort();
    ids.dedup();
    ids
}
