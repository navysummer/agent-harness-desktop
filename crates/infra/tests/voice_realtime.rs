//! Loopback test of the realtime voice client: `WsRealtimeVoice` talks to a
//! local WebSocket server that speaks the `OpenAI Realtime` shape, so the
//! session config, the audio frames and the transcript event are all checked
//! against a real socket.

use std::sync::mpsc::channel;
use std::time::Duration;

use ah_domain::VoiceSettings;
use ah_infra::WsRealtimeVoice;
use ah_ports::RealtimeVoice;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;

const TRANSCRIPT: &str = "你好世界";

#[test]
fn realtime_voice_session_streams_audio_and_returns_the_transcript() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    listener.set_nonblocking(true).expect("nonblocking");
    let port = listener.local_addr().expect("addr").port();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let server_seen = std::sync::Arc::clone(&seen);

    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(listener).expect("listener");
        let (stream, _) = listener.accept().await.expect("accept");
        let mut socket = tokio_tungstenite::accept_async(stream)
            .await
            .expect("accept ws");
        while let Some(message) = socket.next().await {
            let Ok(Message::Text(text)) = message else {
                break;
            };
            let value: serde_json::Value = serde_json::from_str(&text).expect("json");
            let kind = value
                .get("type")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            server_seen.lock().expect("seen").push(kind.clone());
            if kind == "input_audio_buffer.commit" {
                // The client stopped recording: finish the transcription.
                let done = serde_json::json!({
                    "type": "conversation.item.input_audio_transcription.completed",
                    "transcript": TRANSCRIPT
                });
                socket
                    .send(Message::text(done.to_string()))
                    .await
                    .expect("send transcript");
                break;
            }
        }
    });

    let settings = VoiceSettings {
        endpoint: format!("http://127.0.0.1:{port}/v1"),
        ..VoiceSettings::default()
    };
    let (sender, receiver) = channel();
    // Two chunks of audio, then the capture "stops" (the channel closes).
    sender.send(vec![0.0, 0.5, -0.5]).expect("send chunk");
    sender.send(vec![0.25]).expect("send chunk");
    drop(sender);

    let text = WsRealtimeVoice
        .listen(
            &settings,
            Some("sk-test"),
            24_000,
            receiver,
            Duration::from_secs(10),
        )
        .expect("listen");
    assert_eq!(text, TRANSCRIPT);

    let kinds = seen.lock().expect("seen").clone();
    assert_eq!(kinds.first().map(String::as_str), Some("session.update"));
    assert_eq!(
        kinds
            .iter()
            .filter(|kind| *kind == "input_audio_buffer.append")
            .count(),
        2,
        "both audio chunks were sent: {kinds:?}"
    );
    assert_eq!(
        kinds.last().map(String::as_str),
        Some("input_audio_buffer.commit")
    );
}

/// Doubao speaks the OpenAI-compatible variant with `whisper-1` transcription,
/// 16 kHz input and ends the turn with `session.close`.
#[test]
fn doubao_session_uses_the_compat_variant_and_ends_with_session_close() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()
        .expect("runtime");
    let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
    listener.set_nonblocking(true).expect("nonblocking");
    let port = listener.local_addr().expect("addr").port();
    let seen = std::sync::Arc::new(std::sync::Mutex::new(Vec::<String>::new()));
    let server_seen = std::sync::Arc::clone(&seen);

    runtime.spawn(async move {
        let listener = tokio::net::TcpListener::from_std(listener).expect("listener");
        let (stream, _) = listener.accept().await.expect("accept");
        let mut socket = tokio_tungstenite::accept_async(stream)
            .await
            .expect("accept ws");
        while let Some(message) = socket.next().await {
            let Ok(Message::Text(text)) = message else {
                break;
            };
            let value: serde_json::Value = serde_json::from_str(&text).expect("json");
            let kind = value
                .get("type")
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default()
                .to_owned();
            if kind == "session.update" {
                assert_eq!(value["session"]["model"], "1.3.0.0");
                assert_eq!(
                    value["session"]["input_audio_transcription"]["model"],
                    "whisper-1"
                );
            }
            server_seen.lock().expect("seen").push(kind.clone());
            if kind == "session.close" {
                let done = serde_json::json!({
                    "type": "conversation.item.input_audio_transcription.completed",
                    "text": "豆包你好"
                });
                socket
                    .send(Message::text(done.to_string()))
                    .await
                    .expect("send transcript");
                break;
            }
        }
    });

    let settings = VoiceSettings {
        adapter: "doubao-realtime".into(),
        profile: String::new(),
        endpoint: format!("http://127.0.0.1:{port}/api/v3"),
        ..VoiceSettings::default()
    };
    let (sender, receiver) = channel();
    sender.send(vec![0.1]).expect("send chunk");
    drop(sender);

    let text = WsRealtimeVoice
        .listen(
            &settings,
            Some("sk-test"),
            16_000,
            receiver,
            Duration::from_secs(10),
        )
        .expect("listen");
    assert_eq!(text, "豆包你好");
    let kinds = seen.lock().expect("seen").clone();
    assert_eq!(kinds.first().map(String::as_str), Some("session.update"));
    assert_eq!(kinds.last().map(String::as_str), Some("session.close"));
}

#[test]
fn a_missing_endpoint_fails_before_connecting() {
    let voice = WsRealtimeVoice;
    let (_sender, receiver) = channel();
    let no_endpoint = VoiceSettings {
        endpoint: String::new(),
        adapter: "codex-live".into(),
        profile: String::new(),
        ..VoiceSettings::default()
    };
    let error = voice
        .listen(&no_endpoint, None, 24_000, receiver, Duration::from_secs(1))
        .expect_err("missing endpoint");
    assert!(error.to_string().contains("API 基础地址"), "{error}");
}
