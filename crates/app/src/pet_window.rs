//! Desktop pet window controller (docs/ui-spec.md §3).
//!
//! The window itself is a Slint component (`ui/pet-window.slint`) that cuts
//! frames out of the pack's sprite sheet with `source-clip-*`. This module
//! owns the animation clock and the "which state is the agent in" mapping.
//!
//! Threading: Slint components are `!Send`, so the window lives in a
//! thread-local on the UI thread; the animation clock is a background thread
//! that reads the shared state and pushes frame updates through
//! `slint::invoke_from_event_loop`.

use std::cell::RefCell;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

use ah_domain::{PetPack, PetState};
use slint::ComponentHandle;

/// Called with the window's new physical position after a drag.
type MovedCallback = std::rc::Rc<dyn Fn(i32, i32)>;

/// Text shown in the bubble for each state (localised by the caller).
#[derive(Clone, Copy)]
pub struct PetLabels {
    pub idle: &'static str,
    pub thinking: &'static str,
    pub working: &'static str,
    pub waiting: &'static str,
    pub done: &'static str,
    pub error: &'static str,
}

impl PetLabels {
    fn for_state(self, state: PetState) -> &'static str {
        match state {
            PetState::Idle => self.idle,
            PetState::Thinking => self.thinking,
            PetState::Working => self.working,
            PetState::Waiting => self.waiting,
            PetState::Done => self.done,
            PetState::Error => self.error,
        }
    }
}

/// Window title used to find the pet window in the native window manager.
const PET_WINDOW_TITLE: &str = "Agent Harness Pet";

struct Anim {
    pack: PetPack,
    state: PetState,
    frame: u32,
}

static ANIM: OnceLock<Mutex<Option<Anim>>> = OnceLock::new();

fn anim() -> &'static Mutex<Option<Anim>> {
    ANIM.get_or_init(|| Mutex::new(None))
}

thread_local! {
    /// Called when the user closes the pet window (wiring persists the choice).
    static ON_CLOSE: RefCell<Option<Box<dyn Fn()>>> = const { RefCell::new(None) };
    /// Called when a drag ends with the window's new physical position.
    static ON_MOVED: RefCell<Option<MovedCallback>> = const { RefCell::new(None) };
    /// The live window; `None` when the pet is hidden.
    static WINDOW: RefCell<Option<crate::PetWindow>> = const { RefCell::new(None) };
    static LABELS: RefCell<PetLabels> = const {
        RefCell::new(PetLabels {
            idle: "Idle",
            thinking: "Thinking",
            working: "Working",
            waiting: "Waiting",
            done: "Done",
            error: "Error",
        })
    };
}

/// Rounds a pointer delta to whole physical pixels for `set_position`.
#[allow(clippy::cast_possible_truncation)]
fn round_i32(value: f32) -> i32 {
    value.round() as i32
}

