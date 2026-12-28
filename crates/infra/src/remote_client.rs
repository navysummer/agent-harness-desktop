//! HTTP client for the remote-host protocol (设置 → 远程).
//!
//! Blocking by contract (`reqwest::blocking` + rustls, same stack as the
//! provider probe): callers stay off the UI thread. The server side lives in
//! `ah-remote-server`; the wire shapes are documented in
//! `ah_domain::remote`.

use std::io::BufRead;
use std::time::Duration;

use ah_domain::{Error, RemoteEntry, RemoteHealth, RemoteReply, RemoteSession, Result};
use ah_ports::RemoteClient;
use base64::Engine as _;
use tracing::instrument;

pub struct HttpRemoteClient {
    timeout: Duration,
    /// Prompts run a whole agent turn on the remote kernel, so they get a
    /// much longer budget than health/session calls.
    prompt_timeout: Duration,
}

impl HttpRemoteClient {
    #[must_use]
    pub fn new(timeout: Duration) -> Self {
        Self {
            timeout,
            prompt_timeout: Duration::from_secs(600),
        }
    }

    /// Overrides the prompt budget (tests use a short one).
    #[must_use]
    pub fn with_prompt_timeout(mut self, timeout: Duration) -> Self {
        self.prompt_timeout = timeout;
        self
    }

    fn client_with(timeout: Duration) -> Result<reqwest::blocking::Client> {
        reqwest::blocking::Client::builder()
            .timeout(timeout)
            .build()
            .map_err(|e| Error::Storage(format!("http client: {e}")))
    }

    fn client(&self) -> Result<reqwest::blocking::Client> {
        Self::client_with(self.timeout)
    }

    /// Turns a response into JSON, surfacing the server's `error` field when
    /// the status is not a success.
    fn json(response: reqwest::blocking::Response, what: &str) -> Result<serde_json::Value> {
        let status = response.status();
        let body = response.text().unwrap_or_default();
        if !status.is_success() {
            let detail = serde_json::from_str::<serde_json::Value>(&body)
                .ok()
                .and_then(|v| v.get("error").and_then(|e| e.as_str()).map(str::to_owned))
                .unwrap_or_else(|| body.trim().to_owned());
            return Err(Error::Storage(format!(
                "remote {what} failed (HTTP {}): {detail}",
                status.as_u16()
            )));
        }
        serde_json::from_str(&body)
            .map_err(|e| Error::Storage(format!("remote {what}: invalid response: {e}")))
    }
}

impl RemoteClient for HttpRemoteClient {
    #[instrument(skip(self, token), name = "remote.health")]
    fn health(&self, address: &str, token: &str) -> Result<RemoteHealth> {
        let response = self
            .client()?
            .get(format!("{}/v1/health", address.trim_end_matches('/')))
            .bearer_auth(token)
            .send()
            .map_err(|e| Error::Storage(format!("remote unreachable: {e}")))?;
        let value = Self::json(response, "health")?;
        let kernels = value
            .get("kernels")
            .and_then(serde_json::Value::as_array)
            .map_or_else(Vec::new, |list| {
                list.iter()
                    .filter_map(|k| k.as_str().map(str::to_owned))
                    .collect()
            });
        Ok(RemoteHealth {
            version: string_field(&value, "version"),
            platform: string_field(&value, "platform"),
            kernels,
        })
    }

    #[instrument(skip(self, token), name = "remote.pair")]
    fn pair(&self, address: &str, token: &str, name: &str) -> Result<String> {
        let response = self
            .client()?
            .post(format!("{}/v1/pair", address.trim_end_matches('/')))
            .json(&serde_json::json!({ "name": name, "token": token }))
            .send()
            .map_err(|e| Error::Storage(format!("remote unreachable: {e}")))?;
        let value = Self::json(response, "pairing")?;
        let host_id = string_field(&value, "host_id");
        if host_id.is_empty() {
            return Err(Error::Storage("remote pairing returned no host id".into()));
        }
        Ok(host_id)
    }

