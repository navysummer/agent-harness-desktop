//! Pi RPC wire protocol (`pi --mode rpc`): serde models for the JSONL
//! records we consume, and translation into the unified [`KernelEvent`].
//!
//! The wire is parsed defensively (`serde_json::Value` for opaque payloads)
//! because the protocol evolves independently of this app; unknown record
//! types are skipped, never fatal.

use ah_domain::KernelEvent;
use serde::Deserialize;
use serde_json::Value;

/// One record read from the kernel's stdout.
#[allow(dead_code)] // `id` correlation is used by the M2 session lifecycle
#[derive(Debug, Clone)]
pub enum RpcRecord {
    /// Response to one of our stdin commands.
    Response {
        id: Option<String>,
        command: String,
        success: bool,
        error: Option<String>,
        data: serde_json::Value,
    },
    /// A session event.
    Session(RpcSessionEvent),
}

#[derive(Debug, Clone)]
pub enum RpcSessionEvent {
    AgentStart,
    AgentEnd {
        usage: Option<AgentUsage>,
    },
    AgentSettled,
    TurnStart,
    TurnEnd,
    MessageUpdate(AssistantMessageEvent),
    ToolExecutionStart {
        tool_call_id: String,
        tool_name: String,
    },
    ToolExecutionEnd {
        tool_call_id: String,
        is_error: bool,
        summary: String,
    },
    CompactionStart,
    CompactionEnd,
}

/// Assistant-level content-block updates (delta stream). Some fields are
/// part of the wire contract but only consumed by the streaming
/// reconstruction in M2; `dead_code` stays silenced until then.
#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum AssistantMessageEvent {
    TextDelta {
        content_index: u64,
        delta: String,
    },
    ThinkingDelta {
        content_index: u64,
        delta: String,
    },
    ToolCallStart {
        content_index: u64,
        id: String,
        tool_name: String,
    },
    ToolCallEnd {
        content_index: u64,
    },
    Done,
    Error {
        message: String,
    },
}

/// Token/cost usage from the final assistant message of an agent run.
#[derive(Debug, Clone, Deserialize)]
pub struct AgentUsage {
    pub total_tokens: u64,
    pub input_tokens: u64,
    pub output_tokens: u64,
    pub cost_usd: f64,
}

#[derive(Debug, Deserialize)]
struct RawRecord {
    #[serde(rename = "type")]
    kind: String,
    #[serde(flatten)]
    rest: Value,
}

/// Parses one JSONL line. Returns `None` for empty lines and uninteresting
/// or unparseable records (logged upstream by the caller if needed).
#[must_use]
pub fn parse_line(line: &str) -> Option<RpcRecord> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return None;
    }
    let raw: RawRecord = serde_json::from_str(trimmed).ok()?;
    match raw.kind.as_str() {
        "response" => Some(RpcRecord::Response {
            id: raw
                .rest
                .get("id")
                .and_then(Value::as_str)
                .map(str::to_owned),
            command: raw
                .rest
                .get("command")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .to_owned(),
            success: raw
                .rest
                .get("success")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            error: raw
                .rest
                .get("error")
                .and_then(Value::as_str)
                .map(str::to_owned),
            data: raw.rest.get("data").cloned().unwrap_or(Value::Null),
        }),
        _ => parse_session_event(raw.kind.as_str(), &raw.rest).map(RpcRecord::Session),
    }
}

fn parse_session_event(kind: &str, rest: &Value) -> Option<RpcSessionEvent> {
    let event = match kind {
        "agent_start" => RpcSessionEvent::AgentStart,
        "agent_end" => RpcSessionEvent::AgentEnd {
            usage: rest
                .get("messages")
                .and_then(Value::as_array)
                .and_then(|messages| {
                    messages
                        .iter()
                        .rev()
                        .find(|m| m.get("role").and_then(Value::as_str) == Some("assistant"))
                        .and_then(|m| m.get("usage"))
                })
                .map(|usage| AgentUsage {
                    total_tokens: usage
                        .get("totalTokens")
                        .and_then(Value::as_u64)
                        .unwrap_or(0),
                    input_tokens: usage.get("input").and_then(Value::as_u64).unwrap_or(0),
                    output_tokens: usage.get("output").and_then(Value::as_u64).unwrap_or(0),
                    cost_usd: usage
                        .get("cost")
                        .and_then(|cost| cost.get("total"))
                        .and_then(Value::as_f64)
                        .unwrap_or(0.0),
                }),
        },
        "agent_settled" => RpcSessionEvent::AgentSettled,
        "turn_start" => RpcSessionEvent::TurnStart,
        "turn_end" => RpcSessionEvent::TurnEnd,
        "message_update" => {
            let inner = rest.get("assistantMessageEvent")?;
            RpcSessionEvent::MessageUpdate(parse_assistant_event(inner)?)
        }
        "tool_execution_start" => RpcSessionEvent::ToolExecutionStart {
            tool_call_id: string_at(rest, &["toolCallId"]),
            tool_name: string_at(rest, &["toolName"]),
        },
        "tool_execution_end" => RpcSessionEvent::ToolExecutionEnd {
            tool_call_id: string_at(rest, &["toolCallId"]),
            is_error: rest
                .get("isError")
                .and_then(Value::as_bool)
                .unwrap_or(false),
            summary: summarize_result(rest.get("result")),
        },
        "compaction_start" => RpcSessionEvent::CompactionStart,
        "compaction_end" => RpcSessionEvent::CompactionEnd,
        _ => return None,
    };
    Some(event)
}

