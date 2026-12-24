//! Pi session storage: `~/.pi/agent/sessions/<encoded-cwd>/*.jsonl`.
//! The first line of each file is a `session` header carrying `cwd`, which
//! we match exactly instead of reverse-engineering the directory encoding.

use std::path::Path;

use ah_domain::SessionSummary;
use serde_json::Value;

const TITLE_MAX_CHARS: usize = 80;

/// Lists persisted sessions for `cwd`, newest first.
#[must_use]
pub fn list_sessions(agent_dir: &Path, cwd: &Path) -> Vec<SessionSummary> {
    let root = agent_dir.join("sessions");
    let Ok(dirs) = std::fs::read_dir(&root) else {
        return Vec::new();
    };
    let cwd_str = cwd.to_string_lossy();
    let mut summaries = Vec::new();
    for dir in dirs.flatten() {
        let Ok(files) = std::fs::read_dir(dir.path()) else {
            continue;
        };
        for file in files.flatten() {
            let path = file.path();
            if path.extension().is_none_or(|e| e != "jsonl") {
                continue;
            }
            if let Some(summary) = summarize(&path, &cwd_str) {
                summaries.push(summary);
            }
        }
    }
    summaries.sort_by(|a, b| b.started_at.cmp(&a.started_at));
    summaries
}

/// Parses header + first user message; `None` when the file belongs to
/// another cwd or is unreadable.
fn summarize(path: &Path, cwd: &str) -> Option<SessionSummary> {
    let content = std::fs::read(path).ok()?;
    let mut id = String::new();
    let mut started_at = String::new();
    let mut title = String::new();
    let mut matched = false;
    for line in content.split(|b| *b == b'\n') {
        let Ok(line) = std::str::from_utf8(line) else {
            continue;
        };
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        match value.get("type").and_then(|v| v.as_str()) {
            Some("session") => {
                let file_cwd = value
                    .get("cwd")
                    .and_then(|v| v.as_str())
                    .unwrap_or_default();
                if file_cwd != cwd {
                    return None;
                }
                matched = true;
                id = value
                    .get("id")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into();
                started_at = value
                    .get("timestamp")
                    .and_then(Value::as_str)
                    .unwrap_or_default()
                    .into();
            }
            Some("message") if title.is_empty() => {
                let message = value.get("message")?;
                if message.get("role").and_then(|v| v.as_str()) != Some("user") {
                    continue;
                }
                title = user_message_text(message);
            }
            _ => {}
        }
        if matched && !title.is_empty() {
            break;
        }
    }
    if !matched {
        return None;
    }
    Some(SessionSummary {
        id,
        file: path.to_path_buf(),
        started_at,
        title: truncate(&title),
    })
}

/// User message content is either a plain string or content blocks.
fn user_message_text(message: &serde_json::Value) -> String {
    match message.get("content") {
        Some(serde_json::Value::String(text)) => text.clone(),
        Some(serde_json::Value::Array(blocks)) => blocks
            .iter()
            .filter_map(|b| b.get("text").and_then(|t| t.as_str()))
            .collect::<Vec<_>>()
            .join(" "),
        _ => String::new(),
    }
}

fn truncate(text: &str) -> String {
    let first_line = text.lines().next().unwrap_or_default().trim();
    if first_line.chars().count() > TITLE_MAX_CHARS {
        let cut: String = first_line.chars().take(TITLE_MAX_CHARS).collect();
        format!("{cut}…")
    } else {
        first_line.to_owned()
    }
}
