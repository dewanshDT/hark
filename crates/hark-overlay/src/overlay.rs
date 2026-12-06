//! The on-screen overlay state machine: timers, word fades and button handling around a drawing
//! backend that creates its window on show and destroys it on hide.

use std::cell::RefCell;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use hark_config::Captions;
use slint::{Timer, TimerMode};

use crate::layout::{self, Plan};
use crate::model::{self, ButtonAction, ViewModel};
use crate::placement::Placement;
use crate::platform;
use crate::surface::{Draw, Pointer, Surface};
use crate::text::InterMeasure;
use crate::view::{OverlayAction, View};

#[cfg(target_os = "macos")]
fn new_surface() -> Box<dyn Surface> {
    Box::<crate::native::NativeSurface>::default()
}

#[cfg(all(windows, feature = "soft"))]
fn new_surface() -> Box<dyn Surface> {
    Box::<crate::winlayer::WinSurface>::default()
}

#[cfg(not(any(target_os = "macos", all(windows, feature = "soft"))))]
fn new_surface() -> Box<dyn Surface> {
    Box::<crate::slint_surface::SlintSurface>::default()
}

const FADE: Duration = Duration::from_millis(300);
const WORD_FADE: Duration = Duration::from_millis(250);
const WORD_FADE_TICK: Duration = Duration::from_millis(33);

/// Why the overlay could not start.
#[derive(Debug, thiserror::Error)]
pub enum OverlayError {
    /// Slint could not select its windowing backend.
    #[error("cannot start the overlay backend: {0}")]
    Backend(String),
    /// An overlay already exists in this process.
    #[error("an overlay already exists in this process")]
    AlreadyCreated,
    /// The event loop failed.
    #[error("overlay event loop failed: {0}")]
    EventLoop(String),
}

struct State {
    cfg: Captions,
    view: Option<View>,
    showing_original: bool,
    vm: ViewModel,
    plan: Plan,
    surface: Box<dyn Surface>,
    actions: mpsc::Sender<OverlayAction>,
    expiry: Timer,
    fade: Timer,
    words: Timer,
    word_seen: Vec<Instant>,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.borrow_mut().as_mut().map(f))
}

pub(crate) fn button_pressed(index: usize) {
    let action = with_state(|st| st.vm.action(index)).flatten();
    match action {
        Some(ButtonAction::Emit(a)) => {
            with_state(|st| {
                let _ = st.actions.send(a);
            });
        }
        Some(ButtonAction::ToggleOriginal) => {
            with_state(|st| {
                st.showing_original = !st.showing_original;
                st.expiry.stop();
                st.fade.stop();
                redraw(st, false);
            });
        }
        None => {}
    }
}

#[cfg_attr(not(any(target_os = "macos", windows)), allow(dead_code))]
pub(crate) fn pointer(event: Pointer, x: f32, y: f32) {
    // A window message can arrive while a draw holds the state; that event is not worth a panic.
    let clicked = STATE.with(|s| {
        let mut guard = s.try_borrow_mut().ok()?;
        guard.as_mut()?.surface.pointer(event, x, y)
    });
    if let Some(index) = clicked {
        button_pressed(index);
    }
}

fn destroy_window(st: &mut State) {
    st.expiry.stop();
    st.fade.stop();
    st.words.stop();
    // Closing a native window from inside the timer or event callback that asked for it
    // re-enters AppKit mid-dispatch; do it on the next loop turn, outside any borrow.
    if let Some(close) = st.surface.dismiss() {
        Timer::single_shot(Duration::ZERO, close);
    }
}

fn word_alpha(seen: &[Instant], index: usize) -> f32 {
    seen.get(index).map_or(1.0, |t| {
        (t.elapsed().as_secs_f32() / WORD_FADE.as_secs_f32()).clamp(0.0, 1.0)
    })
}

fn caption_words(view: &View) -> Option<usize> {
    match view {
        View::Listening { caption, .. } | View::Working { caption, .. } => {
            Some(caption.text.split_whitespace().count())
        }
        _ => None,
    }
}

fn track_words(st: &mut State, view: &View) {
    match caption_words(view) {
        Some(n) => {
            st.word_seen.truncate(n);
            st.word_seen.resize(n, Instant::now());
        }
        None => st.word_seen.clear(),
    }
}

fn fading_words(st: &State) -> bool {
    st.word_seen.iter().any(|t| t.elapsed() < WORD_FADE)
}

fn needs_ticks(st: &State) -> bool {
    (!st.surface.animates_words() && fading_words(st))
        || (st.surface.animates_pulses() && st.plan.pulses())
        || st.surface.is_fading()
}

fn start_ticks(st: &mut State) {
    st.words
        .start(TimerMode::Repeated, WORD_FADE_TICK, word_tick);
}

fn word_tick() {
    with_state(|st| {
        let seen = &st.word_seen;
        let alpha = |i: usize| word_alpha(seen, i);
        st.surface.refresh(&Draw {
            vm: &st.vm,
            plan: &st.plan,
            cfg: &st.cfg,
            alpha: &alpha,
        });
        if !needs_ticks(st) {
            st.words.stop();
        }
    });
}

