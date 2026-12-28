//! Remote hosts (设置 → 远程): pairing a remote machine that runs the same
//! app in headless mode (`agent-harness --remote-serve`) and driving its
//! kernels from this cockpit.
//!
//! The wire protocol is deliberately tiny and JSON over HTTP/1.1 so it can be
//! implemented with the standard library only (see `ah-remote-server`) and
//! stays free of C dependencies for the cross-architecture build matrix:
//!
//! ```text
//! POST /v1/pair      { "name": "laptop", "token": "<pairing token>" }
//!                    → { "host_id": "…", "name": "…" }
//! GET  /v1/health    (Authorization: Bearer <token>)
//!                    → { "ok": true, "version": "…", "platform": "…",
//!                        "kernels": ["pi", "codex", …] }
//! GET  /v1/sessions?kernel=pi&cwd=/path
//!                    → { "sessions": [{ "id", "title", "started_at" }] }
//! POST /v1/prompt    { "kernel": "pi", "cwd": "/path", "prompt": "…" }
//!                    → { "session_id": "…", "output": "…" }
//! ```
//!
//! Adding `"stream": true` to the prompt body switches the answer to
//! `application/x-ndjson`: one `{ "delta": "…" }` line per incremental chunk,
//! then a final `{ "done": true, "session_id": "…", "output": "…" }` or
//! `{ "error": "…" }` line.
//!
//! Everything in this module is pure data and validation.

use serde::{Deserialize, Serialize};

/// One paired remote machine. The pairing token is **never** stored here:
/// it lives in the OS keyring under [`RemoteHost::token_ref`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteHost {
    /// Stable id derived from the pairing (slug of the name).
    pub id: String,
    pub name: String,
    /// Base URL of the remote service, normalized (no trailing slash).
    pub address: String,
    /// Keyring reference holding the pairing token.
    #[serde(default)]
    pub token_ref: String,
    /// Millisecond epoch of pairing.
    #[serde(default)]
    pub paired_at: u64,
    /// Millisecond epoch of the last successful health check.
    #[serde(default)]
    pub last_seen: Option<u64>,
    /// Version string reported by the remote, when known.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub remote_version: String,
    /// Kernels installed on the remote machine.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub kernels: Vec<String>,
}

impl RemoteHost {
    /// Keyring reference for this host's pairing token.
    #[must_use]
    pub fn key_ref(id: &str) -> String {
        format!("ah/remote/{id}")
    }

    pub fn validate(&self) -> Result<(), String> {
        if !is_valid_host_id(&self.id) {
            return Err(format!(
                "host id `{}` must be ascii letters/digits/`-`/`_`",
                self.id
            ));
        }
        if self.name.trim().is_empty() {
            return Err("host name is required".into());
        }
        normalize_address(&self.address)?;
        if self.token_ref.is_empty() {
            return Err("host has no pairing token reference".into());
        }
        Ok(())
    }
}

/// Result of a health probe against a remote host.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RemoteHealth {
    pub version: String,
    pub platform: String,
    pub kernels: Vec<String>,
}

/// One session that exists on the remote machine.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RemoteSession {
    pub id: String,
    pub title: String,
    pub started_at: String,
}

/// One entry of a remote directory listing.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RemoteEntry {
    pub name: String,
    /// Absolute path on the remote machine.
    pub path: String,
    pub is_dir: bool,
    /// File size in bytes (0 for directories).
    pub size: u64,
}

/// Outcome of a prompt sent to a remote kernel.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct RemoteReply {
    pub session_id: String,
    pub output: String,
}

/// Parses the "allowed roots" text: one directory per line, or separated by
/// `;`. Empty entries are dropped and duplicates removed, so an empty result
/// means "unrestricted".
#[must_use]
pub fn parse_roots(text: &str) -> Vec<std::path::PathBuf> {
    let mut roots: Vec<std::path::PathBuf> = Vec::new();
    for part in text.split([';', '\n', '\r']) {
        let part = part.trim();
        if part.is_empty() {
            continue;
        }
        let path = std::path::PathBuf::from(part);
        if !roots.contains(&path) {
            roots.push(path);
        }
    }
    roots
}

/// Whether `candidate` (already canonicalized) lives inside `root` (also
/// canonicalized). Pure prefix rule: `/a/bc` is **not** inside `/a/b`.
#[must_use]
pub fn path_within_root(root: &std::path::Path, candidate: &std::path::Path) -> bool {
    candidate.starts_with(root)
}

/// Whether `candidate` is allowed by `roots`; an empty list allows anything.
#[must_use]
pub fn path_allowed(roots: &[std::path::PathBuf], candidate: &std::path::Path) -> bool {
    roots.is_empty() || roots.iter().any(|root| path_within_root(root, candidate))
}

/// Host ids double as keyring references and file names.
#[must_use]
pub fn is_valid_host_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 64
        && id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
}

