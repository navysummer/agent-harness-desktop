//! Update check use case: compare the running version with the latest release.

use std::sync::Arc;

use ah_domain::Result;
use ah_ports::UpdateSource;

/// Result of one update check.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UpdateStatus {
    /// Version currently running (`CARGO_PKG_VERSION`).
    pub current: String,
    /// Tag of the latest published release.
    pub latest: String,
    /// Page of that release.
    pub url: String,
    /// Whether `latest` is newer than `current`.
    pub newer: bool,
}

pub struct UpdateService {
    source: Arc<dyn UpdateSource>,
    current: String,
}

impl UpdateService {
    #[must_use]
    pub fn new(source: Arc<dyn UpdateSource>, current: impl Into<String>) -> Self {
        Self {
            source,
            current: current.into(),
        }
    }

    /// Fetches the latest release and compares it with the running version.
    pub fn check(&self) -> Result<UpdateStatus> {
        let release = self.source.latest_release()?;
        Ok(UpdateStatus {
            current: self.current.clone(),
            newer: is_newer(&release.tag, &self.current),
            latest: release.tag,
            url: release.url,
        })
    }
}

/// `true` when `latest` (e.g. `v1.2.0`) is newer than `current` (`0.1.0`).
#[must_use]
pub fn is_newer(latest: &str, current: &str) -> bool {
    parse(latest) > parse(current)
}

fn parse(version: &str) -> (u64, u64, u64) {
    let trimmed = version.trim().trim_start_matches(['v', 'V']);
    let core = trimmed.split(['-', '+']).next().unwrap_or(trimmed);
    let mut parts = core.split('.').map(|part| part.parse::<u64>().unwrap_or(0));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compares_semantic_versions() {
        assert!(is_newer("v1.2.0", "1.1.9"));
        assert!(is_newer("v0.1.1", "0.1.0"));
        assert!(!is_newer("v0.1.0", "0.1.0"));
        assert!(!is_newer("v0.0.9", "0.1.0"));
        // Pre-release / build metadata is ignored for the comparison.
        assert!(is_newer("v2.0.0-beta.1", "1.9.9"));
        assert!(!is_newer("not-a-version", "0.1.0"));
    }

    struct Fixed(&'static str, &'static str);

    impl UpdateSource for Fixed {
        fn latest_release(&self) -> Result<ah_ports::ReleaseInfo> {
            Ok(ah_ports::ReleaseInfo {
                tag: self.0.to_owned(),
                url: self.1.to_owned(),
            })
        }
    }

    #[test]
    fn check_reports_newer_and_url() {
        let service = UpdateService::new(Arc::new(Fixed("v9.9.9", "https://example.com")), "0.1.0");
        let status = service.check().expect("check");
        assert!(status.newer);
        assert_eq!(status.latest, "v9.9.9");
        assert_eq!(status.url, "https://example.com");
        assert_eq!(status.current, "0.1.0");
    }
}
