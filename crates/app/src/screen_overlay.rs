//! Screen-level glow overlay (设置 → 通用 → 屏幕光圈).
//!
//! A transparent, click-through, always-on-top, borderless Slint window sized
//! to the display the main window is on. It paints only a halo band along each
//! screen edge (see `ScreenOverlay` in `ui/app-window.slint`) and stays hidden
//! until `glow-screen` is on.
//!
//! Slint exposes no window-level API, so the overlay is configured through the
//! `unstable-winit-030` accessor (transparent + always-on-top + no mouse
//! hit-test). The component is `Rc`-backed and lives on the UI thread, hence a
//! `thread_local` (matching the tray).
//!
//! Positioning is deferred until after the main window is mapped: before the
//! event loop runs `current_monitor()` can report the wrong display, so the
//! overlay is sized to the main window's display on its first show/pulse.

use slint::{ComponentHandle, PhysicalPosition, PhysicalSize};
use crate::{AppWindow, ScreenOverlay};
use std::cell::{Cell, RefCell};

thread_local! {
    static OVERLAY: RefCell<Option<ScreenOverlay>> = const { RefCell::new(None) };
    static MAIN: RefCell<Option<slint::Weak<AppWindow>>> = const { RefCell::new(None) };
    static POSITIONED: Cell<bool> = const { Cell::new(false) };
}

/// Creates the overlay (hidden until `glow-screen` is enabled). The winit
/// window is created lazily by Slint, so all winit configuration happens in
/// `position_to_main_window` once the window actually exists.
pub fn install(main: &AppWindow) {
    let overlay = ScreenOverlay::new().expect("failed to create screen glow overlay");
    let _ = overlay.hide();
    OVERLAY.with(|slot| *slot.borrow_mut() = Some(overlay));
    MAIN.with(|slot| *slot.borrow_mut() = Some(main.as_weak()));
}

/// Shows/hides the overlay as `glow-screen` toggles.
pub fn set_active(active: bool) {
    OVERLAY.with(|slot| {
        let binding = slot.borrow();
        let Some(overlay) = binding.as_ref() else { return };
        overlay.set_active(active);
        if active {
            let _ = overlay.show();
        } else {
            let _ = overlay.hide();
        }
    });
}

/// Drives the rim breathing animation from the main window's `glow-pulse`.
/// Also configures and positions the overlay on the first pulse — by then the
/// winit window exists and the main window is mapped, so `current_monitor()`
/// reports the display the user is on.
pub fn set_pulse(pulse: f32) {
    position_to_main_window();
    OVERLAY.with(|slot| {
        if let Some(overlay) = slot.borrow().as_ref() {
            overlay.set_pulse(pulse);
        }
    });
}

/// Configures the overlay once: always-on-top, click-through, sized/positioned
/// to the display the main window currently sits on. Retried on each pulse
/// until the winit window exists and the monitor is known.
fn position_to_main_window() {
    use slint::winit_030::{winit, WinitWindowAccessor};
    if POSITIONED.get() {
        return;
    }
    let main = MAIN.with(|slot| slot.borrow().as_ref().and_then(|w| w.upgrade()));
    let Some(main) = main else { return };
    let monitor = main
        .window()
        .with_winit_window(|w| w.current_monitor())
        .flatten();
    let configured = OVERLAY.with(|slot| {
        let binding = slot.borrow();
        let Some(overlay) = binding.as_ref() else { return false };
        // `with_winit_window` returns `None` until the winit window is created
        // (Slint creates it lazily), so the closure may not run yet.
        overlay
            .window()
            .with_winit_window(move |window: &winit::window::Window| {
                // Float above everything without taking focus or clicks — the
                // glow is purely visual. `set_cursor_hittest(false)` makes the
                // window `ignoresMouseEvents` on macOS, so clicks fall through.
                window.set_window_level(winit::window::WindowLevel::AlwaysOnTop);
                let _ = window.set_cursor_hittest(false);
                let Some(monitor) = monitor else { return false };
                let size = monitor.size();
                let pos = monitor.position();
                overlay.window().set_size(PhysicalSize::new(size.width, size.height));
                overlay.window().set_position(PhysicalPosition::new(pos.x, pos.y));
                true
            })
            .unwrap_or(false)
    });
    if configured {
        POSITIONED.set(true);
    }
}
