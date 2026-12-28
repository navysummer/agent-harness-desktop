//! Session logs of the generic CLIs that keep JSONL transcripts.
//!
//! Only the kernels whose on-disk format is known are read here (Claude Code,
//! Codex); the others return nothing, which keeps the session panel empty
//! instead of inventing history.

use std::path::{Path, PathBuf};

use ah_domain::{RunRecord, RunStatus, SessionSummary, TranscriptEntry};
use serde_json::Value;

const TITLE_MAX_CHARS: usize = 80;

/// Which CLI's session log format to read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionFormat {
    ClaudeCode,
    Codex,
    /// `StepCode` (`Pi`-derived): `<agent>/sessions/--<encoded cwd>--/*.jsonl`
    /// with a `session` header and `message` entries.
    StepCode,
    /// Gemini CLI: `~/.gemini/tmp/<project id>/chats/session-*.jsonl`, a
    /// patch-based JSONL log (`id`/`$patch`/`$rewindTo` records).
    Gemini,
    /// Kimi Code: `~/.kimi-code/sessions/<session>/wire.jsonl` plus
    /// `state.json` (best effort: only the fields the CLI documents).
    Kimi,
    /// `OpenCode`: the SQLite store `opencode.db` (`session_v2` +
    /// `session_message` + `session_part`), read through the `sqlite3` CLI so
    /// the app keeps no C dependency. A session is identified by
    /// `<db path>#<session id>`.
    OpenCode,
}

/// Session format of `id`, when the app knows how to read it.
#[must_use]
pub fn session_format(id: &str) -> Option<SessionFormat> {
    match id {
        "claude-code" => Some(SessionFormat::ClaudeCode),
        "codex" => Some(SessionFormat::Codex),
        "stepcode" => Some(SessionFormat::StepCode),
        "gemini-cli" => Some(SessionFormat::Gemini),
        "kimi-code" => Some(SessionFormat::Kimi),
        "opencode" => Some(SessionFormat::OpenCode),
        _ => None,
    }
}

/// Persisted sessions of `format` for `cwd`, newest first.
#[must_use]
pub fn list_sessions(format: SessionFormat, home: &Path, cwd: &Path) -> Vec<SessionSummary> {
    if format == SessionFormat::OpenCode {
        return opencode_sessions(home, cwd);
    }
    let mut sessions: Vec<SessionSummary> = session_files(format, home, cwd)
        .iter()
        .filter_map(|path| summarize(format, path, cwd))
        .collect();
    sessions.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    sessions
}

/// Messages of one persisted session, oldest first.
#[must_use]
pub fn transcript(format: SessionFormat, path: &Path) -> Vec<TranscriptEntry> {
    if format == SessionFormat::OpenCode {
        return opencode_transcript(path);
    }
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    if format == SessionFormat::Gemini {
        return gemini_transcript(&text);
    }
    if format == SessionFormat::Kimi {
        return kimi_transcript(&text);
    }
    let mut entries = Vec::new();
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match format {
            SessionFormat::ClaudeCode => claude_entries(&value, &mut entries),
            SessionFormat::Codex => codex_entries(&value, &mut entries),
            SessionFormat::StepCode => stepcode_entries(&value, &mut entries),
            SessionFormat::Gemini | SessionFormat::Kimi | SessionFormat::OpenCode => {}
        }
    }
    entries
}

/// Runs reconstructed from the session logs of `format` for `cwd`
/// (one run per user message), newest first.
#[must_use]
pub fn runs(format: SessionFormat, kernel: &str, home: &Path, cwd: &Path) -> Vec<RunRecord> {
    let mut runs = Vec::new();
    for path in session_files(format, home, cwd) {
        let entries = transcript(format, &path);
        let file = path.to_string_lossy().into_owned();
        let mut current: Option<RunRecord> = None;
        for entry in entries {
            match entry.role.as_str() {
                "user" => {
                    if let Some(run) = current.take() {
                        runs.push(run);
                    }
                    let started_at = std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(0));
                    current = Some(RunRecord {
                        id: started_at,
                        started_at,
                        finished_at: None,
                        kernel: kernel.to_owned(),
                        cwd: cwd.to_string_lossy().into_owned(),
                        model: None,
                        session_file: Some(file.clone()),
                        status: RunStatus::Running,
                        message: None,
                        trace: vec![truncate(&entry.text)],
                        cost_usd: None,
                        tool_spans: Vec::new(),
                        artifacts: Vec::new(),
                    });
                }
                "assistant" => {
                    if let Some(run) = current.as_mut() {
                        run.trace.push(truncate(&entry.text));
                        run.status = RunStatus::Ok;
                        run.finished_at = run.started_at.into();
                    }
                }
                "tool" => {
                    if let Some(run) = current.as_mut() {
                        run.trace.push(entry.text.clone());
                    }
                }
                _ => {}
            }
        }
        if let Some(run) = current {
            runs.push(run);
        }
    }
    runs.sort_by_key(|run| std::cmp::Reverse(run.started_at));
    runs
}

