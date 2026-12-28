//! Remote host service (`agent-harness --remote-serve`).
//!
//! A deliberately tiny HTTP/1.1 + JSON server implemented on `std::net`, so
//! the remote feature adds **no** C dependencies and no async runtime to the
//! cross-architecture build matrix. It exposes this machine's kernels to a
//! cockpit that paired with it (设置 → 远程):
//!
//! ```text
//! POST /v1/pair     { "name": "laptop", "token": "<pairing token>" }  (no auth)
//! GET  /v1/health                                            (Bearer)
//! GET  /v1/sessions?kernel=pi&cwd=/path                      (Bearer)
//! POST /v1/prompt   { "kernel": "pi", "cwd": "/path", "prompt": "…" }  (Bearer)
//! ```
//!
//! Everything except `/v1/pair` requires `Authorization: Bearer <token>`;
//! `/v1/pair` itself must present the same token in its body, so a stranger
//! who can reach the port still cannot drive the kernels.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::time::Duration;

use ah_domain::{Error, KernelId, Result, is_valid_host_id};
use ah_ports::RemoteKernelHost;
use base64::Engine as _;

/// Default port the remote service listens on.
pub const DEFAULT_PORT: u16 = 7788;
/// Largest accepted request body (a prompt with context fits easily).
const MAX_BODY: usize = 4 * 1024 * 1024;
/// Size cap for binary transfers (8 MiB before base64 expansion).
const BLOB_LIMIT: u64 = 8 * 1024 * 1024;
/// How long one remote prompt may run on the local kernel.
const PROMPT_TIMEOUT: Duration = Duration::from_secs(600);

/// Configuration of the remote service.
#[derive(Debug, Clone)]
pub struct ServerConfig {
    /// Address to bind, e.g. `0.0.0.0:7788` or `127.0.0.1:0` (tests).
    pub bind: String,
    /// Pairing token clients must present (>= 16 chars).
    pub token: String,
    /// Version string reported by `/v1/health`.
    pub version: String,
    /// Directories the file routes may touch (设置 → 远程 的「允许访问的目录」).
    /// Empty = unrestricted; otherwise every path is canonicalized and must
    /// live inside one of these roots.
    pub roots: Vec<PathBuf>,
}

impl ServerConfig {
    /// Default bind address plus a caller-supplied token.
    #[must_use]
    pub fn new(token: impl Into<String>) -> Self {
        Self {
            bind: format!("0.0.0.0:{DEFAULT_PORT}"),
            token: token.into(),
            version: env!("CARGO_PKG_VERSION").to_owned(),
            roots: Vec::new(),
        }
    }

    /// Restricts the file routes to these directories (canonicalized at
    /// start; a root that does not exist is an error, not a silent no-op).
    #[must_use]
    pub fn with_roots(mut self, roots: Vec<PathBuf>) -> Self {
        self.roots = roots;
        self
    }

    /// Overrides the bind address (tests bind an ephemeral port).
    #[must_use]
    pub fn with_bind(mut self, bind: impl Into<String>) -> Self {
        self.bind = bind.into();
        self
    }
}

/// Handle of a running remote service.
pub struct RemoteServerHandle {
    addr: SocketAddr,
    shutdown: Arc<AtomicBool>,
}

impl RemoteServerHandle {
    /// Address the listener actually bound (resolves port 0).
    #[must_use]
    pub fn addr(&self) -> SocketAddr {
        self.addr
    }

    /// Base URL a client should use to reach this server from this machine.
    #[must_use]
    pub fn base_url(&self) -> String {
        let host = if self.addr.ip().is_unspecified() {
            "127.0.0.1".to_owned()
        } else {
            self.addr.ip().to_string()
        };
        format!("http://{host}:{}", self.addr.port())
    }

    /// Stops accepting new connections (in-flight requests finish).
    pub fn shutdown(&self) {
        self.shutdown.store(true, Ordering::SeqCst);
    }
}

