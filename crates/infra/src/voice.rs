//! Voice input infrastructure: microphone capture through `capta` (pure Rust:
//! `PulseAudio` protocol on Linux, `WASAPI` on Windows, `Core Audio` on macOS) and
//! the realtime voice protocols of the configured adapter.
//!
//! The protocol shapes follow `pi-harness`: `OpenAI Realtime` in its `realtime-ga`
//! and `realtime-compat-v1` variants, and `Gemini Live`'s `BidiGenerateContent`.

use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use ah_domain::{Error, Result, VoiceSettings};
use ah_ports::{AudioCapture, AudioChunk, CaptureHandle, RealtimeVoice};
use base64::Engine as _;
use futures_util::{SinkExt, StreamExt};
use tokio_tungstenite::tungstenite::Message;
use tracing::{debug, instrument};

/// How much audio one capture callback carries.
const PIECE: Duration = Duration::from_millis(20);
/// Instructions handed to the model: dictation only, no answers.
const DICTATION_INSTRUCTIONS: &str = "You are a dictation service. Transcribe the user's speech verbatim. \
     Do not answer questions or add commentary.";
/// How long to wait for the final transcript after the audio stopped.
const FINAL_GRACE: Duration = Duration::from_secs(5);

// ---------------------------------------------------------------- protocol

/// The WebSocket URL of one realtime session.
pub fn realtime_url(settings: &VoiceSettings, api_key: Option<&str>) -> Result<String> {
    let endpoint = settings.resolved_endpoint().trim();
    if endpoint.is_empty() {
        return Err(Error::Storage("请先填写语音服务的 API 基础地址".into()));
    }
    if settings.adapter().id == "gemini-live" {
        let mut url = endpoint.to_owned();
        if let Some(key) = api_key.filter(|key| !key.trim().is_empty()) {
            let separator = if url.contains('?') { '&' } else { '?' };
            url.push(separator);
            url.push_str("key=");
            url.push_str(key.trim());
        }
        return Ok(url);
    }
    let mut url = endpoint
        .replacen("https://", "wss://", 1)
        .replacen("http://", "ws://", 1);
    if !url.ends_with("/realtime") {
        url = format!("{}/realtime", url.trim_end_matches('/'));
    }
    // Doubao does not take the model in the URL (it carries the model
    // version in the session config instead).
    if settings.adapter().id != "doubao-realtime" && !url.contains("model=") {
        url.push_str("?model=");
        url.push_str(settings.resolved_model());
    }
    Ok(url)
}

/// The session configuration message for `settings`.
#[must_use]
pub fn session_message(settings: &VoiceSettings, instructions: &str) -> serde_json::Value {
    let adapter = settings.adapter();
    let model = settings.resolved_model();
    let voice = settings.resolved_voice();
    if adapter.id == "gemini-live" {
        return serde_json::json!({
            "setup": {
                "model": format!("models/{model}"),
                "systemInstruction": { "parts": [{ "text": instructions }] },
                "generationConfig": {
                    "responseModalities": ["AUDIO"],
                    "speechConfig": {
                        "voiceConfig": { "prebuiltVoiceConfig": { "voiceName": voice } }
                    }
                },
                "inputAudioTranscription": {},
                "outputAudioTranscription": {},
                "realtimeInputConfig": {
                    "automaticActivityDetection": { "disabled": false }
                }
            }
        });
    }
    let ga = settings.profile.trim() == "realtime-ga";
    // Doubao speaks the OpenAI-compatible variant (pi-harness sends it the
    // same `session.update` as `realtime-compat-v1`).
    let transcription_model = if settings.adapter().id == "doubao-realtime" {
        "whisper-1"
    } else {
        "gpt-4o-mini-transcribe"
    };
    if ga {
        serde_json::json!({
            "type": "session.update",
            "session": {
                "type": "realtime",
                "model": model,
                "instructions": instructions,
                "output_modalities": ["audio"],
                "audio": {
                    "input": {
                        "format": { "type": "audio/pcm", "rate": 24000 },
                        "transcription": { "model": "gpt-4o-mini-transcribe" },
                        "turn_detection": { "type": "server_vad" }
                    },
                    "output": {
                        "format": { "type": "audio/pcm", "rate": 24000 },
                        "voice": voice
                    }
                }
            }
        })
    } else {
        serde_json::json!({
            "type": "session.update",
            "session": {
                "model": model,
                "instructions": instructions,
                "modalities": ["text", "audio"],
                "voice": voice,
                "input_audio_format": "pcm16",
                "input_audio_transcription": { "model": transcription_model },
                "turn_detection": { "type": "server_vad" }
            }
        })
    }
}

