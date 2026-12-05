//! The dictation session state machine.
//!
//! Pure: events come in with an explicit `now` (any monotonic offset), effects go out. The
//! caller owns the mic, the models, the timers and the text insertion, and reports what
//! happened back as events. Call [`Machine::step`] with [`Event::Tick`] at or after
//! [`Machine::next_deadline`] to expire timed states.
//!
//! ```text
//! Idle -> Listening{warming} -> Finishing -> Cleaning -> Inserted -> Idle      (after = insert)
//!                                                     \-> Ready -> Inserted/Idle (after = review)
//! Listening/Finishing/Cleaning --esc--> Cancelled -> Idle
//! (empty transcript) -> NothingHeard -> Idle        (any failure) -> Error -> Idle
//! ```

use std::time::Duration;

use serde::{Deserialize, Serialize};

/// Whether the shortcut key is held to talk or pressed to start and stop.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShortcutMode {
    /// Listen while the key is down.
    #[default]
    Hold,
    /// First press starts, second press stops.
    Toggle,
}

/// What happens to a finished transcript.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterMode {
    /// Insert right away, with an undo window.
    #[default]
    Insert,
    /// Wait: the shortcut inserts, esc discards.
    Review,
}

/// What went wrong.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, thiserror::Error)]
#[serde(rename_all = "snake_case")]
pub enum ErrorKind {
    /// The OS refused microphone access.
    #[error("microphone access was denied")]
    MicDenied,
    /// No usable microphone.
    #[error("no microphone available")]
    MicUnavailable,
    /// A speech or cleanup model failed to load.
    #[error("a model failed to load")]
    ModelLoad,
    /// The engine failed while transcribing.
    #[error("transcription failed")]
    Transcription,
    /// Inserting text into the focused app failed.
    #[error("could not insert the text")]
    Insert,
}

/// Behaviour knobs of the machine.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SessionConfig {
    /// Hold or toggle.
    pub shortcut: ShortcutMode,
    /// Insert right away or review first.
    pub after: AfterMode,
    /// How long undo stays available after an insert.
    pub undo_window: Duration,
    /// How long hints and errors stay up before returning to idle.
    pub hint_duration: Duration,
    /// Whether a cleanup pass runs between transcript and delivery.
    pub cleanup: bool,
}

impl Default for SessionConfig {
    fn default() -> Self {
        Self {
            shortcut: ShortcutMode::Hold,
            after: AfterMode::Insert,
            undo_window: Duration::from_secs(5),
            hint_duration: Duration::from_millis(2500),
            cleanup: false,
        }
    }
}

/// Current state. Timed states carry the time they end.
#[derive(Debug, Clone, PartialEq)]
pub enum State {
    /// Nothing happening.
    Idle,
    /// Mic open. `warming` means the model is still loading and audio is being buffered.
    Listening {
        /// The model is not ready yet.
        warming: bool,
    },
    /// Key released, mic closed, the engine is finishing the last chunk.
    Finishing,
    /// The cleanup model is tidying the transcript.
    Cleaning,
    /// Text was inserted; undo is available until `until`.
    Inserted {
        /// End of the undo window.
        until: Duration,
    },
    /// Review mode: text is waiting for the shortcut (insert) or esc (discard).
    Ready {
        /// The text to insert.
        text: String,
    },
    /// The transcript was empty; a hint is showing until `until`.
    NothingHeard {
        /// End of the hint.
        until: Duration,
    },
    /// The user cancelled; nothing was kept.
    Cancelled {
        /// End of the hint.
        until: Duration,
    },
    /// Something failed; the message shows until `until`.
    Error {
        /// What failed.
        kind: ErrorKind,
        /// End of the message.
        until: Duration,
    },
}

/// Payload-free label of a [`State`], for status reporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StateKind {
    /// See [`State::Idle`].
    Idle,
    /// See [`State::Listening`].
    Listening,
    /// See [`State::Finishing`].
    Finishing,
    /// See [`State::Cleaning`].
    Cleaning,
    /// See [`State::Inserted`].
    Inserted,
    /// See [`State::Ready`].
    Ready,
    /// See [`State::NothingHeard`].
    NothingHeard,
    /// See [`State::Cancelled`].
    Cancelled,
    /// See [`State::Error`].
    Error,
}