/// Binds the listener and serves requests on a background thread.
pub fn start(config: &ServerConfig, host: Arc<dyn RemoteKernelHost>) -> Result<RemoteServerHandle> {
    if config.token.trim().len() < 16 {
        return Err(Error::Storage(
            "remote pairing token must be at least 16 characters".into(),
        ));
    }
    let listener = TcpListener::bind(&config.bind)
        .map_err(|e| Error::Storage(format!("binding {}: {e}", config.bind)))?;
    let addr = listener
        .local_addr()
        .map_err(|e| Error::Storage(format!("local_addr: {e}")))?;
    listener
        .set_nonblocking(true)
        .map_err(|e| Error::Storage(format!("set_nonblocking: {e}")))?;
    let shutdown = Arc::new(AtomicBool::new(false));
    // Roots are canonicalized once: comparisons then never depend on
    // symlinks or relative segments in the incoming request.
    let mut roots = Vec::with_capacity(config.roots.len());
    for root in &config.roots {
        let canonical = std::fs::canonicalize(root).map_err(|e| {
            Error::Storage(format!(
                "allowed root {} is not usable: {e}",
                root.display()
            ))
        })?;
        roots.push(canonical);
    }
    if roots.is_empty() {
        tracing::warn!(
            "remote file routes are unrestricted; configure allowed roots to limit them"
        );
    } else {
        tracing::info!(roots = roots.len(), "remote file routes are restricted");
    }
    let state = Arc::new(ServerState {
        host,
        token: config.token.clone(),
        version: config.version.clone(),
        host_id: machine_id(),
        roots,
    });
    let stop = Arc::clone(&shutdown);
    std::thread::Builder::new()
        .name("ah-remote-server".into())
        .spawn(move || accept_loop(&listener, &state, &stop))
        .map_err(|e| Error::Storage(format!("spawn accept loop: {e}")))?;
    tracing::info!(%addr, "remote service listening");
    Ok(RemoteServerHandle { addr, shutdown })
}

struct ServerState {
    host: Arc<dyn RemoteKernelHost>,
    token: String,
    version: String,
    host_id: String,
    /// Canonicalized allowlist for the file routes (empty = unrestricted).
    roots: Vec<PathBuf>,
}

fn accept_loop(listener: &TcpListener, state: &Arc<ServerState>, stop: &Arc<AtomicBool>) {
    while !stop.load(Ordering::SeqCst) {
        match listener.accept() {
            Ok((stream, peer)) => {
                let state = Arc::clone(state);
                // One thread per connection: prompts block for a whole turn.
                let _ = std::thread::Builder::new()
                    .name("ah-remote-conn".into())
                    .spawn(move || {
                        if let Err(e) = handle_connection(stream, &state) {
                            tracing::debug!(%peer, error = %e, "remote connection ended");
                        }
                    });
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(25));
            }
            Err(e) => {
                tracing::warn!(error = %e, "remote accept failed");
                std::thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

/// One parsed HTTP request.
struct Request {
    method: String,
    path: String,
    query: Vec<(String, String)>,
    headers: Vec<(String, String)>,
    body: Vec<u8>,
}

impl Request {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(key, _)| key.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    fn query(&self, key: &str) -> Option<&str> {
        self.query
            .iter()
            .find(|(k, _)| k == key)
            .map(|(_, v)| v.as_str())
    }

    fn json(&self) -> Result<serde_json::Value> {
        serde_json::from_slice(&self.body)
            .map_err(|e| Error::Storage(format!("invalid JSON body: {e}")))
    }
}

fn handle_connection(stream: TcpStream, state: &ServerState) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(30)))?;
    stream.set_write_timeout(Some(Duration::from_secs(30)))?;
    let mut reader = BufReader::new(stream.try_clone()?);
    let Some(request) = read_request(&mut reader)? else {
        return Ok(());
    };
    // Streaming prompts answer with `application/x-ndjson` instead of a
    // single JSON body, so they bypass `route`.
    if request.method == "POST" && request.path == "/v1/prompt" && wants_stream(&request) {
        if authorized(&request, state) {
            handle_prompt_stream(stream, &request, state)
        } else {
            let (status, body) = unauthorized();
            write_response(stream, status, &body)
        }
    } else {
        let (status, body) = route(&request, state);
        write_response(stream, status, &body)
    }
}