/// Session files of `format` that may belong to `cwd`.
fn session_files(format: SessionFormat, home: &Path, cwd: &Path) -> Vec<PathBuf> {
    match format {
        SessionFormat::ClaudeCode => {
            let root = home.join(".claude").join("projects");
            let mut files = Vec::new();
            // Claude Code encodes the project path into the directory name;
            // try the common encodings and read everything that matches.
            let slug = cwd.to_string_lossy().replace(['/', '\\'], "-");
            let mut dirs = vec![root.join(&slug)];
            let prefixed = root.join(format!("-{}", slug.trim_start_matches('-')));
            if prefixed != dirs[0] {
                dirs.push(prefixed);
            }
            for dir in dirs {
                collect_jsonl(&dir, &mut files);
            }
            if files.is_empty() {
                // Fall back to every project dir: the file's own `cwd` field
                // decides whether it belongs to this directory.
                let mut all = Vec::new();
                collect_jsonl(&root, &mut all);
                return all;
            }
            files
        }
        SessionFormat::Codex => {
            let root = home.join(".codex").join("sessions");
            let mut files = Vec::new();
            collect_jsonl(&root, &mut files);
            files
        }
        SessionFormat::Gemini => {
            let chats = gemini_chats_dir(home, cwd);
            let mut files = Vec::new();
            collect_jsonl(&chats, &mut files);
            files
        }
        SessionFormat::OpenCode => Vec::new(),
        SessionFormat::Kimi => {
            let root = home.join(".kimi-code").join("sessions");
            let Ok(entries) = std::fs::read_dir(&root) else {
                return Vec::new();
            };
            entries
                .flatten()
                .map(|entry| entry.path().join("wire.jsonl"))
                .filter(|path| path.is_file())
                .collect()
        }
        SessionFormat::StepCode => {
            let root = home.join(".stepcode").join("sessions");
            let encoded = cwd
                .to_string_lossy()
                .trim_start_matches(['/', '\\'])
                .replace(['/', '\\', ':'], "-");
            let dir = root.join(format!("--{encoded}--"));
            let mut files = Vec::new();
            collect_jsonl(&dir, &mut files);
            if files.is_empty() {
                collect_jsonl(&root, &mut files);
            }
            files
        }
    }
}

/// Collects `*.jsonl` files below `dir` (recursively).
fn collect_jsonl(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_jsonl(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "jsonl") {
            out.push(path);
        }
    }
}

/// Summary of one session file; `None` when it belongs to another cwd or is
/// unreadable.
fn summarize(format: SessionFormat, path: &Path, cwd: &Path) -> Option<SessionSummary> {
    let text = std::fs::read_to_string(path).ok()?;
    let wanted = cwd.to_string_lossy();
    if format == SessionFormat::Kimi {
        return kimi_summary(path, &text, &wanted);
    }
    let mut id = String::new();
    let mut started_at = String::new();
    let mut title = String::new();
    let mut matched = false;
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        let file_cwd = value
            .get("cwd")
            .and_then(Value::as_str)
            .or_else(|| value.pointer("/payload/cwd").and_then(Value::as_str));
        if let Some(file_cwd) = file_cwd {
            matched = file_cwd == wanted;
            if !matched {
                return None;
            }
        }
        if id.is_empty() {
            let found = value
                .get("sessionId")
                .and_then(Value::as_str)
                .or_else(|| value.pointer("/payload/id").and_then(Value::as_str))
                .or_else(|| value.get("id").and_then(Value::as_str))
                .unwrap_or_default();
            found.clone_into(&mut id);
        }
        if started_at.is_empty() {
            let found = value
                .get("timestamp")
                .and_then(Value::as_str)
                .or_else(|| value.pointer("/payload/timestamp").and_then(Value::as_str))
                .unwrap_or_default();
            found.clone_into(&mut started_at);
        }
        if title.is_empty() && is_user_message(format, &value) {
            title = truncate(&message_text(format, &value));
        }
        if matched && !title.is_empty() && !id.is_empty() {
            break;
        }
    }
    if !matched && !id.is_empty() {
        // Files without a `cwd` field (older Claude Code logs) still count.
        matched = true;
    }
    if !matched {
        return None;
    }
    if id.is_empty() {
        id = path
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
    }
    Some(SessionSummary {
        id,
        file: path.to_path_buf(),
        started_at,
        title,
    })
}