impl State {
    /// The payload-free label.
    pub fn kind(&self) -> StateKind {
        match self {
            State::Idle => StateKind::Idle,
            State::Listening { .. } => StateKind::Listening,
            State::Finishing => StateKind::Finishing,
            State::Cleaning => StateKind::Cleaning,
            State::Inserted { .. } => StateKind::Inserted,
            State::Ready { .. } => StateKind::Ready,
            State::NothingHeard { .. } => StateKind::NothingHeard,
            State::Cancelled { .. } => StateKind::Cancelled,
            State::Error { .. } => StateKind::Error,
        }
    }

    fn deadline(&self) -> Option<Duration> {
        match self {
            State::Inserted { until }
            | State::NothingHeard { until }
            | State::Cancelled { until }
            | State::Error { until, .. } => Some(*until),
            _ => None,
        }
    }
}

/// Something that happened.
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    /// The shortcut key went down.
    KeyDown,
    /// The shortcut key went up.
    KeyUp,
    /// Esc was pressed.
    Esc,
    /// Insert this existing text now, as if a dictation had produced it.
    Paste(String),
    /// The speech model finished loading.
    ModelLoaded,
    /// The speech model was unloaded to save memory.
    ModelUnloaded,
    /// The engine produced the final text (possibly empty).
    Transcribed(String),
    /// The cleanup pass finished; the text is the one to use (the raw text if it was rejected).
    Cleaned(String),
    /// A step failed.
    Failed(ErrorKind),
    /// Time passed; expires timed states.
    Tick,
}

/// A short message for the overlay.
#[derive(Debug, Clone, PartialEq)]
pub enum Toast {
    /// The model is still loading; audio is being buffered.
    Warming,
    /// Text inserted; esc undoes it.
    Inserted,
    /// Review mode: the shortcut inserts, esc discards.
    Review,
    /// Nothing was heard.
    NothingHeard,
    /// Dictation was cancelled.
    Cancelled,
    /// Something failed.
    Error(ErrorKind),
}

/// Something the caller must do.
#[derive(Debug, Clone, PartialEq)]
pub enum Effect {
    /// Open the mic and start the capture/VAD/transcription pipeline.
    StartMic,
    /// Close the mic.
    StopMic,
    /// Start loading the speech model.
    LoadModel,
    /// Flush the VAD, finish the last chunk and report [`Event::Transcribed`].
    FinishTranscription,
    /// Drop buffered audio and in-flight work; keep nothing.
    CancelTranscription,
    /// Run cleanup on this text and report [`Event::Cleaned`].
    StartCleanup(String),
    /// Insert this text into the focused app.
    Insert(String),
    /// Undo the last insert.
    Undo,
    /// Show a message in the overlay.
    ShowToast(Toast),
    /// Remove the message.
    ClearToast,
}

/// The state machine.
#[derive(Debug, Clone)]
pub struct Machine {
    cfg: SessionConfig,
    state: State,
    model_ready: bool,
}

impl Machine {
    /// A machine in [`State::Idle`]. `model_ready` says whether the speech model is loaded.
    pub fn new(cfg: SessionConfig, model_ready: bool) -> Self {
        Self {
            cfg,
            state: State::Idle,
            model_ready,
        }
    }

    /// Current state.
    pub fn state(&self) -> &State {
        &self.state
    }

    /// When the next [`Event::Tick`] is needed, if a timed state is active.
    pub fn next_deadline(&self) -> Option<Duration> {
        self.state.deadline()
    }

    /// Replaces the config (applies from the next session).
    pub fn set_config(&mut self, cfg: SessionConfig) {
        self.cfg = cfg;
    }