/// Reads one request; `Ok(None)` when the peer closed without sending one.
fn read_request(reader: &mut BufReader<TcpStream>) -> std::io::Result<Option<Request>> {
    let mut line = String::new();
    if reader.read_line(&mut line)? == 0 {
        return Ok(None);
    }
    let mut parts = line.split_whitespace();
    let method = parts.next().unwrap_or_default().to_owned();
    let target = parts.next().unwrap_or_default().to_owned();
    if method.is_empty() || target.is_empty() {
        return Ok(None);
    }
    let mut headers = Vec::new();
    loop {
        let mut header = String::new();
        if reader.read_line(&mut header)? == 0 {
            break;
        }
        let header = header.trim_end();
        if header.is_empty() {
            break;
        }
        if let Some((name, value)) = header.split_once(':') {
            headers.push((name.trim().to_owned(), value.trim().to_owned()));
        }
    }
    let length = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .unwrap_or(0);
    if length > MAX_BODY {
        return Ok(None);
    }
    let mut body = vec![0_u8; length];
    if length > 0 {
        reader.read_exact(&mut body)?;
    }
    let (path, query) = split_target(&target);
    Ok(Some(Request {
        method,
        path,
        query,
        headers,
        body,
    }))
}

/// Splits `/v1/sessions?kernel=pi&cwd=/a%20b` into path + decoded query pairs.
fn split_target(target: &str) -> (String, Vec<(String, String)>) {
    let (path, raw_query) = target.split_once('?').unwrap_or((target, ""));
    let query = raw_query
        .split('&')
        .filter(|pair| !pair.is_empty())
        .map(|pair| {
            let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
            (percent_decode(key), percent_decode(value))
        })
        .collect();
    (path.to_owned(), query)
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            b'%' if i + 2 < bytes.len() => {
                let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).unwrap_or("");
                if let Ok(byte) = u8::from_str_radix(hex, 16) {
                    out.push(byte);
                    i += 3;
                } else {
                    out.push(b'%');
                    i += 1;
                }
            }
            b'+' => {
                out.push(b' ');
                i += 1;
            }
            byte => {
                out.push(byte);
                i += 1;
            }
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Routes one request; returns the HTTP status and the JSON body.
fn route(request: &Request, state: &ServerState) -> (u16, serde_json::Value) {
    match (request.method.as_str(), request.path.as_str()) {
        ("POST", "/v1/pair") => handle_pair(request, state),
        ("GET", "/v1/health") => {
            if authorized(request, state) {
                handle_health(state)
            } else {
                unauthorized()
            }
        }
        ("GET", "/v1/sessions") => {
            if authorized(request, state) {
                handle_sessions(request, state)
            } else {
                unauthorized()
            }
        }
        ("GET", "/v1/files") => {
            if authorized(request, state) {
                handle_list_dir(request, state)
            } else {
                unauthorized()
            }
        }
        ("GET", "/v1/file") => {
            if authorized(request, state) {
                handle_read_file(request, state)
            } else {
                unauthorized()
            }
        }
        ("GET", "/v1/blob") => {
            if authorized(request, state) {
                handle_read_blob(request, state)
            } else {
                unauthorized()
            }
        }
        ("POST", "/v1/blob") => {
            if authorized(request, state) {
                handle_write_blob(request, state)
            } else {
                unauthorized()
            }
        }
        ("POST", "/v1/file") => {
            if authorized(request, state) {
                handle_write_file(request, state)
            } else {
                unauthorized()
            }
        }
        ("POST", "/v1/prompt") => {
            if authorized(request, state) {
                handle_prompt(request, state)
            } else {
                unauthorized()
            }
        }
        _ => (
            404,
            serde_json::json!({ "error": format!("no route for {} {}", request.method, request.path) }),
        ),
    }
}

