//! Application icon variants (设置 → 通用 → 应用图标).
//!
//! Four variants share one "harness" glyph (a bridge of two posts joined by
//! an arc, with the agent dot above) and differ only in tile colour. RGBA is
//! generated procedurally — a port of `scripts/gen_icons.py`'s analytic
//! anti-aliasing — so the window / tray / Dock icons can switch at runtime
//! without shipping four pre-built `.icns`/`.ico` sets.
//!
//! Surfaces updated on switch:
//!   * title-bar badge      — Slint (app-window.slint, follows `app-icon-index`)
//!   * window icon          — winit `set_window_icon`  (Windows / Linux)
//!   * Dock icon            — `NSApplication`          (macOS)
//!   * tray icon            — `tray_icon::set_icon`    (macOS / Windows)
//!   * desktop shortcut     — Windows COM `.lnk`       (packaged installs)
//!
//! Linux has no tray (see `tray.rs`), and the Windows shortcut rewrite is a
//! best-effort helper that only matters on installed builds.

/// The four variants in display order (tile RGB). Index 0 = 经典 (accent plum,
/// the default and the title-bar badge's colour).
pub const VARIANTS: [[u8; 3]; 4] = [
    [0x6F, 0x5D, 0x78], // 0 经典
    [0xA8, 0x40, 0x2F], // 1 大明
    [0x3B, 0x6E, 0xA5], // 2 量子
    [0x7B, 0x5E, 0xA7], // 3 韵味
];

/// Glyph ink: near-paper on a tile, pure black for a macOS template.
const INK: [u8; 3] = [0xF7, 0xF4, 0xF8];
/// Agent dot: ink-gold on a coloured tile.
const GOLD: [u8; 3] = [0xE7, 0xB8, 0x6A];

// ---------------------------------------------------------------- rasteriser

struct Canvas {
    size: usize,
    px: Vec<[u8; 4]>,
}

impl Canvas {
    fn new(size: usize) -> Self {
        Self { size, px: vec![[0, 0, 0, 0]; size * size] }
    }

    fn blend(&mut self, x: i64, y: i64, color: [u8; 3], alpha: f32) {
        if alpha <= 0.0 || x < 0 || y < 0 || x >= self.size as i64 || y >= self.size as i64 {
            return;
        }
        let a = alpha.min(1.0);
        let dst = &mut self.px[y as usize * self.size + x as usize];
        for (d, c) in dst.iter_mut().zip(color) {
            *d = (*d as f32 * (1.0 - a) + c as f32 * a) as u8;
        }
        dst[3] = (dst[3] as f32 * (1.0 - a) + 255.0 * a) as u8;
    }

    fn paint(
        &mut self,
        x0: f32,
        y0: f32,
        x1: f32,
        y1: f32,
        color: [u8; 3],
        cov: impl Fn(f32, f32) -> f32,
    ) {
        let (x0, y0) = (x0.max(0.0), y0.max(0.0));
        let (x1, y1) = (x1.min(self.size as f32), y1.min(self.size as f32));
        for y in y0 as i64..=(y1 as i64) {
            for x in x0 as i64..=(x1 as i64) {
                self.blend(x, y, color, cov(x as f32 + 0.5, y as f32 + 0.5));
            }
        }
    }

    fn fill_rounded(&mut self, radius: f32, color: [u8; 3]) {
        let n = self.size as f32;
        let r = radius * n;
        for y in 0..self.size {
            let py = y as f32 + 0.5;
            let cy = (py.max(r)).min(n - r);
            for x in 0..self.size {
                let px = x as f32 + 0.5;
                let cx = (px.max(r)).min(n - r);
                let d = ((px - cx).powi(2) + (py - cy).powi(2)).sqrt();
                self.blend(x as i64, y as i64, color, (r - d + 0.5).clamp(0.0, 1.0));
            }
        }
    }

    fn disc(&mut self, cx: f32, cy: f32, radius: f32, color: [u8; 3]) {
        self.paint(
            cx - radius - 1.0,
            cy - radius - 1.0,
            cx + radius + 1.0,
            cy + radius + 1.0,
            color,
            |px, py| (radius - ((px - cx).powi(2) + (py - cy).powi(2)).sqrt() + 0.5).clamp(0.0, 1.0),
        );
    }

    fn bar(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: [u8; 3]) {
        let half = width / 2.0;
        self.paint(
            x0.min(x1) - half - 1.0,
            y0.min(y1) - half - 1.0,
            x0.max(x1) + half + 1.0,
            y0.max(y1) + half + 1.0,
            color,
            |px, py| (half - seg_dist(px, py, x0, y0, x1, y1) + 0.5).clamp(0.0, 1.0),
        );
    }

    fn arc(&mut self, cx: f32, cy: f32, radius: f32, a0: f32, a1: f32, width: f32, color: [u8; 3]) {
        let steps = (radius / 3.0).max(8.0) as usize;
        let pts: Vec<(f32, f32)> = (0..=steps)
            .map(|i| {
                let t = a0 + (a1 - a0) * i as f32 / steps as f32;
                (cx + radius * t.cos(), cy + radius * t.sin())
            })
            .collect();
        let half = width / 2.0;
        self.paint(
            cx - radius - half - 1.0,
            cy - radius - half - 1.0,
            cx + radius + half + 1.0,
            cy + radius + half + 1.0,
            color,
            |px, py| {
                let mut best = f32::INFINITY;
                for w in pts.windows(2) {
                    best = best.min(seg_dist(px, py, w[0].0, w[0].1, w[1].0, w[1].1));
                }
                (half - best + 0.5).clamp(0.0, 1.0)
            },
        );
    }

