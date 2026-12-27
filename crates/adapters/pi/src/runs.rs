//! Runs reconstructed from pi's own session logs (ADR-0008).
//!
//! pi persists every session as JSONL under
//! `~/.pi/agent/sessions/<encoded-cwd>/<timestamp>_<id>.jsonl`. Rebuilding
//! runs from that file (instead of only from the app's own journal) means a
//! session started in a plain terminal still shows up in the console.
//!
//! Rules, matching pi-harness' `runs-from-session`:
//!   * one run per user message;
//!   * usage/cost accumulate over the assistant messages of that turn;
//!   * `toolCall` content blocks become spans, `toolResult` messages give
//!     them a duration and an outcome;
//!   * `write`/`edit` calls produce artifacts.
//!
//! Parsing is cached by file mtime so the 5 s console refresher stays cheap.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ah_domain::{Artifact, FileChangeKind, RunRecord, RunStatus, ToolSpan};
use serde_json::Value;

/// Per-file parse cache (`path -> (mtime, cwd, runs)`).
#[derive(Default)]
pub struct RunsCache {
    inner: std::sync::Mutex<HashMap<PathBuf, CachedSession>>,
}

struct CachedSession {
    modified: Option<SystemTime>,
    cwd: String,
    runs: Vec<RunRecord>,
}

impl RunsCache {
    /// Cached entry for `path`, if the file has not changed since parsing.
    fn get(&self, path: &Path, modified: Option<SystemTime>) -> Option<(String, Vec<RunRecord>)> {
        let cache = self.inner.lock().ok()?;
        let cached = cache.get(path)?;
        (cached.modified == modified).then(|| (cached.cwd.clone(), cached.runs.clone()))
    }

    fn put(&self, path: &Path, modified: Option<SystemTime>, cwd: String, runs: Vec<RunRecord>) {
        if let Ok(mut cache) = self.inner.lock() {
            cache.insert(
                path.to_path_buf(),
                CachedSession {
                    modified,
                    cwd,
                    runs,
                },
            );
        }
    }

    /// Drops entries for files that no longer exist.
    fn retain(&self, seen: &[PathBuf]) {
        if let Ok(mut cache) = self.inner.lock() {
            cache.retain(|path, _| seen.contains(path));
        }
    }
}

/// Runs of every pi session file belonging to `cwd`, newest first.
#[must_use]
pub fn cached_runs_for_cwd(agent_dir: &Path, cwd: &Path, cache: &RunsCache) -> Vec<RunRecord> {
    let target = cwd.to_string_lossy();
    let mut seen: Vec<PathBuf> = Vec::new();
    let mut runs: Vec<RunRecord> = Vec::new();
    for path in session_files(agent_dir) {
        let modified = std::fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .ok();
        if let Some((session_cwd, cached)) = cache.get(&path, modified) {
            seen.push(path);
            if session_cwd == target {
                runs.extend(cached);
            }
            continue;
        }
        let Some((session_cwd, parsed)) = parse_session(&path) else {
            continue;
        };
        cache.put(&path, modified, session_cwd.clone(), parsed.clone());
        seen.push(path);
        if session_cwd == target {
            runs.extend(parsed);
        }
    }
    cache.retain(&seen);
    runs.sort_by_key(|run| std::cmp::Reverse(run.started_at));
    runs
}

/// Runs of one session file, oldest first (empty for unreadable files).
#[must_use]
pub fn runs_from_session(path: &Path) -> Vec<RunRecord> {
    parse_session(path).map_or_else(Vec::new, |(_, mut runs)| {
        runs.sort_by_key(|run| run.started_at);
        runs
    })
}

/// Every `*.jsonl` file under `<agent_dir>/sessions/<encoded-cwd>/`.
fn session_files(agent_dir: &Path) -> Vec<PathBuf> {
    let root = agent_dir.join("sessions");
    let Ok(dirs) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let mut files = Vec::new();
    for dir in dirs.flatten() {
        let Ok(entries) = std::fs::read_dir(dir.path()) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|ext| ext == "jsonl") {
                files.push(path);
            }
        }
    }
    files
}