fn unauthorized() -> (u16, serde_json::Value) {
    (
        401,
        serde_json::json!({ "error": "missing or invalid pairing token" }),
    )
}

/// Constant-time-ish bearer check (length-independent early exit only on
/// differing bytes; the token never leaves this process in logs).
fn authorized(request: &Request, state: &ServerState) -> bool {
    let Some(header) = request.header("authorization") else {
        return false;
    };
    let Some(token) = header
        .strip_prefix("Bearer ")
        .or_else(|| header.strip_prefix("bearer "))
    else {
        return false;
    };
    same_secret(token.trim(), &state.token)
}

fn same_secret(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    a.iter().zip(b).fold(0_u8, |acc, (x, y)| acc | (x ^ y)) == 0
}

fn handle_pair(request: &Request, state: &ServerState) -> (u16, serde_json::Value) {
    let Ok(body) = request.json() else {
        return (400, serde_json::json!({ "error": "invalid JSON body" }));
    };
    let token = body
        .get("token")
        .and_then(|v| v.as_str())
        .unwrap_or_default();
    if !same_secret(token.trim(), &state.token) {
        return unauthorized();
    }
    let name = body
        .get("name")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_owned();
    if name.is_empty() {
        return (
            400,
            serde_json::json!({ "error": "client name is required" }),
        );
    }
    tracing::info!(client = %name, "remote pairing accepted");
    (
        200,
        serde_json::json!({ "host_id": state.host_id, "name": name }),
    )
}

fn handle_health(state: &ServerState) -> (u16, serde_json::Value) {
    let kernels: Vec<String> = state.host.kernels().into_iter().map(|id| id.0).collect();
    (
        200,
        serde_json::json!({
            "ok": true,
            "version": state.version,
            "platform": format!("{}/{}", std::env::consts::OS, std::env::consts::ARCH),
            "kernels": kernels,
        }),
    )
}

fn handle_sessions(request: &Request, state: &ServerState) -> (u16, serde_json::Value) {
    let kernel = request.query("kernel").unwrap_or_default();
    if kernel.is_empty() {
        return (400, serde_json::json!({ "error": "kernel is required" }));
    }
    let requested = request.query("cwd").filter(|cwd| !cwd.is_empty());
    if requested.is_none() && !state.roots.is_empty() {
        // With a restricted allowlist the server cannot vouch for the
        // process's own working directory, so the client must say which one.
        return (
            400,
            serde_json::json!({ "error": "cwd is required when allowed roots are configured" }),
        );
    }
    let cwd = match requested {
        Some(cwd) => match resolve_path(cwd, &state.roots, true) {
            Ok(path) => path,
            Err(reply) => return reply,
        },
        None => std::env::current_dir().unwrap_or_else(|_| PathBuf::from(".")),
    };
    match state.host.sessions(&KernelId::new(kernel), &cwd) {
        Ok(sessions) => {
            let list: Vec<serde_json::Value> = sessions
                .iter()
                .map(|s| {
                    serde_json::json!({
                        "id": s.id,
                        "title": s.title,
                        "started_at": s.started_at,
                    })
                })
                .collect();
            (200, serde_json::json!({ "sessions": list }))
        }
        Err(e) => (500, serde_json::json!({ "error": e.to_string() })),
    }
}