fn parse_assistant_event(inner: &Value) -> Option<AssistantMessageEvent> {
    let ty = inner.get("type")?.as_str()?;
    let idx = || {
        inner
            .get("contentIndex")
            .and_then(Value::as_u64)
            .unwrap_or(0)
    };
    let event = match ty {
        "text_delta" => AssistantMessageEvent::TextDelta {
            content_index: idx(),
            delta: inner
                .get("delta")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
        },
        "thinking_delta" => AssistantMessageEvent::ThinkingDelta {
            content_index: idx(),
            delta: inner
                .get("delta")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
        },
        "toolcall_start" => AssistantMessageEvent::ToolCallStart {
            content_index: idx(),
            id: inner
                .get("id")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
            tool_name: inner
                .get("toolName")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .into(),
        },
        "toolcall_end" => AssistantMessageEvent::ToolCallEnd {
            content_index: idx(),
        },
        "done" => AssistantMessageEvent::Done,
        "error" => AssistantMessageEvent::Error {
            message: inner.get("error").map_or_else(
                || "unknown stream error".into(),
                |v| match v {
                    Value::String(s) => s.clone(),
                    other => other.to_string(),
                },
            ),
        },
        _ => return None,
    };
    Some(event)
}

/// Flattens a tool result's text content into a short one-line summary.
fn summarize_result(result: Option<&Value>) -> String {
    let Some(result) = result else {
        return String::new();
    };
    let mut texts = Vec::new();
    if let Some(content) = result.get("content").and_then(Value::as_array) {
        for block in content {
            if let Some(text) = block.get("text").and_then(Value::as_str) {
                texts.push(text.to_owned());
            }
        }
    }
    let joined = texts.join("\n");
    match joined.lines().next() {
        Some(first) => {
            let first = first.trim();
            if first.chars().count() > 160 {
                let cut: String = first.chars().take(160).collect();
                format!("{cut}…")
            } else {
                first.to_owned()
            }
        }
        None => String::new(),
    }
}

fn string_at(value: &Value, path: &[&str]) -> String {
    let mut current = value;
    for key in path {
        match current.get(key) {
            Some(next) => current = next,
            None => return String::new(),
        }
    }
    current.as_str().unwrap_or_default().to_owned()
}