/// Parses one session file into `(cwd, runs)`; `None` when the file has no
/// session header or no user turn.
fn parse_session(path: &Path) -> Option<(String, Vec<RunRecord>)> {
    let text = std::fs::read_to_string(path).ok()?;
    let mut parser = SessionParser::new(path);
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<Value>(line) else {
            continue;
        };
        parser.push(&value);
    }
    let (cwd, runs) = parser.finish();
    if runs.is_empty() {
        return None;
    }
    Some((cwd, runs))
}

/// Incremental builder for one session file.
struct SessionParser<'a> {
    path: &'a Path,
    cwd: String,
    session_id: String,
    model: String,
    runs: Vec<RunRecord>,
    active: Option<ActiveRun>,
}

impl<'a> SessionParser<'a> {
    fn new(path: &'a Path) -> Self {
        let session_id = path
            .file_stem()
            .map_or_else(String::new, |stem| stem.to_string_lossy().into_owned());
        Self {
            path,
            cwd: String::new(),
            session_id,
            model: String::new(),
            runs: Vec::new(),
            active: None,
        }
    }

    fn push(&mut self, value: &Value) {
        match value.get("type").and_then(Value::as_str) {
            Some("session") => {
                self.cwd = string_field(value, "cwd");
                if let Some(id) = value.get("id").and_then(Value::as_str) {
                    id.clone_into(&mut self.session_id);
                }
            }
            Some("model_change") => {
                let provider = string_field(value, "provider");
                let model_id = string_field(value, "modelId");
                self.model = match (provider.is_empty(), model_id.is_empty()) {
                    (false, false) => format!("{provider}/{model_id}"),
                    (_, true) => String::new(),
                    (true, false) => model_id,
                };
            }
            Some("message") => {
                if let Some(message) = value.get("message") {
                    self.push_message(message, value);
                }
            }
            _ => {}
        }
    }

    fn push_message(&mut self, message: &Value, record: &Value) {
        let timestamp = message_millis(record, message).unwrap_or_default();
        match message.get("role").and_then(Value::as_str) {
            Some("user") => self.start_turn(timestamp, message),
            Some("assistant") => self.apply_assistant(timestamp, message),
            Some("toolResult") => self.apply_tool_result(timestamp, message),
            _ => {}
        }
    }

    /// A user message opens a new run (one run per turn).
    fn start_turn(&mut self, timestamp: u64, message: &Value) {
        self.close_active();
        self.active = Some(ActiveRun {
            started_at: timestamp,
            finished_at: timestamp,
            status: RunStatus::Running,
            message: None,
            cost_usd: 0.0,
            tool_spans: Vec::new(),
            artifacts: Vec::new(),
            open: HashMap::new(),
            args: HashMap::new(),
            prompt: content_text(message.get("content")),
            reply: String::new(),
            model: self.model.clone(),
        });
    }

    /// Assistant messages carry the reply text, the tool calls and the usage.
    fn apply_assistant(&mut self, timestamp: u64, message: &Value) {
        let Some(active) = self.active.as_mut() else {
            return;
        };
        active.finished_at = timestamp.max(active.finished_at);
        if let Some(usage) = message.get("usage") {
            active.cost_usd += usage
                .get("cost")
                .and_then(|cost| cost.get("total"))
                .and_then(Value::as_f64)
                .unwrap_or(0.0);
        }
        match message.get("stopReason").and_then(Value::as_str) {
            Some("error") => {
                active.status = RunStatus::Failed;
                active.message = message
                    .get("errorMessage")
                    .and_then(Value::as_str)
                    .map(str::to_owned);
            }
            Some("aborted") => active.status = RunStatus::Interrupted,
            _ => {
                if active.status == RunStatus::Running && active.finished_at > 0 {
                    active.status = RunStatus::Ok;
                }
            }
        }
        let Some(blocks) = message.get("content").and_then(Value::as_array) else {
            return;
        };
        for block in blocks {
            match block.get("type").and_then(Value::as_str) {
                Some("text") => {
                    if let Some(text) = block.get("text").and_then(Value::as_str) {
                        active.reply.push_str(text);
                    }
                }
                Some("toolCall") => {
                    let id = block
                        .get("id")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let name = block
                        .get("name")
                        .and_then(Value::as_str)
                        .unwrap_or_default()
                        .to_owned();
                    let args = block.get("arguments").cloned().unwrap_or(Value::Null);
                    let index = active.tool_spans.len();
                    active.tool_spans.push(ToolSpan {
                        name: name.clone(),
                        start_offset_ms: timestamp.saturating_sub(active.started_at),
                        duration_ms: 0,
                        ok: true,
                    });
                    active.open.insert(id.clone(), index);
                    active.args.insert(id, (name, args));
                }
                _ => {}
            }
        }
    }

