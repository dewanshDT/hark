//! The on-screen overlay: a Slint window created on show and destroyed on hide.

use std::cell::RefCell;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use hark_config::Captions;
use slint::{ComponentHandle, LogicalPosition, Timer, TimerMode};

use crate::model::{self, ButtonAction, ViewModel};
use crate::placement;
use crate::platform;
use crate::text::InterMeasure;
use crate::ui::{self, OverlayWindow};
use crate::view::{OverlayAction, View};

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
    window: Option<OverlayWindow>,
    actions: mpsc::Sender<OverlayAction>,
    expiry: Timer,
    fade: Timer,
    words: Timer,
    word_seen: Vec<Instant>,
    visible: bool,
    size: (f32, f32),
    interactive: bool,
}

thread_local! {
    static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
}

fn with_state<R>(f: impl FnOnce(&mut State) -> R) -> Option<R> {
    STATE.with(|s| s.borrow_mut().as_mut().map(f))
}

fn create_window() -> Option<OverlayWindow> {
    let ui = OverlayWindow::new().ok()?;
    ui.on_button_clicked(|index| {
        let action = with_state(|st| st.vm.action(usize::try_from(index).ok()?)).flatten();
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
    });
    Some(ui)
}

fn destroy_window(st: &mut State) {
    st.expiry.stop();
    st.fade.stop();
    st.words.stop();
    st.visible = false;
    if let Some(ui) = st.window.take() {
        // Hiding and dropping a native window from inside the timer or event callback that asked
        // for it re-enters AppKit mid-dispatch; do it on the next loop turn, outside any borrow.
        Timer::single_shot(Duration::ZERO, move || {
            let _ = ui.hide();
            drop(ui);
        });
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

fn word_tick() {
    with_state(|st| {
        if let Some(ui) = &st.window {
            let seen = &st.word_seen;
            ui::apply(ui, &st.vm, &st.cfg, &|i| word_alpha(seen, i));
        }
        if !fading_words(st) {
            st.words.stop();
        }
    });
}

fn place(ui: &OverlayWindow, size: (f32, f32), cfg: &Captions) {
    if let Some(screen) = platform::screen() {
        let (x, y) = placement::position(screen, size, cfg);
        ui.window().set_position(LogicalPosition::new(x, y));
    }
}

fn redraw(st: &mut State, start_timers: bool) {
    let Some(view) = &st.view else {
        destroy_window(st);
        return;
    };
    st.vm = model::build(view, &st.cfg, st.showing_original, &InterMeasure);
    if st.window.is_none() {
        st.window = create_window();
        st.visible = false;
    }
    let Some(ui) = &st.window else {
        tracing::warn!("cannot create the overlay window");
        return;
    };
    ui.set_fading(false);
    let seen = &st.word_seen;
    ui::apply(ui, &st.vm, &st.cfg, &|i| word_alpha(seen, i));
    let mut size = ui::fit(ui);
    let interactive = st.vm.interactive();
    if !st.visible {
        let sized = size.0 > 0.0 && size.1 > 0.0;
        if sized {
            place(ui, size, &st.cfg);
        }
        if ui.show().is_err() {
            tracing::warn!("cannot show the overlay window");
            return;
        }
        if !sized {
            size = ui::fit(ui);
            place(ui, size, &st.cfg);
        }
        platform::configure(ui.window(), interactive);
        st.visible = true;
        st.size = size;
        st.interactive = interactive;
    } else {
        if size != st.size {
            place(ui, size, &st.cfg);
            st.size = size;
        }
        if interactive != st.interactive {
            platform::configure(ui.window(), interactive);
            st.interactive = interactive;
        }
    }
    if fading_words(st) {
        st.words
            .start(TimerMode::Repeated, WORD_FADE_TICK, word_tick);
    }

    if start_timers && let Some(timeout) = st.vm.timeout {
        st.fade
            .start(TimerMode::SingleShot, timeout.saturating_sub(FADE), || {
                with_state(|st| {
                    if let Some(ui) = &st.window {
                        ui.set_fading(true);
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
                window: None,
                actions: tx,
                expiry: Timer::default(),
                fade: Timer::default(),
                words: Timer::default(),
                word_seen: Vec::new(),
                visible: false,
                size: (0.0, 0.0),
                interactive: false,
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