/// Whether a record is a user message.
fn is_user_message(format: SessionFormat, value: &Value) -> bool {
    match format {
        SessionFormat::ClaudeCode => value.get("type").and_then(Value::as_str) == Some("user"),
        SessionFormat::Codex => {
            value.get("type").and_then(Value::as_str) == Some("response_item")
                && value.pointer("/payload/type").and_then(Value::as_str) == Some("message")
                && value.pointer("/payload/role").and_then(Value::as_str) == Some("user")
        }
        SessionFormat::StepCode => {
            value.get("type").and_then(Value::as_str) == Some("message")
                && value.pointer("/message/role").and_then(Value::as_str) == Some("user")
        }
        SessionFormat::Gemini => {
            value.get("type").and_then(Value::as_str) == Some("user")
                && value.get("id").and_then(Value::as_str).is_some()
        }
        SessionFormat::Kimi => value.get("type").and_then(Value::as_str) == Some("user_message"),
        SessionFormat::OpenCode => false,
    }
}

/// Text of a message record.
fn message_text(format: SessionFormat, value: &Value) -> String {
    let content = match format {
        SessionFormat::ClaudeCode | SessionFormat::StepCode => value.pointer("/message/content"),
        SessionFormat::Codex => value.pointer("/payload/content"),
        SessionFormat::Gemini => value.get("content"),
        SessionFormat::Kimi => value.get("text").or_else(|| value.get("message")),
        SessionFormat::OpenCode => None,
    };
    content.map_or_else(String::new, content_text)
}

