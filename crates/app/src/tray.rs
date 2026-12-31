//! System tray: macOS menubar item / Windows notification area.
//!
//! Icon assets come from `scripts/gen_icons.py` (embedded RGBA, so no image
//! decoder is needed at runtime). macOS uses the template glyph so the system
//! tints it for light/dark menubars.
//!
//! Platform notes (ADR-0011, docs/platform-support.md):
//!   * macOS: the status item must be created on the main thread before the
//!     run loop starts — this module is called from `main` right before
//!     `app.run()`.
//!   * Windows: `tray-icon` needs a running message loop on the creating
//!     thread; the winit loop that Slint runs on the main thread provides it.
//!   * Linux: no tray. GTK/libappindicator would add C dependencies to the
//!     armv7/arm64 cross builds, so the app simply has no tray there and the
//!     window stays reachable from the taskbar.

#[cfg(any(target_os = "macos", target_os = "windows"))]
mod imp {
    use std::cell::RefCell;
    use slint::ComponentHandle;
    use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
    use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconEvent};

    /// Logical size of the embedded tray glyph.
    pub(super) const ICON_SIZE: u32 = 22;
    /// Coloured glyph for the Windows notification area.
    pub(super) const ICON_RGBA: &[u8] = include_bytes!("../../../assets/icons/tray-22.rgba");
    /// macOS template glyph (black + alpha); the system recolours it.
    pub(super) const TEMPLATE_RGBA: &[u8] =
        include_bytes!("../../../assets/icons/tray-template-22.rgba");

    // The tray lives on the creating (main) thread; Slint's UI callbacks also
    // run there, so `set_icon` can restyle it when the user picks a different
    // app icon (设置 → 通用 → 应用图标). `TrayIcon` is `Rc`-backed on macOS,
    // hence not `Send` — a `thread_local` is the only safe home.
    thread_local! {
        static TRAY: RefCell<Option<Tray>> = const { RefCell::new(None) };
    }

    /// Keeps the tray icon alive for the whole process lifetime.
    pub struct Tray {
        _icon: TrayIcon,
    }

    /// Installs the tray icon; `None` when the platform refuses (missing
    /// permissions, no notification area, …) — the app keeps working.
    pub fn install(app: &crate::AppWindow, show_label: &str, quit_label: &str) -> Option<()> {
        let menu = Menu::new();
        let show = MenuItem::new(show_label, true, None);
        let quit = MenuItem::new(quit_label, true, None);
        if menu
            .append_items(&[&show, &PredefinedMenuItem::separator(), &quit])
            .is_err()
        {
            return None;
        }
        let show_id = show.id().clone();
        let quit_id = quit.id().clone();

        let template = cfg!(target_os = "macos");
        let rgba = if template { TEMPLATE_RGBA } else { ICON_RGBA };
        let icon = Icon::from_rgba(rgba.to_vec(), ICON_SIZE, ICON_SIZE).ok()?;
        let builder = TrayIcon::builder()
            .with_menu(Box::new(menu))
            .with_tooltip("Agent Harness")
            .with_menu_on_left_click(true);
        let builder = if template {
            builder.with_icon_templated(icon)
        } else {
            builder.with_icon(icon)
        };
        let tray = builder.build().ok()?;

        let weak = app.as_weak();
        MenuEvent::set_event_handler(Some(move |event: MenuEvent| {
            if event.id == quit_id {
                let _ = slint::quit_event_loop();
                return;
            }
            if event.id == show_id
                && let Some(app) = weak.upgrade()
            {
                reveal(&app);
            }
        }));

        // Left click on the icon (Windows) brings the window back.
        let weak = app.as_weak();
        TrayIconEvent::set_event_handler(Some(move |event: TrayIconEvent| {
            let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            else {
                return;
            };
            if let Some(app) = weak.upgrade() {
                reveal(&app);
            }
        }));

        tracing::info!("system tray installed");
        TRAY.with(|t| *t.borrow_mut() = Some(Tray { _icon: tray }));
        Some(())
    }

    /// Restyles the tray icon for the selected app-icon variant
    /// (设置 → 通用 → 应用图标). macOS uses the template glyph; Windows the
    /// coloured glyph.
    pub fn set_icon(variant: u8) {
        TRAY.with(|slot| {
            let guard = slot.borrow();
            let Some(tray) = guard.as_ref() else { return };
            let template = cfg!(target_os = "macos");
            let rgba = crate::app_icon::rgba(variant, ICON_SIZE, template);
            if let Ok(icon) = Icon::from_rgba(rgba, ICON_SIZE, ICON_SIZE) {
                if template {
                    let _ = tray._icon.set_icon_templated(Some(icon));
                } else {
                    let _ = tray._icon.set_icon(Some(icon));
                }
            }
        });
    }

    fn reveal(app: &crate::AppWindow) {
        app.window().set_minimized(false);
        let _ = app.show();
    }
}

#[cfg(not(any(target_os = "macos", target_os = "windows")))]
mod imp {
    /// Placeholder so call sites stay platform-independent (see module docs).
    pub struct Tray;

    pub fn install(
        _app: &crate::AppWindow,
        _show_label: &str,
        _quit_label: &str,
    ) -> Option<std::sync::Arc<Tray>> {
        tracing::debug!("system tray is not available on this platform");
        None
    }

    /// Linux has no tray; app-icon switching only updates the window icon.
    pub fn set_icon(_variant: u8) {}
}

pub use imp::{install, set_icon};

#[cfg(all(test, any(target_os = "macos", target_os = "windows")))]
mod tests {
    use super::imp::{ICON_RGBA, ICON_SIZE, TEMPLATE_RGBA};

    #[test]
    fn embedded_tray_icons_are_rgba_of_the_expected_size() {
        let expected = (ICON_SIZE * ICON_SIZE * 4) as usize;
        assert_eq!(ICON_RGBA.len(), expected, "tray-22.rgba is 22x22 RGBA");
        assert_eq!(
            TEMPLATE_RGBA.len(),
            expected,
            "tray-template-22.rgba is 22x22 RGBA"
        );
        // A template icon must be black with alpha (the system tints it).
        assert!(
            TEMPLATE_RGBA
                .as_chunks::<4>()
                .0
                .iter()
                .all(|px| px[0] == 0 && px[1] == 0 && px[2] == 0),
            "template pixels must be black"
        );
    }
}
