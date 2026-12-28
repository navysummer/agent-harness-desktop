//! Completion sound: best-effort platform notification beep.
//!
//! No audio crate is pulled in (that would drag C dependencies into the
//! armv7/arm64 cross builds), so this shells out to whatever the platform
//! ships: `afplay` on macOS, `[console]::beep` on Windows, `paplay`/`aplay`
//! or the terminal bell on Linux. Missing players are logged at debug level
//! and otherwise ignored — the app never fails because of a sound.

/// Plays the completion sound on a worker thread (never blocks the UI).
pub fn play() {
    std::thread::spawn(|| {
        if let Err(error) = play_now() {
            tracing::debug!(%error, "completion sound unavailable");
        }
    });
}

#[cfg(target_os = "macos")]
fn play_now() -> std::io::Result<()> {
    std::process::Command::new("afplay")
        .arg("/System/Library/Sounds/Glass.aiff")
        .status()
        .map(|_| ())
}

#[cfg(target_os = "windows")]
fn play_now() -> std::io::Result<()> {
    std::process::Command::new("powershell")
        .args(["-NoProfile", "-Command", "[console]::beep(880,180)"])
        .status()
        .map(|_| ())
}

#[cfg(all(unix, not(target_os = "macos")))]
fn play_now() -> std::io::Result<()> {
    let attempts: [(&str, &[&str]); 3] = [
        (
            "paplay",
            &["/usr/share/sounds/freedesktop/stereo/complete.oga"],
        ),
        ("aplay", &["/usr/share/sounds/alsa/Front_Center.wav"]),
        ("sh", &["-c", "printf '\\a'"]),
    ];
    let mut last = Ok(());
    for (program, args) in attempts {
        match std::process::Command::new(program).args(args).status() {
            Ok(_) => return Ok(()),
            Err(error) => last = Err(error),
        }
    }
    last
}