/// Canonicalizes a request path and checks it against the allowlist.
/// `must_exist` = false is used for writes: the parent directory must exist
/// and be inside the roots, the file itself may be new.
fn resolve_path(
    raw: &str,
    roots: &[PathBuf],
    must_exist: bool,
) -> std::result::Result<PathBuf, (u16, serde_json::Value)> {
    let path = PathBuf::from(raw);
    let canonical = if must_exist {
        std::fs::canonicalize(&path).map_err(|e| {
            (
                400,
                serde_json::json!({ "error": format!("invalid path: {e}") }),
            )
        })?
    } else {
        let parent = path
            .parent()
            .filter(|parent| !parent.as_os_str().is_empty())
            .unwrap_or_else(|| Path::new("."));
        let Some(name) = path.file_name() else {
            return Err((400, serde_json::json!({ "error": "invalid path" })));
        };
        let canonical_parent = std::fs::canonicalize(parent).map_err(|e| {
            (
                400,
                serde_json::json!({ "error": format!("invalid path: {e}") }),
            )
        })?;
        canonical_parent.join(name)
    };
    if !ah_domain::path_allowed(roots, &canonical) {
        return Err((
            403,
            serde_json::json!({ "error": format!("path outside the allowed roots: {raw}") }),
        ));
    }
    Ok(canonical)
}

/// `GET /v1/files?path=<dir>`: directory listing on this machine.
fn handle_list_dir(request: &Request, state: &ServerState) -> (u16, serde_json::Value) {
    let Some(dir) = request.query("path").filter(|path| !path.is_empty()) else {
        return (400, serde_json::json!({ "error": "path is required" }));
    };
    let resolved = match resolve_path(dir, &state.roots, true) {
        Ok(path) => path,
        Err(reply) => return reply,
    };
    match state.host.list_dir(&resolved) {
        Ok(entries) => {
            let list: Vec<serde_json::Value> = entries
                .iter()
                .map(|entry| {
                    let size = std::fs::metadata(&entry.path).map_or(0, |meta| meta.len());
                    serde_json::json!({
                        "name": entry.name,
                        "path": entry.path.to_string_lossy(),
                        "is_dir": entry.is_dir,
                        "size": size,
                    })
                })
                .collect();
            (200, serde_json::json!({ "entries": list }))
        }
        Err(e) => (500, serde_json::json!({ "error": e.to_string() })),
    }
}

/// `GET /v1/file?path=<file>`: read a UTF-8 text file on this machine.
fn handle_read_file(request: &Request, state: &ServerState) -> (u16, serde_json::Value) {
    let Some(path) = request.query("path").filter(|path| !path.is_empty()) else {
        return (400, serde_json::json!({ "error": "path is required" }));
    };
    let resolved = match resolve_path(path, &state.roots, true) {
        Ok(path) => path,
        Err(reply) => return reply,
    };
    match state.host.read_text(&resolved) {
        Ok(text) => (
            200,
            serde_json::json!({ "path": path, "text": text, "size": text.len() }),
        ),
        Err(e) => (500, serde_json::json!({ "error": e.to_string() })),
    }
}

/// `POST /v1/file`: write a UTF-8 text file on this machine (atomic).
fn handle_write_file(request: &Request, state: &ServerState) -> (u16, serde_json::Value) {
    let Ok(body) = request.json() else {
        return (400, serde_json::json!({ "error": "invalid JSON body" }));
    };
    let path = body
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim();
    let Some(text) = body.get("text").and_then(|v| v.as_str()) else {
        return (400, serde_json::json!({ "error": "text is required" }));
    };
    if path.is_empty() {
        return (400, serde_json::json!({ "error": "path is required" }));
    }
    let resolved = match resolve_path(path, &state.roots, false) {
        Ok(path) => path,
        Err(reply) => return reply,
    };
    tracing::info!(%path, bytes = text.len(), "remote file write");
    match state.host.write_text(&resolved, text) {
        Ok(size) => (200, serde_json::json!({ "ok": true, "size": size })),
        Err(e) => (500, serde_json::json!({ "error": e.to_string() })),
    }
}