    #[instrument(skip(self, token), name = "remote.sessions")]
    fn sessions(
        &self,
        address: &str,
        token: &str,
        kernel: &str,
        cwd: Option<&str>,
    ) -> Result<Vec<RemoteSession>> {
        let mut query: Vec<(&str, &str)> = vec![("kernel", kernel)];
        if let Some(cwd) = cwd {
            query.push(("cwd", cwd));
        }
        let response = self
            .client()?
            .get(format!("{}/v1/sessions", address.trim_end_matches('/')))
            .query(&query)
            .bearer_auth(token)
            .send()
            .map_err(|e| Error::Storage(format!("remote unreachable: {e}")))?;
        let value = Self::json(response, "sessions")?;
        Ok(value
            .get("sessions")
            .and_then(serde_json::Value::as_array)
            .map_or_else(Vec::new, |list| {
                list.iter()
                    .map(|s| RemoteSession {
                        id: string_field(s, "id"),
                        title: string_field(s, "title"),
                        started_at: string_field(s, "started_at"),
                    })
                    .collect()
            }))
    }

    #[instrument(skip(self, token), name = "remote.list_dir")]
    fn list_dir(&self, address: &str, token: &str, dir: &str) -> Result<Vec<RemoteEntry>> {
        let response = self
            .client()?
            .get(format!("{}/v1/files", address.trim_end_matches('/')))
            .query(&[("path", dir)])
            .bearer_auth(token)
            .send()
            .map_err(|e| Error::Storage(format!("remote unreachable: {e}")))?;
        let value = Self::json(response, "files")?;
        Ok(value
            .get("entries")
            .and_then(serde_json::Value::as_array)
            .map_or_else(Vec::new, |list| {
                list.iter()
                    .map(|entry| RemoteEntry {
                        name: string_field(entry, "name"),
                        path: string_field(entry, "path"),
                        is_dir: entry
                            .get("is_dir")
                            .and_then(serde_json::Value::as_bool)
                            .unwrap_or(false),
                        size: entry
                            .get("size")
                            .and_then(serde_json::Value::as_u64)
                            .unwrap_or(0),
                    })
                    .collect()
            }))
    }

    #[instrument(skip(self, token), name = "remote.read_file")]
    fn read_file(&self, address: &str, token: &str, path: &str) -> Result<String> {
        let response = self
            .client()?
            .get(format!("{}/v1/file", address.trim_end_matches('/')))
            .query(&[("path", path)])
            .bearer_auth(token)
            .send()
            .map_err(|e| Error::Storage(format!("remote unreachable: {e}")))?;
        let value = Self::json(response, "file")?;
        Ok(string_field(&value, "text"))
    }

