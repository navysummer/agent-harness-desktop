//! GitHub releases feed for the update check (rustls only, no C deps).

use std::time::Duration;

use ah_domain::Result;
use ah_ports::{ReleaseInfo, UpdateSource};

/// Default repository the app ships from.
pub const DEFAULT_REPO: &str = "navysummer/agent-harness-desktop";

pub struct GitHubReleases {
    repo: String,
    timeout: Duration,
}

impl GitHubReleases {
    #[must_use]
    pub fn new(repo: impl Into<String>) -> Self {
        Self {
            repo: repo.into(),
            timeout: Duration::from_secs(8),
        }
    }

    /// Test/offline constructor with a custom timeout.
    #[must_use]
    pub fn with_timeout(repo: impl Into<String>, timeout: Duration) -> Self {
        Self {
            repo: repo.into(),
            timeout,
        }
    }
}

impl UpdateSource for GitHubReleases {
    fn latest_release(&self) -> Result<ReleaseInfo> {
        let url = format!("https://api.github.com/repos/{}/releases/latest", self.repo);
        let client = reqwest::blocking::Client::builder()
            .timeout(self.timeout)
            .user_agent(concat!("agent-harness/", env!("CARGO_PKG_VERSION")))
            .build()
            .map_err(|e| ah_domain::Error::Storage(format!("http client: {e}")))?;
        let response = client
            .get(&url)
            .header("Accept", "application/vnd.github+json")
            .send()
            .map_err(|e| ah_domain::Error::Storage(format!("update check failed: {e}")))?;
        if !response.status().is_success() {
            return Err(ah_domain::Error::Storage(format!(
                "update check failed: HTTP {}",
                response.status().as_u16()
            )));
        }
        let body: serde_json::Value = response
            .json()
            .map_err(|e| ah_domain::Error::Storage(format!("update feed: {e}")))?;
        let tag = body
            .get("tag_name")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| ah_domain::Error::Storage("release feed has no tag_name".into()))?;
        let url = body
            .get("html_url")
            .and_then(serde_json::Value::as_str)
            .unwrap_or("https://github.com")
            .to_owned();
        Ok(ReleaseInfo {
            tag: tag.to_owned(),
            url,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unreachable_feed_is_an_error_not_a_panic() {
        // Port 9 (discard) is closed on purpose: the call must fail fast.
        let source = GitHubReleases::with_timeout("127.0.0.1:9/none", Duration::from_millis(300));
        assert!(source.latest_release().is_err());
    }
}