/// `GET /v1/blob?path=<file>`: download raw bytes (base64 in JSON).
fn handle_read_blob(request: &Request, state: &ServerState) -> (u16, serde_json::Value) {
    let Some(path) = request.query("path").filter(|path| !path.is_empty()) else {
        return (400, serde_json::json!({ "error": "path is required" }));
    };
    let resolved = match resolve_path(path, &state.roots, true) {
        Ok(path) => path,
        Err(reply) => return reply,
    };
    match state.host.read_bytes(&resolved, BLOB_LIMIT) {
        Ok(bytes) => (
            200,
            serde_json::json!({
                "path": path,
                "size": bytes.len(),
                "data": base64::engine::general_purpose::STANDARD.encode(&bytes),
            }),
        ),
        Err(e) => (500, serde_json::json!({ "error": e.to_string() })),
    }
}

/// `POST /v1/blob`: upload raw bytes (base64 in JSON, written atomically).
fn handle_write_blob(request: &Request, state: &ServerState) -> (u16, serde_json::Value) {
    let Ok(body) = request.json() else {
        return (400, serde_json::json!({ "error": "invalid JSON body" }));
    };
    let path = body
        .get("path")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim();
    let Some(data) = body.get("data").and_then(|v| v.as_str()) else {
        return (400, serde_json::json!({ "error": "data is required" }));
    };
    if path.is_empty() {
        return (400, serde_json::json!({ "error": "path is required" }));
    }
    let resolved = match resolve_path(path, &state.roots, false) {
        Ok(path) => path,
        Err(reply) => return reply,
    };
    let Ok(bytes) = base64::engine::general_purpose::STANDARD.decode(data) else {
        return (
            400,
            serde_json::json!({ "error": "data is not valid base64" }),
        );
    };
    if u64::try_from(bytes.len()).unwrap_or(u64::MAX) > BLOB_LIMIT {
        return (
            413,
            serde_json::json!({ "error": format!("file exceeds the {BLOB_LIMIT} byte limit") }),
        );
    }
    tracing::info!(%path, bytes = bytes.len(), "remote binary write");
    match state.host.write_bytes(&resolved, &bytes) {
        Ok(size) => (200, serde_json::json!({ "ok": true, "size": size })),
        Err(e) => (500, serde_json::json!({ "error": e.to_string() })),
    }
}

/// Whether the client asked for an NDJSON stream (`"stream": true` in the
/// body or `?stream=1` in the query).
fn wants_stream(request: &Request) -> bool {
    if request
        .query("stream")
        .is_some_and(|v| v == "1" || v == "true")
    {
        return true;
    }
    request
        .json()
        .ok()
        .and_then(|body| body.get("stream").and_then(serde_json::Value::as_bool))
        .unwrap_or(false)
}

/// Streaming variant of [`handle_prompt`]: writes one JSON object per line
/// (`{"delta": …}` while the kernel talks, then a final `{"done": true, …}`
/// or `{"error": …}`) and closes the connection.
fn handle_prompt_stream(
    mut stream: TcpStream,
    request: &Request,
    state: &ServerState,
) -> std::io::Result<()> {
    let (kernel, path, prompt) = match parse_prompt(request, &state.roots) {
        Ok(parts) => parts,
        Err((status, body)) => return write_response(stream, status, &body),
    };
    tracing::info!(%kernel, cwd = %path.display(), "remote streaming prompt received");
    stream.write_all(
        b"HTTP/1.1 200 OK\r\nContent-Type: application/x-ndjson\r\nConnection: close\r\n\r\n",
    )?;
    let out = std::sync::Mutex::new(stream.try_clone()?);
    let write_line = |value: &serde_json::Value| -> std::io::Result<()> {
        let mut guard = out
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        guard.write_all(value.to_string().as_bytes())?;
        guard.write_all(b"\n")?;
        guard.flush()
    };
    let on_delta = |delta: &str| {
        let _ = write_line(&serde_json::json!({ "delta": delta }));
    };
    let result = state.host.prompt_stream(
        &KernelId::new(&kernel),
        &path,
        &prompt,
        PROMPT_TIMEOUT,
        &on_delta,
    );
    match result {
        Ok((session_id, output)) => {
            let _ = write_line(&serde_json::json!({
                "done": true,
                "session_id": session_id.unwrap_or_default(),
                "output": output,
            }));
        }
        Err(e) => {
            let _ = write_line(&serde_json::json!({ "error": e.to_string() }));
        }
    }
    Ok(())
}

