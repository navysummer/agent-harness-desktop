//! Pi session storage: `~/.pi/agent/sessions/<encoded-cwd>/*.jsonl`.
//! The first line of each file is a `session` header carrying `cwd`, which
//! we match exactly instead of reverse-engineering the directory encoding.

use std::path::Path;

use ah_domain::{SessionSummary, TranscriptEntry};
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

/// Messages of one persisted session, oldest first (完整历史 view).
///
/// Only the text the user/assistant/tools actually produced is kept: thinking
/// blocks and session metadata are skipped so the view stays readable.
#[must_use]
pub fn transcript(path: &Path) -> Vec<TranscriptEntry> {
    let Ok(text) = std::fs::read_to_string(path) else {
        return Vec::new();
    };
    let mut entries = Vec::new();
    for line in text.lines() {
        let Ok(value) = serde_json::from_str::<serde_json::Value>(line) else {
            continue;
        };
        if value.get("type").and_then(serde_json::Value::as_str) != Some("message") {
            continue;
        }
        let Some(message) = value.get("message") else {
            continue;
        };
        let role = message
            .get("role")
            .and_then(serde_json::Value::as_str)
            .unwrap_or_default();
        match role {
            "user" | "assistant" => {
                let mut parts = Vec::new();
                let body = user_message_text(message);
                if !body.trim().is_empty() {
                    parts.push(body.trim().to_owned());
                }
                if role == "assistant" {
                    for tool in tool_names(message) {
                        parts.push(format!("🔧 {tool}"));
                    }
                }
                if !parts.is_empty() {
                    entries.push(TranscriptEntry {
                        role: role.to_owned(),
                        text: parts.join("\n"),
                    });
                }
            }
            "toolResult" => {
                let body = user_message_text(message);
                if !body.trim().is_empty() {
                    entries.push(TranscriptEntry {
                        role: "tool".to_owned(),
                        text: body.trim().to_owned(),
                    });
                }
            }
            _ => {}
        }
    }
    entries
}

/// Names of the tool calls inside an assistant message.
fn tool_names(message: &serde_json::Value) -> Vec<String> {
    message
        .get("content")
        .and_then(serde_json::Value::as_array)
        .map_or_else(Vec::new, |blocks| {
            blocks
                .iter()
                .filter(|block| {
                    block.get("type").and_then(serde_json::Value::as_str) == Some("toolCall")
                })
                .filter_map(|block| block.get("name").and_then(serde_json::Value::as_str))
                .map(str::to_owned)
                .collect()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn transcript_keeps_user_assistant_and_tool_text() {
        let dir = std::env::temp_dir().join(format!("ah-transcript-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("mkdir");
        let path = dir.join("session.jsonl");
        let body = concat!(
            r#"{"type":"session","version":3,"id":"s","cwd":"/tmp"}"#,
            "\n",
            r#"{"type":"message","message":{"role":"user","content":"列一下文件"}}"#,
            "\n",
            r#"{"type":"message","message":{"role":"assistant","content":[{"type":"thinking","thinking":"hmm"},{"type":"text","text":"先看看目录。"},{"type":"toolCall","id":"c1","name":"bash","arguments":{}}]}}"#,
            "\n",
            r#"{"type":"message","message":{"role":"toolResult","toolCallId":"c1","toolName":"bash","content":[{"type":"text","text":"a.rs"}]}}"#,
            "\n",
            r#"{"type":"message","message":{"role":"assistant","content":[{"type":"text","text":"目录里只有 a.rs。"}]}}"#,
            "\n",
        );
        std::fs::write(&path, body).expect("write");

        let entries = transcript(&path);
        assert_eq!(entries.len(), 4);
        assert_eq!(entries[0].role, "user");
        assert_eq!(entries[0].text, "列一下文件");
        assert_eq!(entries[1].role, "assistant");
        assert!(entries[1].text.contains("先看看目录。"));
        assert!(entries[1].text.contains("🔧 bash"));
        assert!(!entries[1].text.contains("hmm"), "thinking is skipped");
        assert_eq!(entries[2].role, "tool");
        assert_eq!(entries[2].text, "a.rs");
        assert_eq!(entries[3].text, "目录里只有 a.rs。");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn missing_file_has_no_transcript() {
        assert_eq!(
            transcript(Path::new("/definitely/not/here.jsonl")),
            Vec::new()
        );
    }
}