    #[instrument(skip(self, token, text), name = "remote.write_file")]
    fn write_file(&self, address: &str, token: &str, path: &str, text: &str) -> Result<u64> {
        let response = self
            .client()?
            .post(format!("{}/v1/file", address.trim_end_matches('/')))
            .bearer_auth(token)
            .json(&serde_json::json!({ "path": path, "text": text }))
            .send()
            .map_err(|e| Error::Storage(format!("remote unreachable: {e}")))?;
        let value = Self::json(response, "write")?;
        Ok(value
            .get("size")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0))
    }

    #[instrument(skip(self, token), name = "remote.read_blob")]
    fn read_blob(&self, address: &str, token: &str, path: &str) -> Result<Vec<u8>> {
        let response = self
            .client()?
            .get(format!("{}/v1/blob", address.trim_end_matches('/')))
            .query(&[("path", path)])
            .bearer_auth(token)
            .send()
            .map_err(|e| Error::Storage(format!("remote unreachable: {e}")))?;
        let value = Self::json(response, "blob")?;
        let data = string_field(&value, "data");
        base64::engine::general_purpose::STANDARD
            .decode(data)
            .map_err(|e| Error::Storage(format!("remote blob: invalid base64: {e}")))
    }

    #[instrument(skip(self, token, bytes), name = "remote.write_blob")]
    fn write_blob(&self, address: &str, token: &str, path: &str, bytes: &[u8]) -> Result<u64> {
        let data = base64::engine::general_purpose::STANDARD.encode(bytes);
        let response = self
            .client()?
            .post(format!("{}/v1/blob", address.trim_end_matches('/')))
            .bearer_auth(token)
            .json(&serde_json::json!({ "path": path, "data": data }))
            .send()
            .map_err(|e| Error::Storage(format!("remote unreachable: {e}")))?;
        let value = Self::json(response, "blob write")?;
        Ok(value
            .get("size")
            .and_then(serde_json::Value::as_u64)
            .unwrap_or(0))
    }

    #[instrument(skip(self, token, prompt, on_delta), name = "remote.prompt_stream")]
    fn prompt_stream(
        &self,
        address: &str,
        token: &str,
        kernel: &str,
        cwd: &str,
        prompt: &str,
        on_delta: &(dyn Fn(&str) + Send),
    ) -> Result<RemoteReply> {
        let response = Self::client_with(self.prompt_timeout)?
            .post(format!("{}/v1/prompt", address.trim_end_matches('/')))
            .bearer_auth(token)
            .json(&serde_json::json!({
                "kernel": kernel,
                "cwd": cwd,
                "prompt": prompt,
                "stream": true,
            }))
            .send()
            .map_err(|e| Error::Storage(format!("remote unreachable: {e}")))?;
        if !response.status().is_success() {
            // Error answers are still plain JSON (`{ "error": … }`).
            let _ = Self::json(response, "prompt")?;
            return Err(Error::Storage("remote prompt failed".into()));
        }
        let mut reader = std::io::BufReader::new(response);
        let mut line = String::new();
        loop {
            line.clear();
            let read = reader
                .read_line(&mut line)
                .map_err(|e| Error::Storage(format!("remote stream: {e}")))?;
            if read == 0 {
                break;
            }
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let value: serde_json::Value = serde_json::from_str(trimmed)
                .map_err(|e| Error::Storage(format!("remote stream: invalid line: {e}")))?;
            if let Some(message) = value.get("error").and_then(|v| v.as_str()) {
                return Err(Error::Storage(format!("remote prompt failed: {message}")));
            }
            if let Some(delta) = value.get("delta").and_then(|v| v.as_str()) {
                on_delta(delta);
            }
            if value.get("done").and_then(serde_json::Value::as_bool) == Some(true) {
                return Ok(RemoteReply {
                    session_id: string_field(&value, "session_id"),
                    output: string_field(&value, "output"),
                });
            }
        }
        Err(Error::Storage(
            "remote stream ended without a final reply".into(),
        ))
    }

    #[instrument(skip(self, token, prompt), name = "remote.prompt")]
    fn prompt(
        &self,
        address: &str,
        token: &str,
        kernel: &str,
        cwd: &str,
        prompt: &str,
    ) -> Result<RemoteReply> {
        let response = Self::client_with(self.prompt_timeout)?
            .post(format!("{}/v1/prompt", address.trim_end_matches('/')))
            .bearer_auth(token)
            .json(&serde_json::json!({
                "kernel": kernel,
                "cwd": cwd,
                "prompt": prompt,
            }))
            .send()
            .map_err(|e| Error::Storage(format!("remote unreachable: {e}")))?;
        let value = Self::json(response, "prompt")?;
        Ok(RemoteReply {
            session_id: string_field(&value, "session_id"),
            output: string_field(&value, "output"),
        })
    }
}

fn string_field(value: &serde_json::Value, key: &str) -> String {
    value
        .get(key)
        .and_then(serde_json::Value::as_str)
        .unwrap_or_default()
        .to_owned()
}