/// Parses and validates a `/v1/prompt` body into `(kernel, cwd, prompt)`.
fn parse_prompt(
    request: &Request,
    roots: &[PathBuf],
) -> std::result::Result<(String, PathBuf, String), (u16, serde_json::Value)> {
    let Ok(body) = request.json() else {
        return Err((400, serde_json::json!({ "error": "invalid JSON body" })));
    };
    let kernel = body
        .get("kernel")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_owned();
    let prompt = body
        .get("prompt")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .to_owned();
    let cwd = body
        .get("cwd")
        .and_then(|v| v.as_str())
        .unwrap_or_default()
        .trim()
        .to_owned();
    if kernel.is_empty() || prompt.trim().is_empty() || cwd.is_empty() {
        return Err((
            400,
            serde_json::json!({ "error": "kernel, cwd and prompt are required" }),
        ));
    }
    let path = PathBuf::from(&cwd);
    if !path.is_dir() {
        return Err((
            400,
            serde_json::json!({ "error": format!("cwd is not a directory: {cwd}") }),
        ));
    }
    // The allowed roots also bound where a kernel session may be started.
    let path = resolve_path(&cwd, roots, true)?;
    Ok((kernel, path, prompt))
}

fn handle_prompt(request: &Request, state: &ServerState) -> (u16, serde_json::Value) {
    let (kernel, path, prompt) = match parse_prompt(request, &state.roots) {
        Ok(parts) => parts,
        Err((status, body)) => return (status, body),
    };
    tracing::info!(%kernel, cwd = %path.display(), "remote prompt received");
    match state
        .host
        .prompt(&KernelId::new(kernel), &path, &prompt, PROMPT_TIMEOUT)
    {
        Ok((session_id, output)) => (
            200,
            serde_json::json!({
                "session_id": session_id.unwrap_or_default(),
                "output": output,
            }),
        ),
        Err(e) => (500, serde_json::json!({ "error": e.to_string() })),
    }
}

fn write_response(
    mut stream: TcpStream,
    status: u16,
    body: &serde_json::Value,
) -> std::io::Result<()> {
    let reason = match status {
        400 => "Bad Request",
        401 => "Unauthorized",
        404 => "Not Found",
        500 => "Internal Server Error",
        _ => "OK",
    };
    let payload = body.to_string();
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        payload.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(payload.as_bytes())?;
    stream.flush()
}

/// Stable id of this machine (used as the remote host id).
fn machine_id() -> String {
    let raw = std::env::var("COMPUTERNAME")
        .or_else(|_| std::env::var("HOSTNAME"))
        .ok()
        .or_else(|| {
            std::fs::read_to_string("/etc/hostname")
                .ok()
                .map(|s| s.trim().to_owned())
        })
        .unwrap_or_else(|| "remote-host".to_owned());
    let mut id = String::new();
    for ch in raw.trim().chars() {
        if ch.is_ascii_alphanumeric() {
            id.push(ch.to_ascii_lowercase());
        } else if !id.ends_with('-') {
            id.push('-');
        }
        if id.len() >= 32 {
            break;
        }
    }
    let id = id.trim_matches('-').to_owned();
    if is_valid_host_id(&id) {
        id
    } else {
        "remote-host".to_owned()
    }
}