/// Joins the text blocks of a content value (string or array).
fn content_text(content: &Value) -> String {
    match content {
        Value::String(text) => text.clone(),
        Value::Array(blocks) => blocks
            .iter()
            .filter_map(|block| block.get("text").and_then(Value::as_str).map(str::to_owned))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// Appends the transcript entries of one Claude Code record.
fn claude_entries(value: &Value, entries: &mut Vec<TranscriptEntry>) {
    match value.get("type").and_then(Value::as_str) {
        Some("user") => {
            let text = message_text(SessionFormat::ClaudeCode, value);
            if !text.trim().is_empty() {
                entries.push(TranscriptEntry {
                    role: "user".into(),
                    text,
                });
            }
        }
        Some("assistant") => {
            let text = message_text(SessionFormat::ClaudeCode, value);
            if !text.trim().is_empty() {
                entries.push(TranscriptEntry {
                    role: "assistant".into(),
                    text,
                });
            }
            if let Some(blocks) = value.pointer("/message/content").and_then(Value::as_array) {
                for block in blocks {
                    if block.get("type").and_then(Value::as_str) == Some("tool_use")
                        && let Some(name) = block.get("name").and_then(Value::as_str)
                    {
                        entries.push(TranscriptEntry {
                            role: "tool".into(),
                            text: format!("🔧 {name}"),
                        });
                    }
                }
            }
        }
        _ => {}
    }
}

/// Appends the transcript entries of one Codex record.
fn codex_entries(value: &Value, entries: &mut Vec<TranscriptEntry>) {
    let Some(payload) = value.get("payload") else {
        return;
    };
    match payload.get("type").and_then(Value::as_str) {
        Some("message") => {
            let role = match payload.get("role").and_then(Value::as_str) {
                Some("user") => "user",
                Some("assistant") => "assistant",
                _ => return,
            };
            let text = content_text(payload.get("content").unwrap_or(&Value::Null));
            if !text.trim().is_empty() {
                entries.push(TranscriptEntry {
                    role: role.into(),
                    text,
                });
            }
        }
        Some("function_call") => {
            if let Some(name) = payload.get("name").and_then(Value::as_str) {
                entries.push(TranscriptEntry {
                    role: "tool".into(),
                    text: format!("🔧 {name}"),
                });
            }
        }
        _ => {}
    }
}

/// Appends the transcript entries of one `StepCode` record (`Pi`-derived
/// session log: `message` records with `role` + `content`).
fn stepcode_entries(value: &Value, entries: &mut Vec<TranscriptEntry>) {
    if value.get("type").and_then(Value::as_str) != Some("message") {
        return;
    }
    let Some(message) = value.get("message") else {
        return;
    };
    let role = message
        .get("role")
        .and_then(Value::as_str)
        .unwrap_or_default();
    match role {
        "user" | "assistant" => {
            let text = message_text(SessionFormat::StepCode, value);
            if !text.trim().is_empty() {
                entries.push(TranscriptEntry {
                    role: role.into(),
                    text,
                });
            }
            if role == "assistant"
                && let Some(blocks) = message.get("content").and_then(Value::as_array)
            {
                for block in blocks {
                    if block.get("type").and_then(Value::as_str) == Some("toolCall")
                        && let Some(name) = block.get("name").and_then(Value::as_str)
                    {
                        entries.push(TranscriptEntry {
                            role: "tool".into(),
                            text: format!("🔧 {name}"),
                        });
                    }
                }
            }
        }
        "toolResult" => {
            let text = message_text(SessionFormat::StepCode, value);
            if !text.trim().is_empty() {
                entries.push(TranscriptEntry {
                    role: "tool".into(),
                    text,
                });
            }
        }
        _ => {}
    }
}

/// Directory holding one project's Gemini CLI chats:
/// `~/.gemini/tmp/<project id>/chats`, where the id comes from
/// `~/.gemini/projects.json`.
fn gemini_chats_dir(home: &Path, cwd: &Path) -> PathBuf {
    let root = home.join(".gemini").join("tmp");
    let Some(projects) = std::fs::read_to_string(home.join(".gemini").join("projects.json"))
        .ok()
        .and_then(|text| serde_json::from_str::<Value>(&text).ok())
    else {
        return root;
    };
    let wanted = cwd.to_string_lossy();
    let id = projects
        .get("projects")
        .and_then(Value::as_object)
        .and_then(|projects| {
            projects
                .iter()
                .find(|(path, _)| *path == wanted.as_ref())
                .and_then(|(_, id)| id.as_str())
        });
    match id {
        Some(id) => root.join(id).join("chats"),
        None => root,
    }
}

/// One Gemini message while the patch log is being replayed.
struct GeminiMessage {
    id: String,
    role: String,
    content: Value,
}

/// Replays Gemini's patch-based JSONL log and returns the transcript.
fn gemini_transcript(text: &str) -> Vec<TranscriptEntry> {
    let mut messages: Vec<GeminiMessage> = Vec::new();
    for line in text.lines() {
        let Ok(record) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        if let Some(rewind) = record.get("$rewindTo").and_then(Value::as_str) {
            // Drop everything from the rewound message onwards (or all of it
            // when the id is unknown, matching Gemini's own replay).
            match messages.iter().position(|message| message.id == rewind) {
                Some(index) => messages.truncate(index),
                None => messages.clear(),
            }
            continue;
        }
        if let Some(patch) = record.get("$patch") {
            apply_gemini_patch(&mut messages, patch);
            continue;
        }
        if record.get("$set").is_some() {
            continue; // metadata
        }
        let Some(id) = record.get("id").and_then(Value::as_str) else {
            continue;
        };
        let role = match record.get("type").and_then(Value::as_str) {
            Some("user") => "user",
            Some("gemini") => "assistant",
            _ => continue,
        };
        messages.push(GeminiMessage {
            id: id.to_owned(),
            role: role.to_owned(),
            content: record.get("content").cloned().unwrap_or(Value::Null),
        });
    }
    let mut entries = Vec::new();
    for message in messages {
        let text = content_text(&message.content);
        if !text.trim().is_empty() {
            entries.push(TranscriptEntry {
                role: message.role,
                text,
            });
        }
    }
    entries
}

/// Applies one `$patch` record (single update, `updates`, `removeIds`).
fn apply_gemini_patch(messages: &mut Vec<GeminiMessage>, patch: &Value) {
    if let Some(updates) = patch.get("updates").and_then(Value::as_array) {
        for update in updates {
            apply_gemini_update(messages, update);
        }
    } else {
        apply_gemini_update(messages, patch);
    }
    if let Some(remove_ids) = patch.get("removeIds").and_then(Value::as_array) {
        for id in remove_ids.iter().filter_map(Value::as_str) {
            messages.retain(|message| message.id != id);
        }
    }
}

/// Applies one content update of a Gemini message.
fn apply_gemini_update(messages: &mut [GeminiMessage], update: &Value) {
    let Some(id) = update.get("id").and_then(Value::as_str) else {
        return;
    };
    if let Some(message) = messages.iter_mut().find(|message| message.id == id)
        && let Some(content) = update.get("content")
        && !content.is_null()
    {
        message.content = content.clone();
    }
}

/// Summary of one Kimi Code session: `state.json` next to `wire.jsonl`
/// carries the cwd, the wire log the first user message.
fn kimi_summary(path: &Path, text: &str, wanted: &str) -> Option<SessionSummary> {
    let dir = path.parent()?;
    let state = std::fs::read_to_string(dir.join("state.json"))
        .ok()
        .and_then(|raw| serde_json::from_str::<Value>(&raw).ok());
    let file_cwd = state
        .as_ref()
        .and_then(|state| state.get("cwd").or_else(|| state.get("workspaceRoot")))
        .and_then(Value::as_str);
    if let Some(file_cwd) = file_cwd
        && file_cwd != wanted
    {
        return None;
    }
    let title = text
        .lines()
        .filter_map(|line| serde_json::from_str::<Value>(line).ok())
        .find(|value| is_user_message(SessionFormat::Kimi, value))
        .map_or_else(String::new, |value| {
            truncate(&message_text(SessionFormat::Kimi, &value))
        });
    let started_at = state
        .as_ref()
        .and_then(|state| state.get("startedAt").or_else(|| state.get("createdAt")))
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned();
    Some(SessionSummary {
        id: dir
            .file_name()
            .map_or_else(String::new, |name| name.to_string_lossy().into_owned()),
        file: path.to_path_buf(),
        started_at,
        title,
    })
}

/// Replays one Kimi Code `wire.jsonl` into transcript entries (best effort:
/// `user_message` records and completed `AssistantMessage` items).
fn kimi_transcript(text: &str) -> Vec<TranscriptEntry> {
    let mut entries = Vec::new();
    for line in text.lines() {
        let Ok(record) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        match record.get("type").and_then(Value::as_str) {
            Some("user_message") => {
                let body = record
                    .get("text")
                    .or_else(|| record.get("message"))
                    .and_then(Value::as_str)
                    .unwrap_or_default();
                if !body.trim().is_empty() {
                    entries.push(TranscriptEntry {
                        role: "user".into(),
                        text: body.trim().to_owned(),
                    });
                }
            }
            Some("item_completed") => {
                let Some(item) = record.get("item") else {
                    continue;
                };
                if item.get("type").and_then(Value::as_str) == Some("AssistantMessage") {
                    let body = content_text(item.get("content").unwrap_or(&Value::Null));
                    if !body.trim().is_empty() {
                        entries.push(TranscriptEntry {
                            role: "assistant".into(),
                            text: body.trim().to_owned(),
                        });
                    }
                }
            }
            _ => {}
        }
    }
    entries
}

/// The `OpenCode` SQLite store (XDG data dir; macOS keeps the same layout).
fn opencode_db(home: &Path) -> Option<PathBuf> {
    [
        home.join(".local/share/opencode/opencode.db"),
        home.join("Library/Application Support/opencode/opencode.db"),
    ]
    .into_iter()
    .find(|path| path.is_file())
}

/// Runs a query through the `sqlite3` CLI and parses its `-json` output.
/// `None` when the CLI is missing or the query fails.
fn opencode_query(db: &Path, sql: &str) -> Option<Vec<Value>> {
    let output = std::process::Command::new("sqlite3")
        .arg("-json")
        .arg(db)
        .arg(sql)
        .output()
        .ok()?;
    if !output.status.success() {
        return None;
    }
    let text = String::from_utf8_lossy(&output.stdout);
    if text.trim().is_empty() {
        return Some(Vec::new());
    }
    serde_json::from_str(&text).ok()
}

/// Quotes a string for a SQL literal.
fn sql_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "''"))
}