    /// Feeds an event and returns the effects to perform, in order.
    pub fn step(&mut self, event: Event, now: Duration) -> Vec<Effect> {
        match event {
            Event::ModelLoaded => self.model_loaded(),
            Event::ModelUnloaded => {
                self.model_ready = false;
                vec![]
            }
            Event::KeyDown => self.key_down(now),
            Event::KeyUp => self.key_up(),
            Event::Esc => self.esc(now),
            Event::Paste(text) => self.paste(text, now),
            Event::Transcribed(text) => self.transcribed(text, now),
            Event::Cleaned(text) => self.cleaned(text, now),
            Event::Failed(kind) => self.failed(kind, now),
            Event::Tick => self.tick(now),
        }
    }

    fn model_loaded(&mut self) -> Vec<Effect> {
        self.model_ready = true;
        match self.state {
            State::Listening { warming: true } => {
                self.state = State::Listening { warming: false };
                vec![Effect::ClearToast]
            }
            _ => vec![],
        }
    }

    fn key_down(&mut self, now: Duration) -> Vec<Effect> {
        match &self.state {
            State::Listening { .. } if self.cfg.shortcut == ShortcutMode::Toggle => self.finish(),
            State::Listening { .. } | State::Finishing | State::Cleaning => vec![],
            State::Ready { text } => {
                let text = text.clone();
                let mut effects = vec![Effect::Insert(text), Effect::ClearToast];
                effects.extend(self.after_insert(now));
                effects
            }
            State::Idle
            | State::Inserted { .. }
            | State::NothingHeard { .. }
            | State::Cancelled { .. }
            | State::Error { .. } => self.start(),
        }
    }

    fn paste(&mut self, text: String, now: Duration) -> Vec<Effect> {
        match self.state {
            State::Idle
            | State::Inserted { .. }
            | State::NothingHeard { .. }
            | State::Cancelled { .. }
            | State::Error { .. }
                if !text.trim().is_empty() =>
            {
                let mut effects = vec![Effect::ClearToast, Effect::Insert(text)];
                effects.extend(self.after_insert(now));
                effects
            }
            _ => vec![],
        }
    }

    fn start(&mut self) -> Vec<Effect> {
        let warming = !self.model_ready;
        self.state = State::Listening { warming };
        let mut effects = vec![Effect::ClearToast];
        if warming {
            effects.push(Effect::LoadModel);
            effects.push(Effect::ShowToast(Toast::Warming));
        }
        effects.push(Effect::StartMic);
        effects
    }

    fn key_up(&mut self) -> Vec<Effect> {
        match self.state {
            State::Listening { .. } if self.cfg.shortcut == ShortcutMode::Hold => self.finish(),
            _ => vec![],
        }
    }

    fn finish(&mut self) -> Vec<Effect> {
        self.state = State::Finishing;
        vec![
            Effect::StopMic,
            Effect::ClearToast,
            Effect::FinishTranscription,
        ]
    }

    fn esc(&mut self, now: Duration) -> Vec<Effect> {
        match self.state {
            State::Listening { .. } => {
                self.cancelled(now, vec![Effect::StopMic, Effect::CancelTranscription])
            }
            State::Finishing | State::Cleaning => {
                self.cancelled(now, vec![Effect::CancelTranscription])
            }
            State::Ready { .. } => {
                self.state = State::Idle;
                vec![Effect::ClearToast]
            }
            State::Inserted { .. } => {
                self.state = State::Idle;
                vec![Effect::Undo, Effect::ClearToast]
            }
            _ => vec![],
        }
    }

    fn cancelled(&mut self, now: Duration, mut effects: Vec<Effect>) -> Vec<Effect> {
        self.state = State::Cancelled {
            until: now + self.cfg.hint_duration,
        };
        effects.push(Effect::ShowToast(Toast::Cancelled));
        effects
    }

    fn transcribed(&mut self, text: String, now: Duration) -> Vec<Effect> {
        if self.state != State::Finishing {
            return vec![];
        }
        if text.trim().is_empty() {
            return self.nothing_heard(now);
        }
        if self.cfg.cleanup {
            self.state = State::Cleaning;
            return vec![Effect::StartCleanup(text)];
        }
        self.deliver(text, now)
    }