/// One audio frame message carrying PCM16 samples.
#[must_use]
pub fn audio_message(settings: &VoiceSettings, samples: &[i16]) -> serde_json::Value {
    let bytes: Vec<u8> = samples
        .iter()
        .flat_map(|sample| sample.to_le_bytes())
        .collect();
    let data = base64::engine::general_purpose::STANDARD.encode(bytes);
    if settings.adapter().id == "gemini-live" {
        serde_json::json!({
            "realtimeInput": {
                "audio": {
                    "mimeType": format!("audio/pcm;rate={}", settings.pcm_rate()),
                    "data": data
                }
            }
        })
    } else {
        serde_json::json!({ "type": "input_audio_buffer.append", "audio": data })
    }
}

/// The end-of-audio message (`OpenAI` commits the buffer; `Gemini` ends on silence).
#[must_use]
pub fn commit_message(settings: &VoiceSettings) -> Option<serde_json::Value> {
    match settings.adapter().id {
        "gemini-live" => None,
        // Doubao ends the turn when the session closes.
        "doubao-realtime" => Some(serde_json::json!({ "type": "session.close" })),
        _ => Some(serde_json::json!({ "type": "input_audio_buffer.commit" })),
    }
}

/// What one server message contributed to the transcript.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TranscriptDelta {
    /// Text to append.
    pub text: String,
    /// The model finished transcribing.
    pub done: bool,
    /// Server-reported error (empty when none).
    pub error: String,
}

/// Maps a voice-provider error code to a human message (the codes
/// pi-harness recognizes; anything else falls back to the provider's own
/// message).
#[must_use]
pub fn error_message(code: &str, fallback: &str) -> String {
    match code.trim() {
        "DOUBAO_KEY_REJECTED" => {
            "语音密钥被拒绝。请在 设置 → 实时语音 检查火山引擎语音技术控制台的独立 API Key。".into()
        }
        "DOUBAO_SERVICE_NOT_GRANTED" => {
            "该密钥尚未开通豆包实时语音。请在火山引擎语音技术控制台开通「端到端实时音视频通话（Seed-Realtime）」。"
                .into()
        }
        "45000003" => "麦克风流中断，语音会话已结束。".into(),
        _ => fallback.trim().to_owned(),
    }
}