/// Persisted `OpenCode` sessions for `cwd`, newest first.
fn opencode_sessions(home: &Path, cwd: &Path) -> Vec<SessionSummary> {
    let Some(db) = opencode_db(home) else {
        return Vec::new();
    };
    let sql = format!(
        "SELECT id, title, time_created FROM session_v2 WHERE directory = {} ORDER BY time_created DESC",
        sql_quote(&cwd.to_string_lossy())
    );
    let Some(rows) = opencode_query(&db, &sql) else {
        return Vec::new();
    };
    rows.iter()
        .filter_map(|row| {
            let id = row.get("id").and_then(Value::as_str)?.to_owned();
            Some(SessionSummary {
                file: PathBuf::from(format!("{}#{id}", db.display())),
                id,
                started_at: row
                    .get("time_created")
                    .and_then(Value::as_i64)
                    .map_or_else(String::new, |ms| ms.to_string()),
                title: row
                    .get("title")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .to_owned(),
            })
        })
        .collect()
}

/// Replays one `OpenCode` session (`<db>#<session id>`) into transcript entries.
fn opencode_transcript(path: &Path) -> Vec<TranscriptEntry> {
    let raw = path.to_string_lossy();
    let Some((db, session_id)) = raw.split_once('#') else {
        return Vec::new();
    };
    let sql = format!(
        "SELECT m.type AS role, p.type AS part, p.data AS data \
         FROM session_message m JOIN session_part p ON p.message_id = m.id \
         WHERE m.session_id = {} ORDER BY m.seq, p.ordinal",
        sql_quote(session_id)
    );
    let Some(rows) = opencode_query(Path::new(db), &sql) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for row in rows {
        let role = row.get("role").and_then(Value::as_str).unwrap_or_default();
        let part = row.get("part").and_then(Value::as_str).unwrap_or_default();
        let data: Value = row
            .get("data")
            .and_then(Value::as_str)
            .and_then(|raw| serde_json::from_str(raw).ok())
            .unwrap_or(Value::Null);
        match part {
            "text" => {
                let text = data.get("text").and_then(Value::as_str).unwrap_or_default();
                if text.trim().is_empty() {
                    continue;
                }
                entries.push(TranscriptEntry {
                    role: if role == "user" { "user" } else { "assistant" }.into(),
                    text: text.trim().to_owned(),
                });
            }
            "tool" => {
                if let Some(name) = data.get("name").and_then(Value::as_str) {
                    entries.push(TranscriptEntry {
                        role: "tool".into(),
                        text: format!("🔧 {name}"),
                    });
                }
            }
            _ => {} // reasoning and other parts stay out of the view
        }
    }
    entries
}

