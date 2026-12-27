//! Platform shims for window behaviour Slint does not expose.
//!
//! Slint 1.19 has no "always on top" / window-level API, so the pet window
//! raises itself through the native window manager by title. Each platform
//! is isolated behind `cfg`, and unsupported platforms get a no-op (the pet
//! still works, it just follows the normal window stacking order).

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
    let mut raised = 0usize;
    let mut titles = Vec::new();
    for window in app.windows().iter() {
        let current = window.title().to_string();
        titles.push(current.clone());
        if current == title {
            window.setLevel(NSFloatingWindowLevel);
            raised += 1;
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