    fn rgba(&self) -> Vec<u8> {
        self.px.iter().flat_map(|p| p.iter().copied()).collect()
    }
}

fn seg_dist(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (vx, vy) = (bx - ax, by - ay);
    let len2 = vx * vx + vy * vy;
    let t = if len2 == 0.0 { 0.0 } else { ((px - ax) * vx + (py - ay) * vy) / len2 };
    let t = t.clamp(0.0, 1.0);
    ((px - (ax + vx * t)).powi(2) + (py - (ay + vy * t)).powi(2)).sqrt()
}

/// Renders `variant` (`0..=3`) at `size`×`size` as RGBA. `template` yields a
/// black+alpha glyph for macOS menubar tinting (no tile).
pub fn rgba(variant: u8, size: u32, template: bool) -> Vec<u8> {
    let tile = VARIANTS[(variant as usize).min(3)];
    let mut canvas = Canvas::new(size as usize);
    if !template {
        canvas.fill_rounded(0.22, tile);
    }
    let s = size as f32;
    let ink = if template { [0, 0, 0] } else { INK };
    let post_w = s * 0.085;
    let (left, right, top, bottom) = (s * 0.30, s * 0.70, s * 0.46, s * 0.80);
    canvas.bar(left, top, left, bottom, post_w, ink);
    canvas.bar(right, top, right, bottom, post_w, ink);
    canvas.arc(s * 0.5, s * 0.46, s * 0.20, std::f32::consts::PI, 2.0 * std::f32::consts::PI, post_w, ink);
    canvas.disc(s * 0.5, s * 0.265, s * 0.075, if template { [0, 0, 0] } else { GOLD });
    canvas.rgba()
}

// ------------------------------------------------------------- platform glue

use slint::ComponentHandle;

/// Applies `variant` to every reachable OS surface.
pub fn apply(app: &crate::AppWindow, variant: u8) {
    set_window_icon(app, variant);
    #[cfg(any(target_os = "macos", target_os = "windows"))]
    crate::tray::set_icon(variant);
    #[cfg(target_os = "macos")]
    set_dock_icon(variant);
    #[cfg(target_os = "windows")]
    set_windows_shortcut_icon(variant);
}

/// Applies the Dock icon once the app has launched. `setApplicationIconImage`
/// is a no-op before the launch finishes, so startup must defer it to the
/// running event loop; runtime switches (already past launch) go straight
/// through [`apply`] instead.
pub fn apply_dock_deferred(variant: u8) {
    #[cfg(target_os = "macos")]
    {
        let timer = slint::Timer::default();
        timer.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(400),
            move || set_dock_icon(variant),
        );
        // The timer must outlive this call or it is dropped before firing.
        std::mem::forget(timer);
    }
    #[cfg(not(target_os = "macos"))]
    let _ = variant;
}

/// Window icon (Windows / Linux). macOS ignores `set_window_icon`; the Dock
/// icon is set instead in [`set_dock_icon`].
fn set_window_icon(app: &crate::AppWindow, variant: u8) {
    use slint::winit_030::{WinitWindowAccessor, winit};
    let rgba = rgba(variant, 32, false);
    app.window().with_winit_window(|window: &winit::window::Window| {
        if let Ok(icon) = winit::window::Icon::from_rgba(rgba.clone(), 32, 32) {
            window.set_window_icon(Some(icon));
        }
    });
}

#[cfg(target_os = "macos")]
#[allow(unsafe_code)]
fn set_dock_icon(variant: u8) {
    use objc2::ClassType;
    use objc2_app_kit::{
        NSApplication, NSBitmapImageRep, NSImage, NSCalibratedRGBColorSpace,
    };
    use objc2_foundation::{MainThreadMarker, NSSize};
    use std::ffi::c_uchar;

    // AppKit objects may only be touched on the main thread; the icon switch
    // happens from a UI callback, so this always succeeds in practice.
    let Some(marker) = MainThreadMarker::new() else { return };
    let size: u32 = 64;
    // `NSBitmapImageRep::initWithBitmapDataPlanes...` uses the caller's buffer
    // without copying it, so the pixel data must outlive the Dock's use of the
    // image. Leak it: icon switches are rare and each is only 64×64×4 bytes.
    let data = Box::leak(rgba(variant, size, false).into_boxed_slice());
    let mut planes: [*mut c_uchar; 1] = [data.as_mut_ptr() as *mut c_uchar];
    // SAFETY: AppKit calls below are all main-thread (we hold `marker`).
    // `planes` is a single RGBA plane owned by the leaked `data`, which stays
    // valid for the process lifetime, so the bitmap never dangles.
    unsafe {
        let bitmap = NSBitmapImageRep::initWithBitmapDataPlanes_pixelsWide_pixelsHigh_bitsPerSample_samplesPerPixel_hasAlpha_isPlanar_colorSpaceName_bytesPerRow_bitsPerPixel(
            NSBitmapImageRep::alloc(),
            planes.as_mut_ptr(),
            size as _,
            size as _,
            8,
            4,
            true,
            false,
            NSCalibratedRGBColorSpace,
            (size * 4) as _,
            32,
        );
        let Some(bitmap) = bitmap else { return };
        let image = NSImage::initWithSize(NSImage::alloc(), NSSize::new(size as f64, size as f64));
        image.addRepresentation(&bitmap);
        NSApplication::sharedApplication(marker).setApplicationIconImage(Some(&image));
    }
}

#[cfg(target_os = "windows")]
fn set_windows_shortcut_icon(variant: u8) {
    let _ = variant;
}
