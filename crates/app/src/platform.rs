//! Platform shims for window behaviour Slint does not expose.
//!
//! Slint 1.19 has no "always on top" / window-level API, so the pet window
//! raises itself through the native window manager by title. Each platform
//! is isolated behind `cfg`, and unsupported platforms get a no-op (the pet
//! still works, it just follows the normal window stacking order).

/// Whether any window title equals `wanted` (pure, so it can be tested on
/// every platform even though the native lookup is per-OS).
#[must_use]
pub fn title_matches(titles: &[String], wanted: &str) -> bool {
    titles.iter().any(|title| title == wanted)
}

/// Raises the window titled `title` above other windows (macOS: floating
/// level; Windows: `HWND_TOPMOST`). No-op elsewhere.
#[cfg(target_os = "macos")]
#[allow(unsafe_code, clippy::explicit_iter_loop)]
pub fn set_always_on_top(title: &str) {
    use objc2_app_kit::{NSApplication, NSFloatingWindowLevel};
    use objc2_foundation::MainThreadMarker;

    // AppKit objects may only be touched on the main thread; the pet window
    // is shown from the UI thread, so this always succeeds in practice.
    let Some(marker) = MainThreadMarker::new() else {
        return;
    };
    let app = NSApplication::sharedApplication(marker);
    let titles: Vec<String> = app
        .windows()
        .iter()
        .map(|window| window.title().to_string())
        .collect();
    let mut raised = 0usize;
    if title_matches(&titles, title) {
        for window in app.windows().iter() {
            if window.title().to_string() == title {
                window.setLevel(NSFloatingWindowLevel);
                raised += 1;
            }
        }
    }
    tracing::debug!(title, raised, ?titles, "raised window to floating level");
}

/// Windows / Linux keep the normal stacking order for now: the Windows
/// variant needs a `FindWindowW` + `SetWindowPos` shim that this machine
/// cannot compile-check, so it is left out until it can be verified on a real
/// Windows runner (docs/platform-support.md §3).
#[cfg(not(target_os = "macos"))]
pub fn set_always_on_top(_title: &str) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn title_matching_is_exact() {
        let titles = vec![
            "Agent Harness".to_owned(),
            "Agent Harness Pet".to_owned(),
            "Item-0".to_owned(),
        ];
        assert!(title_matches(&titles, "Agent Harness Pet"));
        assert!(title_matches(&titles, "Agent Harness"));
        assert!(!title_matches(&titles, "Agent Harness Pet 2"));
        assert!(
            !title_matches(&titles, "agent harness pet"),
            "case-sensitive"
        );
        assert!(!title_matches(&[], "Agent Harness Pet"));
    }
}