    /// Tool results close their span and record the files a write touched.
    fn apply_tool_result(&mut self, timestamp: u64, message: &Value) {
        let Some(active) = self.active.as_mut() else {
            return;
        };
        active.finished_at = timestamp.max(active.finished_at);
        let id = message
            .get("toolCallId")
            .and_then(Value::as_str)
            .unwrap_or_default();
        let is_error = message
            .get("isError")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let duration = message
            .get("durationMs")
            .and_then(Value::as_u64)
            .unwrap_or_default();
        if let Some(index) = active.open.remove(id)
            && let Some(span) = active.tool_spans.get_mut(index)
        {
            span.duration_ms = duration;
            span.ok = !is_error;
        }
        if !is_error
            && let Some((name, args)) = active.args.get(id)
            && let Some(kind) = artifact_kind(name)
            && let Some(path) = artifact_path(args)
        {
            active.artifacts.push(Artifact::Entry { path, kind });
        }
    }

    fn close_active(&mut self) {
        if let Some(active) = self.active.take() {
            self.runs
                .push(active.finish(&self.cwd, &self.session_id, self.path));
        }
    }

    fn finish(mut self) -> (String, Vec<RunRecord>) {
        self.close_active();
        (self.cwd, self.runs)
    }
}

/// One turn under construction.
struct ActiveRun {
    started_at: u64,
    finished_at: u64,
    status: RunStatus,
    message: Option<String>,
    cost_usd: f64,
    tool_spans: Vec<ToolSpan>,
    artifacts: Vec<Artifact>,
    /// tool call id → index into `tool_spans`.
    open: HashMap<String, usize>,
    /// tool call id → (tool name, raw arguments).
    args: HashMap<String, (String, Value)>,
    prompt: String,
    reply: String,
    model: String,
}

impl ActiveRun {
    fn finish(self, cwd: &str, session_id: &str, path: &Path) -> RunRecord {
        let mut trace = vec![format!("用户：{}", excerpt(&self.prompt, 400))];
        if !self.reply.trim().is_empty() {
            trace.push(format!("助手：{}", excerpt(&self.reply, 400)));
        }
        if !session_id.is_empty() {
            trace.push(format!("会话：{session_id}"));
        }
        RunRecord {
            id: self.started_at,
            started_at: self.started_at,
            finished_at: (self.finished_at > self.started_at).then_some(self.finished_at),
            kernel: "pi".to_owned(),
            cwd: cwd.to_owned(),
            model: (!self.model.is_empty()).then(|| self.model.clone()),
            session_file: Some(path.display().to_string()),
            status: self.status,
            message: self.message,
            trace,
            cost_usd: (self.cost_usd > 0.0).then_some(self.cost_usd),
            tool_spans: self.tool_spans,
            artifacts: self.artifacts,
        }
    }
}

/// Change kind for the tools that write files; `None` for read-only tools.
fn artifact_kind(tool_name: &str) -> Option<FileChangeKind> {
    match tool_name {
        "write" | "create" => Some(FileChangeKind::Created),
        "edit" | "multiedit" | "apply_patch" => Some(FileChangeKind::Modified),
        "delete" | "remove" => Some(FileChangeKind::Deleted),
        _ => None,
    }
}

/// File path a write tool targeted (`path`, `filePath`, `file_path`).
fn artifact_path(args: &Value) -> Option<String> {
    ["path", "filePath", "file_path"]
        .iter()
        .find_map(|key| args.get(*key).and_then(Value::as_str))
        .map(str::to_owned)
}

fn string_field(value: &Value, key: &str) -> String {
    value
        .get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_owned()
}