/// Parses one server message into a transcript contribution.
#[must_use]
pub fn parse_event(settings: &VoiceSettings, value: &serde_json::Value) -> TranscriptDelta {
    let mut delta = TranscriptDelta::default();
    if settings.adapter().id == "gemini-live" {
        if let Some(text) = value
            .get("serverContent")
            .and_then(|content| content.get("inputTranscription"))
            .and_then(|transcription| transcription.get("text"))
            .and_then(serde_json::Value::as_str)
        {
            delta.text.push_str(text);
        }
        if value
            .get("serverContent")
            .and_then(|content| content.get("turnComplete"))
            .and_then(serde_json::Value::as_bool)
            .unwrap_or(false)
        {
            delta.done = true;
        }
        return delta;
    }
    match value.get("type").and_then(serde_json::Value::as_str) {
        // Doubao (and Gemini's text side) stream user speech as
        // `input_transcript.added`.
        Some("input_transcript.added") => {
            if let Some(text) = value.get("text").and_then(serde_json::Value::as_str) {
                delta.text.push_str(text);
            }
        }
        Some("conversation.item.input_audio_transcription.delta") => {
            if let Some(text) = value.get("delta").and_then(serde_json::Value::as_str) {
                delta.text.push_str(text);
            }
        }
        Some("conversation.item.input_audio_transcription.completed") => {
            // Doubao reports the final text as `text`, OpenAI as `transcript`.
            let text = value
                .get("transcript")
                .or_else(|| value.get("text"))
                .and_then(serde_json::Value::as_str);
            if let Some(text) = text {
                delta.text.push_str(text);
            }
            delta.done = true;
        }
        Some("error") => {
            let error = value.get("error").unwrap_or(&serde_json::Value::Null);
            let code = error
                .get("code")
                .or_else(|| value.get("code"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or_default();
            let message = error
                .get("message")
                .or_else(|| value.get("message"))
                .and_then(serde_json::Value::as_str)
                .unwrap_or("语音服务返回错误");
            error_message(code, message).clone_into(&mut delta.error);
        }
        _ => {}
    }
    delta
}

// ---------------------------------------------------------------- capture

/// Microphone capture through `capta` (no C dependency on any platform).
pub struct CaptaCapture;

impl AudioCapture for CaptaCapture {
    fn start(&self, rate: u32, mut on_audio: ah_ports::OnAudio) -> Result<Box<dyn CaptureHandle>> {
        let options = capta::Options {
            sample_rate: rate,
            piece: PIECE,
            ..capta::Options::default()
        };
        let capture = capta::open(
            &options,
            move |samples, actual_rate| on_audio(samples, actual_rate),
            |error| tracing::warn!(%error, "microphone capture stopped"),
        )
        .map_err(|e| Error::Storage(format!("麦克风采集失败：{e}")))?;
        Ok(Box::new(CaptaHandle(capture)))
    }
}

/// Dropping the `capta` capture is what stops the recording.
struct CaptaHandle(#[allow(dead_code)] capta::Capture);

impl CaptureHandle for CaptaHandle {}

// ------------------------------------------------------------ realtime ws

/// Realtime voice client over WebSocket (`tokio-tungstenite`).
pub struct WsRealtimeVoice;

impl RealtimeVoice for WsRealtimeVoice {
    #[instrument(skip(self, settings, api_key, samples), name = "voice.listen")]
    fn listen(
        &self,
        settings: &VoiceSettings,
        api_key: Option<&str>,
        rate: u32,
        samples: Receiver<AudioChunk>,
        timeout: Duration,
    ) -> Result<String> {
        let url = realtime_url(settings, api_key)?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| Error::Storage(format!("voice runtime: {e}")))?;
        runtime.block_on(listen_inner(url, settings, api_key, rate, samples, timeout))
    }
}

/// Builds the WebSocket handshake: the bearer token (not for Gemini, which
/// takes the key in the query) and the `OpenAI-Beta` header of `realtime-compat-v1`.
fn build_request(
    url: &str,
    settings: &VoiceSettings,
    api_key: Option<&str>,
) -> Result<tokio_tungstenite::tungstenite::handshake::client::Request> {
    use tokio_tungstenite::tungstenite::client::IntoClientRequest;

    let mut request = url
        .into_client_request()
        .map_err(|e| Error::Storage(format!("语音连接地址无效：{e}")))?;
    if let Some(key) = api_key.filter(|key| !key.trim().is_empty())
        && settings.adapter().id != "gemini-live"
    {
        let header = format!("Bearer {}", key.trim());
        if let Ok(value) = header.parse() {
            request.headers_mut().insert("Authorization", value);
        }
    }
    if settings.profile.trim() == "realtime-compat-v1"
        && let Ok(value) = "realtime=v1".parse()
    {
        request.headers_mut().insert("OpenAI-Beta", value);
    }
    Ok(request)
}

/// Converts mono f32 samples to PCM16 and sends one audio frame.
#[allow(clippy::cast_possible_truncation)]
async fn send_chunk<S>(
    socket: &mut tokio_tungstenite::WebSocketStream<S>,
    settings: &VoiceSettings,
    samples: &[f32],
) -> Result<()>
where
    S: tokio::io::AsyncRead + tokio::io::AsyncWrite + Unpin,
{
    let pcm: Vec<i16> = samples
        .iter()
        .map(|sample| (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16)
        .collect();
    if pcm.is_empty() {
        return Ok(());
    }
    let message = audio_message(settings, &pcm);
    socket
        .send(Message::text(message.to_string()))
        .await
        .map_err(|e| Error::Storage(format!("发送音频失败：{e}")))
}

async fn listen_inner(
    url: String,
    settings: &VoiceSettings,
    api_key: Option<&str>,
    rate: u32,
    samples: Receiver<AudioChunk>,
    timeout: Duration,
) -> Result<String> {
    let request = build_request(&url, settings, api_key)?;
    let (mut socket, _response) = tokio_tungstenite::connect_async(request)
        .await
        .map_err(|e| Error::Storage(format!("连接语音服务失败：{e}")))?;

    // Bridge the blocking capture channel into the async loop.
    let (audio_tx, mut audio_rx) = tokio::sync::mpsc::unbounded_channel::<AudioChunk>();
    std::thread::spawn(move || {
        while let Ok(chunk) = samples.recv() {
            if audio_tx.send(chunk).is_err() {
                break;
            }
        }
    });

    let session = session_message(settings, DICTATION_INSTRUCTIONS);
    socket
        .send(Message::text(session.to_string()))
        .await
        .map_err(|e| Error::Storage(format!("发送语音会话配置失败：{e}")))?;

    let mut transcript = String::new();
    let mut failure: Option<String> = None;
    let mut done = false;
    let deadline = Instant::now() + timeout;
    let mut closed_at: Option<Instant> = None;

    loop {
        if done {
            break;
        }
        if let Some(closed) = closed_at
            && closed.elapsed() > FINAL_GRACE
        {
            break;
        }
        if Instant::now() >= deadline {
            failure = Some("语音识别超时".into());
            break;
        }
        tokio::select! {
            chunk = audio_rx.recv(), if closed_at.is_none() => {
                if let Some(samples) = chunk {
                    if let Err(e) = send_chunk(&mut socket, settings, &samples).await {
                        failure = Some(e.to_string());
                        break;
                    }
                } else {
                    // The capture ended (the user stopped): commit and wait a
                    // little for the final transcript.
                    closed_at = Some(Instant::now());
                    if let Some(commit) = commit_message(settings)
                        && let Err(e) = socket.send(Message::text(commit.to_string())).await
                    {
                        failure = Some(format!("结束录音失败：{e}"));
                        break;
                    }
                }
            }
            message = socket.next() => match message {
                Some(Ok(Message::Text(text))) => {
                    let Ok(value) = serde_json::from_str::<serde_json::Value>(&text) else {
                        debug!(%text, "voice event is not JSON");
                        continue;
                    };
                    let delta = parse_event(settings, &value);
                    transcript.push_str(&delta.text);
                    if !delta.error.is_empty() {
                        failure = Some(delta.error);
                        break;
                    }
                    done = delta.done;
                }
                Some(Ok(Message::Close(_))) | None => break,
                Some(Ok(_)) => {}
                Some(Err(e)) => {
                    failure = Some(format!("语音连接中断：{e}"));
                    break;
                }
            },
        }
    }
    let _ = socket.close(None).await;
    if let Some(error) = failure {
        return Err(Error::Storage(error));
    }
    let text = transcript.trim().to_owned();
    if text.is_empty() {
        return Err(Error::Storage("没有识别到语音内容".into()));
    }
    tracing::info!(chars = text.chars().count(), rate, "voice transcript ready");
    Ok(text)
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_domain::VoiceSettings;

    fn settings(adapter: &str, profile: &str) -> VoiceSettings {
        VoiceSettings {
            adapter: adapter.into(),
            profile: profile.into(),
            ..VoiceSettings::default()
        }
    }

    #[test]
    fn realtime_urls_follow_pi_harness() {
        let openai = settings("openai-realtime", "realtime-ga");
        assert_eq!(
            realtime_url(&openai, Some("sk")).unwrap(),
            "wss://api.openai.com/v1/realtime?model=gpt-realtime"
        );
        let gemini = settings("gemini-live", "");
        let url = realtime_url(&gemini, Some("gk")).unwrap();
        assert!(
            url.starts_with("wss://generativelanguage.googleapis.com/"),
            "{url}"
        );
        assert!(url.ends_with("?key=gk"), "{url}");
        // Doubao: no `model` in the URL (the version rides in the session).
        let doubao = settings("doubao-realtime", "");
        assert_eq!(
            realtime_url(&doubao, None).unwrap(),
            "wss://openspeech.bytedance.com/api/v3/realtime"
        );
        // An endpoint with a trailing slash still yields one `/realtime`.
        let custom = VoiceSettings {
            endpoint: "https://proxy.example/v1/".into(),
            ..settings("openai-realtime", "realtime-ga")
        };
        assert_eq!(
            realtime_url(&custom, None).unwrap(),
            "wss://proxy.example/v1/realtime?model=gpt-realtime"
        );
    }

    #[test]
    fn session_messages_match_the_profiles() {
        let ga = session_message(&settings("openai-realtime", "realtime-ga"), "hi");
        assert_eq!(ga["type"], "session.update");
        assert_eq!(ga["session"]["type"], "realtime");
        assert_eq!(ga["session"]["audio"]["input"]["format"]["rate"], 24000);
        assert_eq!(
            ga["session"]["audio"]["input"]["transcription"]["model"],
            "gpt-4o-mini-transcribe"
        );
        assert_eq!(ga["session"]["audio"]["output"]["voice"], "marin");

        let compat = session_message(&settings("openai-realtime", "realtime-compat-v1"), "hi");
        assert_eq!(compat["session"]["modalities"][0], "text");
        assert_eq!(compat["session"]["input_audio_format"], "pcm16");
        assert_eq!(compat["session"]["voice"], "marin");

        // Doubao speaks the compat variant with whisper-1 transcription.
        let doubao = session_message(&settings("doubao-realtime", ""), "hi");
        assert_eq!(doubao["type"], "session.update");
        assert_eq!(doubao["session"]["model"], "1.3.0.0");
        assert_eq!(doubao["session"]["input_audio_format"], "pcm16");
        assert_eq!(
            doubao["session"]["input_audio_transcription"]["model"],
            "whisper-1"
        );
        assert_eq!(doubao["session"]["voice"], "zh_female_vv_jupiter_bigtts");

        let gemini = session_message(&settings("gemini-live", ""), "hi");
        assert_eq!(gemini["setup"]["model"], "models/gemini-3.8-live");
        assert_eq!(
            gemini["setup"]["generationConfig"]["responseModalities"][0],
            "AUDIO"
        );
        assert!(gemini["setup"]["inputAudioTranscription"].is_object());
    }

    #[test]
    fn audio_frames_are_base64_pcm16_per_adapter() {
        let openai = settings("openai-realtime", "realtime-ga");
        let message = audio_message(&openai, &[0, 1, -1]);
        assert_eq!(message["type"], "input_audio_buffer.append");
        assert_eq!(
            message["audio"],
            base64::engine::general_purpose::STANDARD.encode([0u8, 0, 1, 0, 255, 255])
        );
        let gemini = settings("gemini-live", "");
        let message = audio_message(&gemini, &[0, 1]);
        assert_eq!(
            message["realtimeInput"]["audio"]["mimeType"],
            "audio/pcm;rate=16000"
        );
        assert!(commit_message(&openai).is_some());
        assert!(commit_message(&gemini).is_none());
        assert_eq!(gemini.pcm_rate(), 16_000);
        assert_eq!(openai.pcm_rate(), 24_000);
        // Doubao also takes 16 kHz PCM (same OpenAI-shaped append).
        let doubao = settings("doubao-realtime", "");
        assert_eq!(doubao.pcm_rate(), 16_000);
        assert_eq!(
            audio_message(&doubao, &[1])["type"],
            "input_audio_buffer.append"
        );
        assert_eq!(commit_message(&doubao).unwrap()["type"], "session.close");
    }

    #[test]
    fn transcript_events_are_parsed() {
        let openai = settings("openai-realtime", "realtime-ga");
        let delta = parse_event(
            &openai,
            &serde_json::json!({
                "type": "conversation.item.input_audio_transcription.delta",
                "delta": "你"
            }),
        );
        assert_eq!(delta.text, "你");
        assert!(!delta.done);
        let done = parse_event(
            &openai,
            &serde_json::json!({
                "type": "conversation.item.input_audio_transcription.completed",
                "transcript": "你好"
            }),
        );
        assert_eq!(done.text, "你好");
        assert!(done.done);
        let error = parse_event(
            &openai,
            &serde_json::json!({ "type": "error", "error": { "message": "bad key" } }),
        );
        assert_eq!(error.error, "bad key");
        // Provider error codes map to actionable messages.
        let rejected = parse_event(
            &openai,
            &serde_json::json!({
                "type": "error",
                "error": { "code": "DOUBAO_KEY_REJECTED", "message": "invalid api key" }
            }),
        );
        assert!(
            rejected.error.contains("语音密钥被拒绝"),
            "{}",
            rejected.error
        );
        let not_granted = parse_event(
            &settings("doubao-realtime", ""),
            &serde_json::json!({
                "type": "error",
                "error": { "code": "DOUBAO_SERVICE_NOT_GRANTED", "message": "not enabled" }
            }),
        );
        assert!(
            not_granted.error.contains("Seed-Realtime"),
            "{}",
            not_granted.error
        );
        // Unknown codes keep the provider's message.
        let generic = parse_event(
            &openai,
            &serde_json::json!({ "type": "error", "error": { "message": "bad request" } }),
        );
        assert_eq!(generic.error, "bad request");

        // Unrelated events contribute nothing.
        assert_eq!(
            parse_event(&openai, &serde_json::json!({ "type": "session.created" })),
            TranscriptDelta::default()
        );

        // Doubao reports the final text as `text` and streams
        // `input_transcript.added` in between.
        let doubao = settings("doubao-realtime", "");
        let added = parse_event(
            &doubao,
            &serde_json::json!({ "type": "input_transcript.added", "text": "你" }),
        );
        assert_eq!(added.text, "你");
        let done = parse_event(
            &doubao,
            &serde_json::json!({
                "type": "conversation.item.input_audio_transcription.completed",
                "text": "你好"
            }),
        );
        assert_eq!(done.text, "你好");
        assert!(done.done);

        let gemini = settings("gemini-live", "");
        let delta = parse_event(
            &gemini,
            &serde_json::json!({
                "serverContent": { "inputTranscription": { "text": "hello" } }
            }),
        );
        assert_eq!(delta.text, "hello");
        let done = parse_event(
            &gemini,
            &serde_json::json!({ "serverContent": { "turnComplete": true } }),
        );
        assert!(done.done);
    }
}