    fn cleaned(&mut self, text: String, now: Duration) -> Vec<Effect> {
        if self.state != State::Cleaning {
            return vec![];
        }
        if text.trim().is_empty() {
            return self.nothing_heard(now);
        }
        self.deliver(text, now)
    }

    fn nothing_heard(&mut self, now: Duration) -> Vec<Effect> {
        self.state = State::NothingHeard {
            until: now + self.cfg.hint_duration,
        };
        vec![Effect::ShowToast(Toast::NothingHeard)]
    }

    fn deliver(&mut self, text: String, now: Duration) -> Vec<Effect> {
        match self.cfg.after {
            AfterMode::Insert => {
                let mut effects = vec![Effect::Insert(text)];
                effects.extend(self.after_insert(now));
                effects
            }
            AfterMode::Review => {
                self.state = State::Ready { text };
                vec![Effect::ShowToast(Toast::Review)]
            }
        }
    }

    fn after_insert(&mut self, now: Duration) -> Vec<Effect> {
        if self.cfg.undo_window.is_zero() {
            self.state = State::Idle;
            vec![]
        } else {
            self.state = State::Inserted {
                until: now + self.cfg.undo_window,
            };
            vec![Effect::ShowToast(Toast::Inserted)]
        }
    }

    fn failed(&mut self, kind: ErrorKind, now: Duration) -> Vec<Effect> {
        let mut effects = match self.state {
            State::Idle => return vec![],
            State::Listening { .. } => vec![Effect::StopMic, Effect::CancelTranscription],
            State::Finishing | State::Cleaning => vec![Effect::CancelTranscription],
            _ => vec![],
        };
        self.state = State::Error {
            kind,
            until: now + self.cfg.hint_duration,
        };
        effects.push(Effect::ShowToast(Toast::Error(kind)));
        effects
    }