/// Flattens a message's content (plain string or text blocks) into text.
fn content_text(content: Option<&Value>) -> String {
    match content {
        Some(Value::String(text)) => text.clone(),
        Some(Value::Array(blocks)) => blocks
            .iter()
            .filter_map(|block| block.get("text").and_then(Value::as_str))
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

/// First `limit` characters with whitespace collapsed and an ellipsis.
fn excerpt(text: &str, limit: usize) -> String {
    let collapsed = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if collapsed.chars().count() > limit {
        let cut: String = collapsed.chars().take(limit).collect();
        format!("{cut}…")
    } else {
        collapsed
    }
}

/// Millisecond timestamp of a record: the message's own numeric stamp wins,
/// the record's ISO string is the fallback.
fn message_millis(record: &Value, message: &Value) -> Option<u64> {
    message
        .get("timestamp")
        .and_then(Value::as_u64)
        .or_else(|| record.get("timestamp").and_then(timestamp_value))
}

fn timestamp_value(value: &Value) -> Option<u64> {
    match value {
        Value::Number(number) => number.as_u64(),
        Value::String(text) => parse_iso_ms(text),
        _ => None,
    }
}

/// `2026-12-27T10:40:29.910Z` (and `±HH:MM` offsets) to epoch milliseconds.
fn parse_iso_ms(text: &str) -> Option<u64> {
    let (date, rest) = text.trim().split_once('T')?;
    let mut parts = date.split('-');
    let year: i64 = parts.next()?.parse().ok()?;
    let month: u32 = parts.next()?.parse().ok()?;
    let day: u32 = parts.next()?.parse().ok()?;

    let (clock, offset_minutes) = match rest.strip_suffix('Z') {
        Some(clock) => (clock, 0i64),
        None => match rest.find(['+', '-']) {
            Some(index) => {
                let sign = if rest.as_bytes().get(index) == Some(&b'-') {
                    -1
                } else {
                    1
                };
                (
                    rest.get(..index)?,
                    sign * parse_offset_minutes(rest.get(index + 1..)?)?,
                )
            }
            None => (rest, 0),
        },
    };
    let (hms, fraction) = clock.split_once('.').unwrap_or((clock, ""));
    let mut clock_parts = hms.split(':');
    let hour: i64 = clock_parts.next()?.parse().ok()?;
    let minute: i64 = clock_parts.next()?.parse().ok()?;
    let second: i64 = clock_parts.next().unwrap_or("0").parse().ok()?;
    let millis = fraction_millis(fraction);

    let days = days_from_civil(year, month, day);
    let seconds = days * 86_400 + hour * 3_600 + minute * 60 + second - offset_minutes * 60;
    let seconds = u64::try_from(seconds).ok()?;
    Some(seconds.saturating_mul(1_000).saturating_add(millis))
}

/// `MM` or `MM:SS` offset → minutes east of UTC.
fn parse_offset_minutes(text: &str) -> Option<i64> {
    let (hours, minutes) = text.split_once(':').unwrap_or((text, "0"));
    let hours: i64 = hours.parse().ok()?;
    let minutes: i64 = minutes.parse().ok()?;
    Some(hours * 60 + minutes)
}

fn fraction_millis(fraction: &str) -> u64 {
    let digits: String = fraction
        .chars()
        .filter(char::is_ascii_digit)
        .take(3)
        .collect();
    let value: u64 = digits.parse().unwrap_or(0);
    match digits.len() {
        0 => 0,
        1 => value * 100,
        2 => value * 10,
        _ => value,
    }
}

/// Days since the Unix epoch for a civil date (Howard Hinnant's algorithm).
fn days_from_civil(year: i64, month: u32, day: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let year_of_era = year - era * 400;
    let month = i64::from(month);
    let day = i64::from(day);
    let day_of_year = (153 * (if month > 2 { month - 3 } else { month + 9 }) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn session_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ah-runs-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("mkdir");
        dir
    }

    fn session_file(agent_dir: &Path, cwd: &str, lines: &[&str]) -> PathBuf {
        let dir = agent_dir.join("sessions").join("encoded");
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("2026-12-27T10-40-29-910Z_abc.jsonl");
        let mut body = format!(
            "{{\"type\":\"session\",\"version\":3,\"id\":\"abc\",\"timestamp\":\"2026-12-27T10:40:29.910Z\",\"cwd\":\"{cwd}\"}}\n"
        );
        for line in lines {
            body.push_str(line);
            body.push('\n');
        }
        std::fs::write(&path, body).expect("write session");
        path
    }

    #[test]
    fn iso_timestamps_parse() {
        let millis = parse_iso_ms("2026-12-27T10:40:29.910Z").expect("parse");
        // 2026-12-27T10:40:29.910Z
        assert_eq!(millis, 1_798_368_029_910);
        assert_eq!(parse_iso_ms("1970-01-01T00:00:00.000Z"), Some(0));
        assert_eq!(
            parse_iso_ms("2026-12-27T10:40:29.910+08:00"),
            Some(1_798_368_029_910 - 8 * 3_600_000)
        );
        assert_eq!(parse_iso_ms("not a date"), None);
    }

    #[test]
    fn builds_one_run_per_user_turn() {
        let agent = session_dir("turns");
        let cwd = agent.join("proj").display().to_string();
        let path = session_file(
            &agent,
            &cwd,
            &[
                r#"{"type":"model_change","provider":"sensenova","modelId":"flash","timestamp":"2026-12-27T10:40:30.000Z"}"#,
                r#"{"type":"message","timestamp":"2026-12-27T10:40:31.000Z","message":{"role":"user","content":[{"type":"text","text":"列一下文件"}],"timestamp":1798368031000}}"#,
                r#"{"type":"message","timestamp":"2026-12-27T10:40:32.000Z","message":{"role":"assistant","content":[{"type":"text","text":"先看看目录。"},{"type":"toolCall","id":"c1","name":"bash","arguments":{"command":"ls"}}],"usage":{"cost":{"total":0.002}},"stopReason":"toolUse","timestamp":1798368032000}}"#,
                r#"{"type":"message","timestamp":"2026-12-27T10:40:33.000Z","message":{"role":"toolResult","toolCallId":"c1","toolName":"bash","content":[{"type":"text","text":"a.rs"}],"isError":false,"durationMs":420,"timestamp":1798368033000}}"#,
                r#"{"type":"message","timestamp":"2026-12-27T10:40:34.000Z","message":{"role":"assistant","content":[{"type":"text","text":"目录里只有 a.rs。"}],"usage":{"cost":{"total":0.003}},"stopReason":"stop","timestamp":1798368034000}}"#,
                r#"{"type":"message","timestamp":"2026-12-27T10:41:00.000Z","message":{"role":"user","content":"再写个测试","timestamp":1798368060000}}"#,
                r#"{"type":"message","timestamp":"2026-12-27T10:41:01.000Z","message":{"role":"assistant","content":[{"type":"toolCall","id":"c2","name":"write","arguments":{"path":"src/a_test.rs"}}],"usage":{"cost":{"total":0.001}},"stopReason":"toolUse","timestamp":1798368061000}}"#,
                r#"{"type":"message","timestamp":"2026-12-27T10:41:02.000Z","message":{"role":"toolResult","toolCallId":"c2","toolName":"write","content":[{"type":"text","text":"ok"}],"isError":false,"durationMs":12,"timestamp":1798368062000}}"#,
                r#"{"type":"message","timestamp":"2026-12-27T10:41:03.000Z","message":{"role":"assistant","content":[{"type":"text","text":"已新增测试。"}],"usage":{"cost":{"total":0.004}},"stopReason":"stop","timestamp":1798368063000}}"#,
            ],
        );

        let runs = runs_from_session(&path);
        assert_eq!(runs.len(), 2);
        let first = &runs[0];
        assert_eq!(first.status, RunStatus::Ok);
        assert_eq!(first.kernel, "pi");
        assert_eq!(first.cwd, cwd);
        assert_eq!(first.model.as_deref(), Some("sensenova/flash"));
        assert!((first.cost_usd.unwrap_or_default() - 0.005).abs() < 1e-9);
        assert_eq!(first.tool_spans.len(), 1);
        assert_eq!(first.tool_spans[0].name, "bash");
        assert_eq!(first.tool_spans[0].start_offset_ms, 1_000);
        assert_eq!(first.tool_spans[0].duration_ms, 420);
        assert!(first.tool_spans[0].ok);
        assert!(first.trace.iter().any(|line| line.contains("列一下文件")));
        assert!(
            first
                .trace
                .iter()
                .any(|line| line.contains("目录里只有 a.rs"))
        );

        let second = &runs[1];
        assert_eq!(second.artifacts.len(), 1);
        assert_eq!(second.artifacts[0].path(), "src/a_test.rs");
        assert_eq!(second.artifacts[0].kind(), FileChangeKind::Created);
        let _ = std::fs::remove_dir_all(&agent);
    }

    #[test]
    fn failed_turns_are_marked_failed() {
        let agent = session_dir("failed");
        let cwd = agent.display().to_string();
        let path = session_file(
            &agent,
            &cwd,
            &[
                r#"{"type":"message","timestamp":"2026-12-27T10:40:31.000Z","message":{"role":"user","content":"hi","timestamp":1798368031000}}"#,
                r#"{"type":"message","timestamp":"2026-12-27T10:40:32.000Z","message":{"role":"assistant","content":[],"stopReason":"error","errorMessage":"429 quota","timestamp":1798368032000}}"#,
            ],
        );
        let runs = runs_from_session(&path);
        assert_eq!(runs.len(), 1);
        assert_eq!(runs[0].status, RunStatus::Failed);
        assert_eq!(runs[0].message.as_deref(), Some("429 quota"));
        let _ = std::fs::remove_dir_all(&agent);
    }

    #[test]
    fn cache_filters_by_cwd_and_reparses_on_change() {
        let agent = session_dir("cache");
        let cwd = agent.join("proj");
        std::fs::create_dir_all(&cwd).expect("mkdir");
        let path = session_file(
            &agent,
            &cwd.display().to_string(),
            &[
                r#"{"type":"message","timestamp":"2026-12-27T10:40:31.000Z","message":{"role":"user","content":"hi","timestamp":1798368031000}}"#,
            ],
        );
        let cache = RunsCache::default();
        assert_eq!(cached_runs_for_cwd(&agent, &cwd, &cache).len(), 1);
        // Same mtime → cached answer.
        assert_eq!(cached_runs_for_cwd(&agent, &cwd, &cache).len(), 1);
        // Another project sees nothing.
        assert_eq!(
            cached_runs_for_cwd(&agent, Path::new("/definitely/not/this"), &cache),
            Vec::new()
        );

        // Rewriting the file invalidates the cached parse.
        let mut body = std::fs::read_to_string(&path).expect("read");
        body.push_str("{\"type\":\"message\",\"timestamp\":\"2026-12-27T10:41:00.000Z\",\"message\":{\"role\":\"user\",\"content\":\"again\",\"timestamp\":1798368060000}}\n");
        std::fs::write(&path, body).expect("rewrite");
        let later = std::fs::metadata(&path)
            .and_then(|meta| meta.modified())
            .expect("mtime");
        // Filesystems with 1 s granularity may need a nudge.
        let _ = filetime_bump(&path, later);
        assert_eq!(cached_runs_for_cwd(&agent, &cwd, &cache).len(), 2);
        let _ = std::fs::remove_dir_all(&agent);
    }

    /// Best-effort mtime bump so the cache invalidation test is deterministic
    /// on filesystems with coarse timestamps.
    fn filetime_bump(path: &Path, _previous: SystemTime) -> std::io::Result<()> {
        let file = std::fs::OpenOptions::new().append(true).open(path)?;
        file.set_modified(SystemTime::now() + std::time::Duration::from_secs(1))
    }

    #[test]
    fn empty_or_foreign_sessions_are_ignored() {
        let agent = session_dir("empty");
        let path = session_file(&agent, &agent.display().to_string(), &[]);
        assert_eq!(runs_from_session(&path), Vec::new());
        assert!(parse_session(&agent.join("missing.jsonl")).is_none());
        let _ = std::fs::remove_dir_all(&agent);
    }

    /// Real-data check: parses whatever pi already persisted on this machine.
    #[test]
    #[ignore = "requires real pi sessions under ~/.pi/agent/sessions"]
    fn real_pi_sessions_parse() {
        let Some(home) = std::env::var_os("HOME").map(PathBuf::from) else {
            return;
        };
        let files = session_files(&home.join(".pi").join("agent"));
        assert!(!files.is_empty(), "no pi session files found");
        let runs: Vec<RunRecord> = files
            .iter()
            .flat_map(|path| runs_from_session(path))
            .collect();
        assert!(!runs.is_empty(), "no runs reconstructed from real sessions");
        assert!(
            runs.iter()
                .all(|run| run.started_at > 0 && !run.cwd.is_empty())
        );
    }

    #[test]
    fn excerpt_collapses_whitespace_and_truncates() {
        assert_eq!(excerpt("a\n b   c", 100), "a b c");
        let long = "x".repeat(500);
        assert_eq!(excerpt(&long, 400).chars().count(), 401);
    }
}