/// Maps one parsed session event to zero or more unified UI events.
#[must_use]
pub fn map_event(event: &RpcSessionEvent) -> Vec<KernelEvent> {
    match event {
        RpcSessionEvent::AgentStart
        | RpcSessionEvent::TurnStart
        | RpcSessionEvent::TurnEnd
        | RpcSessionEvent::MessageUpdate(
            AssistantMessageEvent::ToolCallStart { .. }
            | AssistantMessageEvent::ToolCallEnd { .. }
            | AssistantMessageEvent::Done,
        ) => Vec::new(),
        RpcSessionEvent::AgentEnd { usage } => usage.as_ref().map_or_else(Vec::new, |usage| {
            vec![KernelEvent::UsageReported {
                cost_usd: usage.cost_usd,
                total_tokens: usage.total_tokens,
                input_tokens: usage.input_tokens,
                output_tokens: usage.output_tokens,
            }]
        }),
        RpcSessionEvent::AgentSettled => vec![KernelEvent::TurnFinished],
        RpcSessionEvent::CompactionStart => vec![KernelEvent::CompactionStarted],
        RpcSessionEvent::CompactionEnd => vec![KernelEvent::CompactionFinished { ok: true }],
        RpcSessionEvent::MessageUpdate(AssistantMessageEvent::TextDelta { delta, .. }) => {
            vec![KernelEvent::TextDelta(delta.clone())]
        }
        RpcSessionEvent::MessageUpdate(AssistantMessageEvent::ThinkingDelta { delta, .. }) => {
            vec![KernelEvent::ThinkingDelta(delta.clone())]
        }
        RpcSessionEvent::MessageUpdate(AssistantMessageEvent::Error { message }) => {
            vec![KernelEvent::Error {
                message: message.clone(),
            }]
        }
        RpcSessionEvent::ToolExecutionStart {
            tool_call_id,
            tool_name,
        } => {
            vec![KernelEvent::ToolCallStarted {
                id: tool_call_id.clone(),
                name: tool_name.clone(),
                summary: String::new(),
            }]
        }
        RpcSessionEvent::ToolExecutionEnd {
            tool_call_id,
            is_error,
            summary,
        } => {
            vec![KernelEvent::ToolCallFinished {
                id: tool_call_id.clone(),
                ok: !is_error,
                output_summary: summary.clone(),
            }]
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn event_of(line: &str) -> RpcSessionEvent {
        match parse_line(line).expect("parsed") {
            RpcRecord::Session(e) => e,
            RpcRecord::Response { .. } => panic!("expected session event"),
        }
    }

    #[test]
    fn parses_text_delta_to_text_event() {
        let line = r#"{"type":"message_update","usage":{"totalTokens":101},"assistantMessageEvent":{"type":"text_delta","contentIndex":0,"delta":"Hello "}}"#;
        match event_of(line) {
            RpcSessionEvent::MessageUpdate(AssistantMessageEvent::TextDelta { delta, .. }) => {
                assert_eq!(delta, "Hello ");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn parses_tool_execution_lifecycle() {
        let start = r#"{"type":"tool_execution_start","toolCallId":"call_abc","toolName":"bash","args":{"command":"ls"}}"#;
        let end = r#"{"type":"tool_execution_end","toolCallId":"call_abc","toolName":"bash","result":{"content":[{"type":"text","text":"total 48\nsrc\n"}]},"isError":false,"durationMs":12}"#;
        match event_of(start) {
            RpcSessionEvent::ToolExecutionStart {
                tool_call_id,
                tool_name,
            } => {
                assert_eq!(tool_call_id, "call_abc");
                assert_eq!(tool_name, "bash");
            }
            other => panic!("unexpected {other:?}"),
        }
        match event_of(end) {
            RpcSessionEvent::ToolExecutionEnd {
                tool_call_id,
                is_error,
                summary,
            } => {
                assert_eq!(tool_call_id, "call_abc");
                assert!(!is_error);
                assert_eq!(summary, "total 48");
            }
            other => panic!("unexpected {other:?}"),
        }
    }

    #[test]
    fn parses_response_records() {
        let line = r#"{"id":"req-1","type":"response","command":"prompt","success":true,"data":{"disposition":"started"}}"#;
        match parse_line(line).expect("parsed") {
            RpcRecord::Response {
                id,
                command,
                success,
                error,
                data,
            } => {
                assert_eq!(id.as_deref(), Some("req-1"));
                assert_eq!(command, "prompt");
                assert!(success);
                assert!(error.is_none());
                assert_eq!(data["disposition"], "started");
            }
            RpcRecord::Session(_) => panic!("expected response"),
        }
    }

    #[test]
    fn maps_settled_and_deltas() {
        let settled = event_of(r#"{"type":"agent_settled","aborted":false}"#);
        assert_eq!(map_event(&settled), vec![KernelEvent::TurnFinished]);

        let delta = event_of(
            r#"{"type":"message_update","assistantMessageEvent":{"type":"thinking_delta","contentIndex":0,"delta":"hmm"}}"#,
        );
        assert_eq!(
            map_event(&delta),
            vec![KernelEvent::ThinkingDelta("hmm".into())]
        );
    }

    #[test]
    fn skips_unknown_and_empty_records() {
        assert!(parse_line("").is_none());
        assert!(parse_line(r#"{"type":"future_event","x":1}"#).is_none());
        assert!(parse_line("{not json").is_none());
    }

    #[test]
    fn summarizes_long_results() {
        let long = "x".repeat(300);
        let line = format!(
            r#"{{"type":"tool_execution_end","toolCallId":"c","toolName":"bash","result":{{"content":[{{"type":"text","text":"{long}"}}]}},"isError":false}}"#
        );
        match event_of(&line) {
            RpcSessionEvent::ToolExecutionEnd { summary, .. } => {
                assert_eq!(summary.chars().count(), 161); // 160 chars + ellipsis
            }
            other => panic!("unexpected {other:?}"),
        }
    }
}