    fn tick(&mut self, now: Duration) -> Vec<Effect> {
        match self.state.deadline() {
            Some(until) if now >= until => {
                self.state = State::Idle;
                vec![Effect::ClearToast]
            }
            _ => vec![],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn secs(s: u64) -> Duration {
        Duration::from_secs(s)
    }

    fn machine(after: AfterMode, cleanup: bool, ready: bool) -> Machine {
        Machine::new(
            SessionConfig {
                after,
                cleanup,
                ..SessionConfig::default()
            },
            ready,
        )
    }

    fn dictate(m: &mut Machine, text: &str) {
        m.step(Event::KeyDown, secs(0));
        m.step(Event::KeyUp, secs(1));
        m.step(Event::Transcribed(text.into()), secs(2));
    }

    #[test]
    fn insert_right_away_with_undo_window() {
        let mut m = machine(AfterMode::Insert, false, true);
        assert_eq!(
            m.step(Event::KeyDown, secs(0)),
            vec![Effect::ClearToast, Effect::StartMic]
        );
        assert_eq!(m.state(), &State::Listening { warming: false });
        assert_eq!(
            m.step(Event::KeyUp, secs(1)),
            vec![
                Effect::StopMic,
                Effect::ClearToast,
                Effect::FinishTranscription
            ]
        );
        assert_eq!(m.state(), &State::Finishing);
        let fx = m.step(Event::Transcribed("Hello there.".into()), secs(2));
        assert_eq!(
            fx,
            vec![
                Effect::Insert("Hello there.".into()),
                Effect::ShowToast(Toast::Inserted)
            ]
        );
        assert_eq!(m.state(), &State::Inserted { until: secs(7) });
        assert_eq!(m.next_deadline(), Some(secs(7)));
        assert!(m.step(Event::Tick, secs(6)).is_empty());
        assert_eq!(m.step(Event::Tick, secs(7)), vec![Effect::ClearToast]);
        assert_eq!(m.state(), &State::Idle);
    }

    #[test]
    fn esc_in_undo_window_undoes() {
        let mut m = machine(AfterMode::Insert, false, true);
        dictate(&mut m, "hi");
        assert_eq!(
            m.step(Event::Esc, secs(3)),
            vec![Effect::Undo, Effect::ClearToast]
        );
        assert_eq!(m.state(), &State::Idle);
    }

    #[test]
    fn warming_buffers_until_model_loads() {
        let mut m = machine(AfterMode::Insert, false, false);
        let fx = m.step(Event::KeyDown, secs(0));
        assert_eq!(
            fx,
            vec![
                Effect::ClearToast,
                Effect::LoadModel,
                Effect::ShowToast(Toast::Warming),
                Effect::StartMic
            ]
        );
        assert_eq!(m.state(), &State::Listening { warming: true });
        assert_eq!(
            m.step(Event::ModelLoaded, secs(1)),
            vec![Effect::ClearToast]
        );
        assert_eq!(m.state(), &State::Listening { warming: false });
    }

    #[test]
    fn release_while_warming_still_finishes() {
        let mut m = machine(AfterMode::Insert, false, false);
        m.step(Event::KeyDown, secs(0));
        m.step(Event::KeyUp, secs(1));
        assert_eq!(m.state(), &State::Finishing);
        m.step(Event::ModelLoaded, secs(2));
        assert_eq!(m.state(), &State::Finishing);
    }

    #[test]
    fn unloaded_model_warms_next_session() {
        let mut m = machine(AfterMode::Insert, false, true);
        m.step(Event::ModelUnloaded, secs(0));
        m.step(Event::KeyDown, secs(1));
        assert_eq!(m.state(), &State::Listening { warming: true });
    }

    #[test]
    fn review_mode_inserts_on_key_and_discards_on_esc() {
        let mut m = machine(AfterMode::Review, false, true);
        dictate(&mut m, "draft");
        assert_eq!(
            m.state(),
            &State::Ready {
                text: "draft".into()
            }
        );
        let fx = m.step(Event::KeyDown, secs(3));
        assert_eq!(
            fx,
            vec![
                Effect::Insert("draft".into()),
                Effect::ClearToast,
                Effect::ShowToast(Toast::Inserted)
            ]
        );
        assert_eq!(m.state(), &State::Inserted { until: secs(8) });

        let mut m = machine(AfterMode::Review, false, true);
        dictate(&mut m, "draft");
        assert_eq!(m.step(Event::Esc, secs(3)), vec![Effect::ClearToast]);
        assert_eq!(m.state(), &State::Idle);
    }

    #[test]
    fn cleanup_stage_sits_between_transcript_and_insert() {
        let mut m = machine(AfterMode::Insert, true, true);
        dictate(&mut m, "um hi");
        assert_eq!(m.state(), &State::Cleaning);
        let fx = m.step(Event::Cleaned("Hi.".into()), secs(3));
        assert_eq!(fx[0], Effect::Insert("Hi.".into()));
    }

    #[test]
    fn cleanup_stage_skipped_when_disabled() {
        let mut m = machine(AfterMode::Insert, false, true);
        dictate(&mut m, "um hi");
        assert_eq!(m.state(), &State::Inserted { until: secs(7) });
    }

    #[test]
    fn esc_while_listening_keeps_nothing() {
        let mut m = machine(AfterMode::Insert, false, true);
        m.step(Event::KeyDown, secs(0));
        let fx = m.step(Event::Esc, secs(1));
        assert_eq!(
            fx,
            vec![
                Effect::StopMic,
                Effect::CancelTranscription,
                Effect::ShowToast(Toast::Cancelled)
            ]
        );
        assert!(matches!(m.state(), State::Cancelled { .. }));
        assert!(
            m.step(Event::Transcribed("late".into()), secs(2))
                .is_empty()
        );
        m.step(Event::Tick, secs(10));
        assert_eq!(m.state(), &State::Idle);
    }

    #[test]
    fn esc_while_cleaning_cancels() {
        let mut m = machine(AfterMode::Insert, true, true);
        dictate(&mut m, "hi");
        assert_eq!(
            m.step(Event::Esc, secs(3)),
            vec![
                Effect::CancelTranscription,
                Effect::ShowToast(Toast::Cancelled)
            ]
        );
        assert!(m.step(Event::Cleaned("late".into()), secs(4)).is_empty());
    }

    #[test]
    fn empty_transcript_is_nothing_heard() {
        let mut m = machine(AfterMode::Insert, true, true);
        dictate(&mut m, "   ");
        assert!(matches!(m.state(), State::NothingHeard { .. }));
        m.step(Event::Tick, secs(10));
        assert_eq!(m.state(), &State::Idle);
    }

    #[test]
    fn errors_stop_the_mic_and_expire() {
        let mut m = machine(AfterMode::Insert, false, true);
        m.step(Event::KeyDown, secs(0));
        let fx = m.step(Event::Failed(ErrorKind::MicDenied), secs(1));
        assert_eq!(
            fx,
            vec![
                Effect::StopMic,
                Effect::CancelTranscription,
                Effect::ShowToast(Toast::Error(ErrorKind::MicDenied))
            ]
        );
        assert_eq!(m.state().kind(), StateKind::Error);
        m.step(Event::Tick, secs(5));
        assert_eq!(m.state(), &State::Idle);
        assert!(
            m.step(Event::Failed(ErrorKind::ModelLoad), secs(6))
                .is_empty()
        );
    }

    #[test]
    fn toggle_mode_starts_and_stops_on_press() {
        let cfg = SessionConfig {
            shortcut: ShortcutMode::Toggle,
            ..SessionConfig::default()
        };
        let mut m = Machine::new(cfg, true);
        m.step(Event::KeyDown, secs(0));
        assert!(m.step(Event::KeyUp, secs(1)).is_empty());
        assert_eq!(m.state(), &State::Listening { warming: false });
        m.step(Event::KeyDown, secs(2));
        assert_eq!(m.state(), &State::Finishing);
    }

    #[test]
    fn paste_inserts_with_the_inserted_toast_even_in_review_mode() {
        let mut m = machine(AfterMode::Review, false, true);
        let fx = m.step(Event::Paste("hello".into()), secs(0));
        assert_eq!(
            fx,
            [
                Effect::ClearToast,
                Effect::Insert("hello".into()),
                Effect::ShowToast(Toast::Inserted)
            ]
        );
        assert!(matches!(m.state(), State::Inserted { .. }));
        assert!(!m.step(Event::Paste("again".into()), secs(1)).is_empty());
    }

    #[test]
    fn paste_is_ignored_while_listening_or_empty() {
        let mut m = machine(AfterMode::Insert, false, true);
        assert!(m.step(Event::Paste("  ".into()), secs(0)).is_empty());
        m.step(Event::KeyDown, secs(0));
        assert!(m.step(Event::Paste("x".into()), secs(1)).is_empty());
        assert_eq!(m.state(), &State::Listening { warming: false });
    }

    #[test]
    fn hold_mode_ignores_repeat_key_down_and_busy_presses() {
        let mut m = machine(AfterMode::Insert, false, true);
        m.step(Event::KeyDown, secs(0));
        assert!(m.step(Event::KeyDown, secs(1)).is_empty());
        m.step(Event::KeyUp, secs(2));
        assert!(m.step(Event::KeyDown, secs(3)).is_empty());
        assert_eq!(m.state(), &State::Finishing);
    }

    #[test]
    fn new_session_can_start_during_undo_window() {
        let mut m = machine(AfterMode::Insert, false, true);
        dictate(&mut m, "one");
        m.step(Event::KeyDown, secs(3));
        assert_eq!(m.state(), &State::Listening { warming: false });
    }

    #[test]
    fn zero_undo_window_goes_straight_to_idle() {
        let cfg = SessionConfig {
            undo_window: Duration::ZERO,
            ..SessionConfig::default()
        };
        let mut m = Machine::new(cfg, true);
        m.step(Event::KeyDown, secs(0));
        m.step(Event::KeyUp, secs(1));
        let fx = m.step(Event::Transcribed("x".into()), secs(2));
        assert_eq!(fx, vec![Effect::Insert("x".into())]);
        assert_eq!(m.state(), &State::Idle);
    }
}