fn redraw(st: &mut State, start_timers: bool) {
    let Some(view) = &st.view else {
        destroy_window(st);
        return;
    };
    let mut placement = Placement::from_config(&st.cfg);
    if let Some(screen) = platform::screen() {
        placement = placement.on_screen(screen);
    }
    st.vm = model::build_with(view, &st.cfg, st.showing_original, &InterMeasure, placement);
    st.plan = layout::layout(&st.vm, &st.cfg, &InterMeasure);
    let seen = &st.word_seen;
    let alpha = |i: usize| word_alpha(seen, i);
    st.surface.set_fading(false);
    let shown = st.surface.present(&Draw {
        vm: &st.vm,
        plan: &st.plan,
        cfg: &st.cfg,
        alpha: &alpha,
    });
    if !shown {
        return;
    }
    if needs_ticks(st) {
        start_ticks(st);
    }

    if start_timers && let Some(timeout) = st.vm.timeout {
        st.fade
            .start(TimerMode::SingleShot, timeout.saturating_sub(FADE), || {
                with_state(|st| {
                    st.surface.set_fading(true);
                    if needs_ticks(st) {
                        start_ticks(st);
                    }
                });
            });
        st.expiry.start(TimerMode::SingleShot, timeout, || {
            with_state(|st| {
                st.view = None;
                destroy_window(st);
                let _ = st.actions.send(OverlayAction::Expired);
            });
        });
    }
}

/// A `Send + Clone` handle to the overlay, usable from any thread.
#[derive(Clone, Debug, Default)]
pub struct OverlayHandle {
    _private: (),
}

impl OverlayHandle {
    fn run(&self, f: impl FnOnce(&mut State) + Send + 'static) {
        let queued = slint::invoke_from_event_loop(move || {
            with_state(f);
        });
        if let Err(e) = queued {
            tracing::warn!("overlay event loop is not running: {e}");
        }
    }

    /// Show `view`, creating the window if needed.
    pub fn set_view(&self, view: View) {
        self.run(move |st| {
            track_words(st, &view);
            st.view = Some(view);
            st.showing_original = false;
            st.expiry.stop();
            st.fade.stop();
            redraw(st, true);
        });
    }

    /// Runs `f` on the event loop right after the views queued so far have been drawn.
    pub fn after_draw(&self, f: impl FnOnce() + Send + 'static) {
        self.run(move |_| f());
    }

    /// Hide the overlay and destroy its window.
    pub fn hide(&self) {
        self.run(|st| {
            st.view = None;
            st.showing_original = false;
            st.word_seen.clear();
            destroy_window(st);
        });
    }

    /// Apply new `[captions]` settings to what is on screen.
    pub fn set_config(&self, cfg: Captions) {
        self.run(move |st| {
            st.cfg = cfg;
            if st.view.is_some() {
                redraw(st, false);
            }
        });
    }

    /// Stop the event loop that [`Overlay::run`] is running.
    pub fn quit(&self) {
        let _ = slint::invoke_from_event_loop(|| {
            let _ = slint::quit_event_loop();
        });
    }
}

/// The overlay. Create and run it on the main thread; drive it through [`OverlayHandle`].
pub struct Overlay {
    actions: Option<mpsc::Receiver<OverlayAction>>,
}

impl Overlay {
    /// Select the Slint backend and set up the overlay. Call on the main thread, once.
    pub fn new(cfg: Captions) -> Result<Self, OverlayError> {
        if STATE.with(|s| s.borrow().is_some()) {
            return Err(OverlayError::AlreadyCreated);
        }
        slint::BackendSelector::new()
            .backend_name("winit".into())
            .renderer_name("software".into())
            .select()
            .map_err(|e| OverlayError::Backend(e.to_string()))?;
        let (tx, rx) = mpsc::channel();
        STATE.with(|s| {
            *s.borrow_mut() = Some(State {
                cfg,
                view: None,
                showing_original: false,
                vm: ViewModel::default(),
                plan: Plan::default(),
                surface: new_surface(),
                actions: tx,
                expiry: Timer::default(),
                fade: Timer::default(),
                words: Timer::default(),
                word_seen: Vec::new(),
            });
        });
        Ok(Self { actions: Some(rx) })
    }

    /// A handle for other threads.
    pub fn handle(&self) -> OverlayHandle {
        OverlayHandle::default()
    }

    /// User actions (button presses, expiry of timed views). The receiver can move to another
    /// thread; returns `None` after the first call.
    pub fn take_actions(&mut self) -> Option<mpsc::Receiver<OverlayAction>> {
        self.actions.take()
    }

    /// Run the event loop until [`OverlayHandle::quit`]. Windows are created and destroyed as
    /// views come and go; nothing is on screen while idle.
    pub fn run(&self) -> Result<(), OverlayError> {
        slint::run_event_loop_until_quit().map_err(|e| OverlayError::EventLoop(e.to_string()))
    }
}