/// Shows (or re-shows) the pet window for `pack`. Must run on the UI thread.
pub fn show(
    pack: PetPack,
    labels: PetLabels,
    position: Option<(i32, i32)>,
    on_close: Box<dyn Fn()>,
    on_moved: MovedCallback,
) {
    LABELS.with(|cell| *cell.borrow_mut() = labels);
    ON_CLOSE.with(|cell| *cell.borrow_mut() = Some(on_close));
    ON_MOVED.with(|cell| *cell.borrow_mut() = Some(on_moved));
    WINDOW.with(|slot| {
        let mut slot = slot.borrow_mut();
        let window = slot.get_or_insert_with(|| {
            let window = crate::PetWindow::new().expect("failed to create pet window");
            let weak = window.as_weak();
            window.on_close_requested(move || {
                if let Some(window) = weak.upgrade() {
                    let _ = window.hide();
                }
                let callback = ON_CLOSE.with(|cell| cell.borrow_mut().take());
                if let Some(callback) = callback {
                    callback();
                }
            });
            let weak = window.as_weak();
            window.on_dragged(move |dx: f32, dy: f32| {
                let Some(window) = weak.upgrade() else { return };
                let position = window.window().position();
                let next = slint::PhysicalPosition::new(
                    position.x + round_i32(dx),
                    position.y + round_i32(dy),
                );
                window.window().set_position(next);
                let callback = ON_MOVED.with(|cell| cell.borrow().clone());
                if let Some(callback) = callback {
                    callback(next.x, next.y);
                }
            });
            window
        });
        let frame_size = f32::from(u16::try_from(pack.manifest.frame_width).unwrap_or(128));
        window.set_frame_size(frame_size);
        window.set_sheet(slint::Image::load_from_path(&pack.sheet).unwrap_or_default());
        if let Some((x, y)) = position {
            window
                .window()
                .set_position(slint::PhysicalPosition::new(x, y));
        }
        window.set_status(labels.for_state(PetState::Idle).into());
        window.set_clip_x(0);
        window.set_clip_y(0);
        let _ = window.show();
        // Slint has no always-on-top API; raise the window through the native
        // window manager by its title (see `platform`). The NSWindow is only
        // registered a moment after `show()`, so retry on the UI thread.
        crate::platform::set_always_on_top(PET_WINDOW_TITLE);
        for delay in [200_u64, 800] {
            slint::Timer::single_shot(Duration::from_millis(delay), || {
                crate::platform::set_always_on_top(PET_WINDOW_TITLE);
            });
        }
    });

    *anim().lock().expect("pet anim") = Some(Anim {
        pack,
        state: PetState::Idle,
        frame: 0,
    });
    start_clock();
}

/// Updates the agent state (idle/working/…) shown by the pet.
pub fn set_state(state: PetState) {
    let Ok(mut slot) = anim().lock() else { return };
    let Some(anim) = slot.as_mut() else { return };
    if anim.state != state {
        anim.state = state;
        anim.frame = 0;
        let labels = LABELS.with(|cell| *cell.borrow());
        let text = labels.for_state(state).to_owned();
        let _ = slint::invoke_from_event_loop(move || {
            WINDOW.with(|slot| {
                if let Some(window) = slot.borrow().as_ref() {
                    window.set_status(text.into());
                }
            });
        });
    }
}

/// Hides the pet window and stops the animation clock.
pub fn hide() {
    *anim().lock().expect("pet anim") = None;
    WINDOW.with(|slot| {
        if let Some(window) = slot.borrow_mut().take() {
            let _ = window.hide();
        }
    });
}

/// Starts the animation thread once; it advances one frame per tick.
fn start_clock() {
    static STARTED: OnceLock<()> = OnceLock::new();
    if STARTED.set(()).is_err() {
        return;
    }
    std::thread::spawn(|| {
        loop {
            std::thread::sleep(Duration::from_millis(80));
            advance();
        }
    });
}

fn advance() {
    let Ok(mut slot) = anim().lock() else { return };
    let Some(anim) = slot.as_mut() else { return };
    let Some(frames) = anim.pack.frames(anim.state) else {
        return;
    };
    if frames.frames == 0 {
        return;
    }
    // 80 ms tick: advance roughly `fps / 12.5` frames, at least one per tick
    // so slow animations still play.
    let step = frames.fps * 80 / 1000;
    anim.frame = (anim.frame + step.max(1)) % frames.frames;
    let frame = anim.frame;
    let row = frames.row;
    let frame_w = anim.pack.manifest.frame_width;
    let frame_h = anim.pack.manifest.frame_height;
    let _ = slint::invoke_from_event_loop(move || {
        WINDOW.with(|slot| {
            if let Some(window) = slot.borrow().as_ref() {
                window.set_clip_x(i32::try_from(frame * frame_w).unwrap_or(0));
                window.set_clip_y(i32::try_from(row * frame_h).unwrap_or(0));
            }
        });
    });
}