/// Generates a fresh pairing token (32 hex chars from the OS randomness we
/// have without a dependency: time + process id + address entropy + a
/// process-wide counter, so two tokens never collide).
#[must_use]
pub fn generate_token() -> String {
    use std::fmt::Write as _;
    static COUNTER: AtomicU64 = AtomicU64::new(1);
    let mut seed = String::new();
    let _ = write!(seed, "{}", std::process::id());
    let _ = write!(
        seed,
        "{}",
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos())
    );
    let local = Box::new(0_u8);
    let _ = write!(seed, "{:p}", &*local);
    let _ = write!(seed, "{}", COUNTER.fetch_add(1, Ordering::SeqCst));
    // FNV-1a, twice with different offsets, expanded to 32 hex chars.
    let mut out = String::with_capacity(32);
    for round in 0_u64..2 {
        let mut hash = 0xcbf2_9ce4_8422_2325_u64 ^ round.wrapping_mul(0x9e37_79b9_7f4a_7c15);
        for byte in seed.as_bytes() {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
        let _ = write!(out, "{hash:016x}");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn target_parsing_decodes_query() {
        let (path, query) = split_target("/v1/sessions?kernel=pi&cwd=%2Ftmp%2Fa%20b");
        assert_eq!(path, "/v1/sessions");
        assert_eq!(
            query,
            vec![
                ("kernel".to_owned(), "pi".to_owned()),
                ("cwd".to_owned(), "/tmp/a b".to_owned()),
            ]
        );
    }

    #[test]
    fn secrets_compare_exactly() {
        assert!(same_secret("abcdef0123456789", "abcdef0123456789"));
        assert!(!same_secret("abcdef0123456789", "abcdef0123456788"));
        assert!(!same_secret("short", "abcdef0123456789"));
    }

    #[test]
    fn generated_tokens_are_long_and_distinct() {
        let a = generate_token();
        let b = generate_token();
        assert_eq!(a.len(), 32);
        assert!(a.chars().all(|c| c.is_ascii_hexdigit()));
        assert_ne!(a, b);
    }

    #[test]
    fn machine_id_is_host_safe() {
        assert!(is_valid_host_id(&machine_id()));
    }

    #[test]
    fn resolve_path_enforces_the_allowlist() {
        let base = std::env::temp_dir().join(format!("ah-roots-{}", std::process::id()));
        let inside = base.join("inside");
        let outside = base.join("outside");
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(&inside).expect("inside");
        std::fs::create_dir_all(&outside).expect("outside");
        std::fs::write(inside.join("a.txt"), "x").expect("file");
        let root = std::fs::canonicalize(&inside).expect("canonical root");
        let roots = vec![root.clone()];

        // Inside the root: allowed (existing and new files).
        assert!(resolve_path(root.join("a.txt").to_str().unwrap_or(""), &roots, true).is_ok());
        assert!(resolve_path(root.join("new.txt").to_str().unwrap_or(""), &roots, false).is_ok());
        // Outside the root: refused with 403.
        let err = resolve_path(
            std::fs::canonicalize(&outside)
                .unwrap()
                .to_str()
                .unwrap_or(""),
            &roots,
            true,
        )
        .unwrap_err();
        assert_eq!(err.0, 403);
        // A ".." detour is canonicalized before the check.
        let sneaky = format!("{}/../outside", root.display());
        assert_eq!(resolve_path(&sneaky, &roots, true).unwrap_err().0, 403);
        // An empty allowlist means unrestricted.
        assert!(resolve_path(&sneaky, &[], true).is_ok());
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn short_tokens_are_rejected_before_binding() {
        struct Empty;
        impl RemoteKernelHost for Empty {
            fn kernels(&self) -> Vec<KernelId> {
                Vec::new()
            }
            fn sessions(
                &self,
                _kernel: &KernelId,
                _cwd: &std::path::Path,
            ) -> Result<Vec<ah_domain::SessionSummary>> {
                Ok(Vec::new())
            }
            fn prompt(
                &self,
                _kernel: &KernelId,
                _cwd: &std::path::Path,
                _prompt: &str,
                _timeout: Duration,
            ) -> Result<(Option<String>, String)> {
                Ok((None, String::new()))
            }
        }
        let config = ServerConfig::new("short").with_bind("127.0.0.1:0");
        assert!(start(&config, Arc::new(Empty)).is_err());
    }
}
