//! Real-machine microphone check for the capture backend (`capta`).
//! Run with `cargo test -p ah-infra --test voice_capture -- --ignored --nocapture`.

use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

#[test]
#[ignore = "opens the real microphone"]
fn capture_opens_and_yields_samples() {
    let chunks = Arc::new(AtomicUsize::new(0));
    let counter = Arc::clone(&chunks);
    let samples_seen = Arc::new(AtomicUsize::new(0));
    let samples_counter = Arc::clone(&samples_seen);
    let options = capta::Options::default();
    let capture = capta::open(
        &options,
        move |samples, rate| {
            counter.fetch_add(1, Ordering::SeqCst);
            samples_counter.fetch_add(samples.len(), Ordering::SeqCst);
            let _ = rate;
        },
        |error| eprintln!("capture stopped: {error}"),
    )
    .expect("microphone opens");
    println!(
        "device: {:?} @ {} Hz",
        capture.device().name,
        capture.sample_rate()
    );
    std::thread::sleep(Duration::from_millis(700));
    drop(capture);
    let chunks = chunks.load(Ordering::SeqCst);
    let samples = samples_seen.load(Ordering::SeqCst);
    println!("received {chunks} chunks / {samples} samples");
    assert!(chunks > 0, "no audio arrived");
    assert!(samples > 0, "no samples arrived");
}
