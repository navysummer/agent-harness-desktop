//! Ports: microphone capture and the realtime voice service (语音输入).
//!
//! Capture is delegated to `capta` (pure Rust: `PulseAudio` protocol on Linux,
//! WASAPI on Windows, Core Audio on macOS) so the app keeps zero C build
//! dependencies; the model side speaks each adapter's realtime protocol.

use std::sync::mpsc::Receiver;
use std::time::Duration;

use ah_domain::{Result, VoiceSettings};

/// Mono samples at the capture's rate (f32 in -1..=1).
pub type AudioChunk = Vec<f32>;

/// Receives captured audio: mono samples and the rate they are actually at.
pub type OnAudio = Box<dyn FnMut(&[f32], u32) + Send>;

/// Starts microphone captures.
pub trait AudioCapture: Send + Sync {
    /// Whether capture is possible on this machine.
    fn available(&self) -> bool {
        true
    }

    /// Starts capturing at `rate` Hz; `on_audio` receives mono samples and the
    /// rate they are actually at. Blocking (tens to hundreds of ms): call it
    /// off the UI thread.
    fn start(&self, rate: u32, on_audio: OnAudio) -> Result<Box<dyn CaptureHandle>>;
}

/// A running capture; dropping it stops the recording.
pub trait CaptureHandle: Send {}

/// Speech-to-text through the configured realtime voice service.
pub trait RealtimeVoice: Send + Sync {
    /// Runs one dictation session: streams the captured audio to the model
    /// and returns the recognized text. **Blocking** until the stream ends,
    /// the model finishes or `timeout` elapses.
    fn listen(
        &self,
        settings: &VoiceSettings,
        api_key: Option<&str>,
        rate: u32,
        samples: Receiver<AudioChunk>,
        timeout: Duration,
    ) -> Result<String>;
}
