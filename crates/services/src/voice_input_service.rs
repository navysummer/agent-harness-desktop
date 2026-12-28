//! Voice input use cases (语音输入): start a microphone capture, stream it to
//! the configured realtime voice service and return the transcript.

use std::sync::Arc;
use std::time::Duration;

use ah_domain::{Result, VoiceSettings};
use ah_ports::{AudioCapture, CaptureHandle, RealtimeVoice};

pub struct VoiceInputService {
    capture: Arc<dyn AudioCapture>,
    voice: Arc<dyn RealtimeVoice>,
}

/// One running dictation session: the live capture plus the worker that
/// produces the transcript once the recording ends.
pub struct VoiceSession {
    handle: Box<dyn CaptureHandle>,
    worker: std::thread::JoinHandle<Result<String>>,
}

impl VoiceInputService {
    #[must_use]
    pub fn new(capture: Arc<dyn AudioCapture>, voice: Arc<dyn RealtimeVoice>) -> Self {
        Self { capture, voice }
    }

    /// Whether microphone capture is possible on this machine.
    #[must_use]
    pub fn available(&self) -> bool {
        self.capture.available()
    }

    /// Starts a dictation session at the adapter's sample rate.
    ///
    /// `start` on the capture blocks (tens to hundreds of ms), so callers
    /// invoke this off the UI thread.
    pub fn start(
        &self,
        settings: &VoiceSettings,
        api_key: Option<&str>,
        timeout: Duration,
    ) -> Result<VoiceSession> {
        let rate = settings.pcm_rate();
        let (sender, receiver) = std::sync::mpsc::channel();
        let handle = self.capture.start(
            rate,
            Box::new(move |samples: &[f32], _rate: u32| {
                let _ = sender.send(samples.to_vec());
            }),
        )?;
        let voice = Arc::clone(&self.voice);
        let settings = settings.clone();
        let api_key = api_key.map(str::to_owned);
        let worker = std::thread::Builder::new()
            .name("ah-voice".into())
            .spawn(move || voice.listen(&settings, api_key.as_deref(), rate, receiver, timeout))
            .map_err(|e| ah_domain::Error::Storage(format!("语音线程：{e}")))?;
        Ok(VoiceSession { handle, worker })
    }

    /// Stops the recording and waits for the transcript.
    pub fn finish(session: VoiceSession) -> Result<String> {
        // Dropping the handle stops the capture, which ends the audio
        // stream and lets the model finish.
        drop(session.handle);
        session
            .worker
            .join()
            .map_err(|_| ah_domain::Error::Storage("语音线程异常退出".into()))?
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ah_domain::Error;
    use ah_ports::{AudioChunk, CaptureHandle};
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::mpsc::Receiver;

    struct FakeCapture {
        available: bool,
    }

    struct FakeHandle(Arc<AtomicBool>);

    impl CaptureHandle for FakeHandle {}

    impl Drop for FakeHandle {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    impl AudioCapture for FakeCapture {
        fn available(&self) -> bool {
            self.available
        }
        fn start(
            &self,
            _rate: u32,
            mut on_audio: ah_ports::OnAudio,
        ) -> Result<Box<dyn CaptureHandle>> {
            if !self.available {
                return Err(Error::Storage("没有可用的麦克风".into()));
            }
            let stopped = Arc::new(AtomicBool::new(false));
            let flag = Arc::clone(&stopped);
            std::thread::spawn(move || {
                while !flag.load(Ordering::SeqCst) {
                    on_audio(&[0.1, -0.1], 16_000);
                    std::thread::sleep(Duration::from_millis(5));
                }
            });
            Ok(Box::new(FakeHandle(stopped)))
        }
    }

    struct FakeVoice;

    impl RealtimeVoice for FakeVoice {
        fn listen(
            &self,
            _settings: &VoiceSettings,
            _api_key: Option<&str>,
            _rate: u32,
            samples: Receiver<AudioChunk>,
            _timeout: Duration,
        ) -> Result<String> {
            // Drain until the capture stops (the sender is dropped).
            let mut chunks = 0;
            while samples.recv().is_ok() {
                chunks += 1;
            }
            Ok(format!("你好（{chunks} 帧）"))
        }
    }

    fn service(available: bool) -> VoiceInputService {
        VoiceInputService::new(Arc::new(FakeCapture { available }), Arc::new(FakeVoice))
    }

    #[test]
    fn start_streams_and_finish_returns_the_transcript() {
        let service = service(true);
        assert!(service.available());
        let session = service
            .start(&VoiceSettings::default(), None, Duration::from_secs(5))
            .expect("start");
        std::thread::sleep(Duration::from_millis(60));
        let text = VoiceInputService::finish(session).expect("transcript");
        assert!(text.starts_with("你好（"), "{text}");
        assert!(text.ends_with(" 帧）"), "{text}");
    }

    #[test]
    fn a_missing_microphone_is_reported() {
        let service = service(false);
        assert!(!service.available());
        let error = service
            .start(&VoiceSettings::default(), None, Duration::from_secs(5))
            .err()
            .expect("must fail");
        assert!(error.to_string().contains("麦克风"), "{error}");
    }
}