/// Shortens a title to `TITLE_MAX_CHARS`.
fn truncate(text: &str) -> String {
    let first = text
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or("");
    let trimmed = first.trim();
    if trimmed.chars().count() <= TITLE_MAX_CHARS {
        trimmed.to_owned()
    } else {
        let mut out: String = trimmed.chars().take(TITLE_MAX_CHARS).collect();
        out.push('…');
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ah-sessions-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        dir
    }

    #[test]
    fn claude_code_sessions_are_listed_and_parsed() {
        let home = temp("claude");
        let cwd = Path::new("/work/project");
        let dir = home.join(".claude/projects/-work-project");
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("sess-1.jsonl");
        let lines = [
            serde_json::json!({"type":"user","sessionId":"sess-1","cwd":"/work/project","timestamp":"2026-12-01T10:00:00Z","message":{"role":"user","content":"修复登录"}}),
            serde_json::json!({"type":"assistant","sessionId":"sess-1","cwd":"/work/project","timestamp":"2026-12-01T10:00:05Z","message":{"role":"assistant","content":[{"type":"text","text":"好的"},{"type":"tool_use","name":"Bash"}]}}),
        ];
        std::fs::write(
            &file,
            lines
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .expect("write");

        let sessions = list_sessions(SessionFormat::ClaudeCode, &home, cwd);
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, "sess-1");
        assert_eq!(sessions[0].title, "修复登录");
        assert_eq!(sessions[0].started_at, "2026-12-01T10:00:00Z");

        let entries = transcript(SessionFormat::ClaudeCode, &file);
        let roles: Vec<&str> = entries.iter().map(|e| e.role.as_str()).collect();
        assert_eq!(roles, vec!["user", "assistant", "tool"]);
        assert_eq!(entries[1].text, "好的");
        assert_eq!(entries[2].text, "🔧 Bash");

        let runs = runs(SessionFormat::ClaudeCode, "claude-code", &home, cwd);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].status, RunStatus::Ok);
        assert_eq!(runs[0].trace.len(), 3);
        // Another cwd sees nothing.
        assert_eq!(
            list_sessions(SessionFormat::ClaudeCode, &home, Path::new("/other")).len(),
            0
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn codex_sessions_are_listed_and_parsed() {
        let home = temp("codex");
        let cwd = Path::new("/work/project");
        let dir = home.join(".codex/sessions/2026/12/01");
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("rollout-1.jsonl");
        let lines = [
            serde_json::json!({"timestamp":"2026-12-01T10:00:00Z","type":"session_meta","payload":{"id":"roll-1","cwd":"/work/project","timestamp":"2026-12-01T10:00:00Z"}}),
            serde_json::json!({"timestamp":"2026-12-01T10:00:01Z","type":"response_item","payload":{"type":"message","role":"user","content":[{"type":"input_text","text":"加个测试"}]}}),
            serde_json::json!({"timestamp":"2026-12-01T10:00:02Z","type":"response_item","payload":{"type":"message","role":"assistant","content":[{"type":"output_text","text":"已加"}]}}),
        ];
        std::fs::write(
            &file,
            lines
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .expect("write");

        let sessions = list_sessions(SessionFormat::Codex, &home, cwd);
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, "roll-1");
        assert_eq!(sessions[0].title, "加个测试");
        let entries = transcript(SessionFormat::Codex, &file);
        let roles: Vec<&str> = entries.iter().map(|e| e.role.as_str()).collect();
        assert_eq!(roles, vec!["user", "assistant"]);
        assert_eq!(entries[0].text, "加个测试");
        let runs = runs(SessionFormat::Codex, "codex", &home, cwd);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].status, RunStatus::Ok);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn stepcode_sessions_are_listed_and_parsed() {
        let home = temp("stepcode");
        let cwd = Path::new("/work/project");
        let dir = home.join(".stepcode/sessions/--work-project--");
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("2026-12-28_abc.jsonl");
        let lines = [
            serde_json::json!({"type":"session","version":1,"id":"sc-1","timestamp":"2026-12-28T10:00:00Z","cwd":"/work/project"}),
            serde_json::json!({"type":"message","message":{"role":"user","content":"实现登录"}}),
            serde_json::json!({"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"好的"},{"type":"toolCall","name":"edit"}]}}),
        ];
        std::fs::write(
            &file,
            lines
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .expect("write");
        let sessions = list_sessions(SessionFormat::StepCode, &home, cwd);
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, "sc-1");
        assert_eq!(sessions[0].title, "实现登录");
        let entries = transcript(SessionFormat::StepCode, &file);
        let roles: Vec<&str> = entries.iter().map(|e| e.role.as_str()).collect();
        assert_eq!(roles, vec!["user", "assistant", "tool"]);
        assert_eq!(entries[2].text, "🔧 edit");
        let runs = runs(SessionFormat::StepCode, "stepcode", &home, cwd);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].status, RunStatus::Ok);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn gemini_sessions_replay_the_patch_log() {
        let home = temp("gemini");
        let cwd = Path::new("/work/project");
        std::fs::create_dir_all(home.join(".gemini")).expect("dir");
        std::fs::write(
            home.join(".gemini/projects.json"),
            r#"{"projects":{"/work/project":"proj-id"}}"#,
        )
        .expect("seed");
        let dir = home.join(".gemini/tmp/proj-id/chats");
        std::fs::create_dir_all(&dir).expect("dir");
        let file = dir.join("session-2026-12-28-abc.jsonl");
        let lines = [
            serde_json::json!({"sessionId":"g-1","projectHash":"proj-id"}),
            serde_json::json!({"id":"m1","type":"user","content":[{"text":"修一下登录"}]}),
            serde_json::json!({"id":"m2","type":"gemini","content":[{"text":"好的"}]}),
            serde_json::json!({"$patch":{"id":"m2","content":[{"text":"好的，已修复"}]}}),
            serde_json::json!({"id":"m3","type":"gemini","content":[{"text":"临时"}]}),
            serde_json::json!({"$rewindTo":"m3"}),
        ];
        std::fs::write(
            &file,
            lines
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .expect("write");

        let sessions = list_sessions(SessionFormat::Gemini, &home, cwd);
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, "g-1");
        assert_eq!(sessions[0].title, "修一下登录");
        let entries = transcript(SessionFormat::Gemini, &file);
        let roles: Vec<&str> = entries.iter().map(|e| e.role.as_str()).collect();
        assert_eq!(roles, vec!["user", "assistant"]);
        assert_eq!(
            entries[1].text, "好的，已修复",
            "the patch replaced the content"
        );
        assert_eq!(entries.len(), 2, "the rewound message is gone");
        let runs = runs(SessionFormat::Gemini, "gemini-cli", &home, cwd);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].status, RunStatus::Ok);
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn kimi_code_sessions_are_read_best_effort() {
        let home = temp("kimi");
        let cwd = Path::new("/work/project");
        let dir = home.join(".kimi-code/sessions/k-1");
        std::fs::create_dir_all(&dir).expect("dir");
        std::fs::write(
            dir.join("state.json"),
            r#"{"cwd":"/work/project","startedAt":"2026-12-28T10:00:00Z"}"#,
        )
        .expect("seed");
        let lines = [
            serde_json::json!({"type":"user_message","text":"看看仓库"}),
            serde_json::json!({"type":"item_completed","item":{"type":"AssistantMessage","content":[{"type":"text","text":"看过了"}]}}),
        ];
        std::fs::write(
            dir.join("wire.jsonl"),
            lines
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("\n"),
        )
        .expect("write");

        let sessions = list_sessions(SessionFormat::Kimi, &home, cwd);
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, "k-1");
        assert_eq!(sessions[0].title, "看看仓库");
        let entries = transcript(SessionFormat::Kimi, &dir.join("wire.jsonl"));
        let roles: Vec<&str> = entries.iter().map(|e| e.role.as_str()).collect();
        assert_eq!(roles, vec!["user", "assistant"]);
        assert_eq!(entries[1].text, "看过了");
        // Another cwd sees nothing (state.json cwd mismatch).
        assert_eq!(
            list_sessions(SessionFormat::Kimi, &home, Path::new("/other")).len(),
            0
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn opencode_sessions_are_read_through_the_sqlite_cli() {
        // The reader shells out to `sqlite3`; skip where it is not installed.
        if std::process::Command::new("sqlite3")
            .arg("--version")
            .output()
            .is_err()
        {
            return;
        }
        let home = temp("opencode");
        let dir = home.join(".local/share/opencode");
        std::fs::create_dir_all(&dir).expect("dir");
        let db = dir.join("opencode.db");
        let sql = format!(
            "CREATE TABLE session_v2 (id text PRIMARY KEY, directory text, title text, time_created integer);\
             CREATE TABLE session_message (id text PRIMARY KEY, session_id text, type text, seq integer, data text);\
             CREATE TABLE session_part (message_id text, session_id text, ordinal integer, type text, data text, PRIMARY KEY(message_id, ordinal));\
             INSERT INTO session_v2 VALUES ('ses_1', {}, '修登录', 1700000000000);\
             INSERT INTO session_message VALUES ('m1', 'ses_1', 'user', 1, '{{}}');\
             INSERT INTO session_message VALUES ('m2', 'ses_1', 'assistant', 2, '{{}}');\
             INSERT INTO session_part VALUES ('m1', 'ses_1', 0, 'text', '{{\"type\":\"text\",\"text\":\"修登录\"}}');\
             INSERT INTO session_part VALUES ('m2', 'ses_1', 0, 'reasoning', '{{\"type\":\"reasoning\",\"text\":\"思考\"}}');\
             INSERT INTO session_part VALUES ('m2', 'ses_1', 1, 'text', '{{\"type\":\"text\",\"text\":\"好了\"}}');\
             INSERT INTO session_part VALUES ('m2', 'ses_1', 2, 'tool', '{{\"type\":\"tool\",\"name\":\"shell\"}}');",
            sql_quote("/work/project")
        );
        let status = std::process::Command::new("sqlite3")
            .arg(&db)
            .arg(&sql)
            .status()
            .expect("sqlite3");
        assert!(status.success(), "seed db");

        let sessions = list_sessions(SessionFormat::OpenCode, &home, Path::new("/work/project"));
        assert_eq!(sessions.len(), 1);
        assert_eq!(sessions[0].id, "ses_1");
        assert_eq!(sessions[0].title, "修登录");
        let entries = transcript(SessionFormat::OpenCode, &sessions[0].file);
        let roles: Vec<&str> = entries.iter().map(|e| e.role.as_str()).collect();
        assert_eq!(roles, vec!["user", "assistant", "tool"]);
        assert_eq!(entries[0].text, "修登录");
        assert_eq!(entries[1].text, "好了");
        assert_eq!(entries[2].text, "🔧 shell");
        // Another cwd sees nothing.
        assert_eq!(
            list_sessions(SessionFormat::OpenCode, &home, Path::new("/other")).len(),
            0
        );
        let _ = std::fs::remove_dir_all(&home);
    }

    #[test]
    fn unknown_formats_are_not_read() {
        assert!(session_format("minimax-code").is_none());
        assert_eq!(
            session_format("claude-code"),
            Some(SessionFormat::ClaudeCode)
        );
        assert_eq!(session_format("codex"), Some(SessionFormat::Codex));
    }
}