/// Validates and normalizes a remote base URL: must be `http(s)://host[:port]`
/// with an optional path prefix, no query/fragment, no credentials, no
/// whitespace. Trailing slashes are dropped so callers can append paths.
pub fn normalize_address(address: &str) -> Result<String, String> {
    let trimmed = address.trim();
    if trimmed.is_empty() {
        return Err("remote address is required".into());
    }
    let Some((scheme, rest)) = trimmed.split_once("://") else {
        return Err(format!(
            "remote address must start with http:// or https://, got `{trimmed}`"
        ));
    };
    if !scheme.eq_ignore_ascii_case("http") && !scheme.eq_ignore_ascii_case("https") {
        return Err(format!("unsupported remote scheme `{scheme}`"));
    }
    if rest.is_empty() || rest.starts_with('/') {
        return Err("remote address needs a host".into());
    }
    if trimmed.contains(char::is_whitespace) {
        return Err("remote address must not contain whitespace".into());
    }
    if trimmed.contains('?') || trimmed.contains('#') {
        return Err("remote address must not carry a query or fragment".into());
    }
    if rest.contains('@') {
        return Err("remote address must not embed credentials".into());
    }
    let host_port = rest.split('/').next().unwrap_or_default();
    let host = host_port.split(':').next().unwrap_or_default();
    if host.is_empty() {
        return Err("remote address needs a host".into());
    }
    let normalized = trimmed.trim_end_matches('/').to_owned();
    Ok(normalized)
}

/// A pairing token must be long enough to be unguessable and free of
/// whitespace (it travels as a bearer token).
pub fn validate_token(token: &str) -> Result<(), String> {
    let token = token.trim();
    if token.len() < 16 {
        return Err("pairing token must be at least 16 characters".into());
    }
    if token.contains(char::is_whitespace) {
        return Err("pairing token must not contain whitespace".into());
    }
    Ok(())
}

/// Derives a unique, safe host id from a display name.
#[must_use]
pub fn host_id(name: &str, taken: &[String]) -> String {
    let mut base = String::new();
    for ch in name.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            base.push(ch.to_ascii_lowercase());
        } else if (ch.is_whitespace() || ch == '-' || ch == '_') && !base.ends_with('-') {
            base.push('-');
        }
        if base.len() >= 32 {
            break;
        }
    }
    let base = base.trim_matches('-').to_owned();
    let base = if base.is_empty() {
        "host".to_owned()
    } else {
        base
    };
    if !taken.contains(&base) {
        return base;
    }
    for n in 2.. {
        let candidate = format!("{base}-{n}");
        if !taken.contains(&candidate) {
            return candidate;
        }
    }
    base
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn addresses_are_validated_and_normalized() {
        assert_eq!(
            normalize_address(" http://192.168.1.9:7788/ ").unwrap(),
            "http://192.168.1.9:7788"
        );
        assert_eq!(
            normalize_address("https://box.local/agent/").unwrap(),
            "https://box.local/agent"
        );
        for bad in [
            "",
            "box.local:7788",
            "ftp://box.local",
            "http://",
            "http://box local",
            "http://user:pw@box.local",
            "http://box.local?x=1",
        ] {
            assert!(normalize_address(bad).is_err(), "`{bad}` must be rejected");
        }
    }

    #[test]
    fn tokens_must_be_long_and_whitespace_free() {
        assert!(validate_token("0123456789abcdef").is_ok());
        assert!(validate_token("short").is_err());
        assert!(validate_token("0123456789abc def").is_err());
    }

    #[test]
    fn host_ids_are_unique_and_safe() {
        assert_eq!(host_id("Build Box", &[]), "build-box");
        assert_eq!(host_id("Build Box", &["build-box".into()]), "build-box-2");
        assert_eq!(host_id("中文名", &[]), "host");
        assert!(is_valid_host_id(&host_id("../../etc", &[])));
        assert!(!is_valid_host_id("../x"));
        assert_eq!(RemoteHost::key_ref("build-box"), "ah/remote/build-box");
    }

    #[test]
    fn roots_parse_lines_and_semicolons_and_dedupe() {
        assert_eq!(parse_roots(""), Vec::<std::path::PathBuf>::new());
        assert_eq!(
            parse_roots(" /a ; /b\n/a\n\n"),
            vec![
                std::path::PathBuf::from("/a"),
                std::path::PathBuf::from("/b")
            ]
        );
        assert_eq!(
            parse_roots("C:\\work"),
            vec![std::path::PathBuf::from("C:\\work")]
        );
    }

    #[test]
    fn root_prefix_rule_is_path_aware() {
        let root = std::path::Path::new("/a/b");
        assert!(path_within_root(root, std::path::Path::new("/a/b")));
        assert!(path_within_root(root, std::path::Path::new("/a/b/c.txt")));
        // `/a/bc` is a sibling, not a child.
        assert!(!path_within_root(root, std::path::Path::new("/a/bc")));
        assert!(!path_within_root(root, std::path::Path::new("/a")));
        // An empty allowlist means unrestricted.
        assert!(path_allowed(&[], std::path::Path::new("/anything")));
        assert!(path_allowed(
            &[std::path::PathBuf::from("/a")],
            std::path::Path::new("/a/x")
        ));
        assert!(!path_allowed(
            &[std::path::PathBuf::from("/a")],
            std::path::Path::new("/b/x")
        ));
    }

    #[test]
    fn host_validation_catches_missing_fields() {
        let mut host = RemoteHost {
            id: "box".into(),
            name: "Box".into(),
            address: "http://box.local:7788".into(),
            token_ref: "ah/remote/box".into(),
            paired_at: 0,
            last_seen: None,
            remote_version: String::new(),
            kernels: Vec::new(),
        };
        assert!(host.validate().is_ok());
        host.address = "not-a-url".into();
        assert!(host.validate().is_err());
        host.address = "http://box.local:7788".into();
        host.name = "  ".into();
        assert!(host.validate().is_err());
    }
}
