//! The session host: one thread that owns the state machine, the loaded models and the
//! current dictation's pipeline.
//!
//! The platform feeds it [`Input`]s (key presses, audio, insertion results) and acts on its
//! [`Output`]s (start the mic, insert text, show a new [`UiState`]).

use std::collections::VecDeque;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use hark_core::Segment;
use hark_core::session::{
    AfterMode, Effect, ErrorKind, Event, Machine, SessionConfig, ShortcutMode, State, StateKind,
};
use serde::Serialize;

use crate::pipeline::{Pipeline, PipelineParams, Produced};
use crate::ports::{Backend, Recognizer, Record, Settings, Tidier};

/// Keeping audio for history stops after ten minutes.
const KEEP_AUDIO_MAX_SAMPLES: usize = 16_000 * 600;

/// What the platform tells the host.
#[derive(Debug)]
pub enum Input {
    /// The talk control was pressed: starts, finishes, or (in review) inserts.
    Key,
    /// Cancel, discard, or undo.
    Esc,
    /// Mic audio, 16 kHz mono.
    Audio(Vec<f32>),
    /// The result of an [`Output::Insert`].
    Inserted(bool),
    /// The app the next dictation is for.
    Target(Option<String>),
    /// The platform could not do its part (no microphone access, say).
    Failed(ErrorKind),
    /// Load the speech model now.
    Preload,
    /// Drop the models if nothing is happening.
    Unload,
    /// Stop the host thread.
    Shutdown,
}

/// What the platform should show.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct UiState {
    /// The state machine's state.
    pub state: StateKind,
    /// The model is still loading and audio is being held.
    pub warming: bool,
    /// The live caption while listening.
    pub caption: String,
    /// Leading words of the caption that will not change.
    pub stable_words: usize,
    /// The final text (review and inserted states).
    pub text: String,
    /// What the engine said, before any clean-up.
    pub original: String,
    /// Words that differ between the original and the final text.
    pub fixes: usize,
    /// What went wrong, in the error state.
    pub error: Option<ErrorKind>,
    /// Whether a speech model is in memory.
    pub model_loaded: bool,
    /// The app the text is for.
    pub target: Option<String>,
}

/// What the host asks the platform to do.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Output {
    /// The UI changed.
    State(UiState),
    /// Open the mic and send [`Input::Audio`].
    StartMic,
    /// Close the mic.
    StopMic,
    /// Put the text into the target app and answer with [`Input::Inserted`].
    Insert {
        /// The text.
        text: String,
        /// The history entry, if one was stored.
        history_id: Option<u64>,
    },
    /// Take the last insert back.
    Undo,
}

struct Loaded {
    key: (String, std::path::PathBuf, u32, Vec<String>, String),
    rec: Box<dyn Recognizer>,
}

struct Finished {
    text: String,
    raw: String,
    segments: Vec<(Segment, Option<u64>)>,
}

struct Meta {
    started_at_ms: i64,
    audio: Vec<f32>,
    app: Option<String>,
}

/// The synchronous core of the host. [`Controller`] runs it on a thread.
pub struct Core {
    backend: Box<dyn Backend>,
    sink: Box<dyn FnMut(Output) + Send>,
    machine: Machine,
    settings: Option<Settings>,
    engine: Option<Loaded>,
    tidier: Option<(String, Box<dyn Tidier>)>,
    pipeline: Option<Pipeline>,
    fillers: Option<fn(&str) -> String>,
    meta: Option<Meta>,
    finished: Option<Finished>,
    pending_history: Option<u64>,
    mic_on: bool,
    target: Option<String>,
    ui: Option<UiState>,
    caption: String,
    stable_words: usize,
    last_active: Duration,
    heard_speech: bool,
    quiet_since: Option<Duration>,
}

fn now_ms() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as i64)
}

fn machine_config(s: &Settings) -> SessionConfig {
    SessionConfig {
        shortcut: ShortcutMode::Toggle,
        cleanup: false,
        ..s.session
    }
}

impl Core {
    /// A host with nothing loaded. `fillers` is the deterministic filler pass.
    pub fn new(
        backend: Box<dyn Backend>,
        sink: Box<dyn FnMut(Output) + Send>,
        fillers: Option<fn(&str) -> String>,
    ) -> Self {
        let cfg = SessionConfig {
            shortcut: ShortcutMode::Toggle,
            after: AfterMode::Insert,
            ..SessionConfig::default()
        };
        Self {
            backend,
            sink,
            machine: Machine::new(cfg, false),
            settings: None,
            engine: None,
            tidier: None,
            pipeline: None,
            fillers,
            meta: None,
            finished: None,
            pending_history: None,
            mic_on: false,
            target: None,
            ui: None,
            caption: String::new(),
            stable_words: 0,
            last_active: Duration::ZERO,
            heard_speech: false,
            quiet_since: None,
        }
    }

    /// Whether a speech model is in memory.
    pub fn model_loaded(&self) -> bool {
        self.engine.is_some()
    }

    /// Handles one input. Returns `false` once the host should stop.
    pub fn step(&mut self, input: Input, now: Duration) -> bool {
        match input {
            Input::Key => {
                if self.starts_a_session() {
                    self.begin_session();
                }
                self.dispatch(Event::KeyDown, now);
                if self.settings.is_none() && self.machine.state().kind() == StateKind::Listening {
                    self.dispatch(Event::Failed(ErrorKind::ModelLoad), now);
                }
            }
            Input::Esc => self.dispatch(Event::Esc, now),
            Input::Failed(kind) => self.dispatch(Event::Failed(kind), now),
            Input::Audio(samples) => self.audio(&samples, now),
            Input::Inserted(ok) => self.inserted(ok, now),
            Input::Target(app) => self.target = app,
            Input::Preload => self.preload(),
            Input::Unload => {
                if self.machine.state().kind() == StateKind::Idle {
                    self.unload();
                }
            }
            Input::Shutdown => return false,
        }
        self.last_active = now;
        self.emit_ui();
        true
    }

    /// When [`Core::tick`] is next needed.
    pub fn next_wake(&self, now: Duration) -> Option<Duration> {
        let mut wake: Option<Duration> = None;
        let mut soonest = |d: Duration| wake = Some(wake.map_or(d, |w| w.min(d)));
        if self.machine.state().kind() == StateKind::Listening
            && let (Some(p), Some(_)) = (&self.pipeline, &self.engine)
            && let Some(d) = p.partial_in()
        {
            soonest(d);
        }
        if let Some(deadline) = self.machine.next_deadline() {
            soonest(deadline.saturating_sub(now));
        }
        if let Some(at) = self.auto_stop_at() {
            soonest(at.saturating_sub(now));
        }
        if let Some(at) = self.unload_at() {
            soonest(at.saturating_sub(now));
        }
        wake
    }

    /// Runs whatever timers are due.
    pub fn tick(&mut self, now: Duration) {
        if self.machine.state().kind() == StateKind::Listening
            && let (Some(p), Some(e)) = (self.pipeline.as_mut(), self.engine.as_mut())
        {
            let mut out = Vec::new();
            p.partial(&mut *e.rec, &mut |x| out.push(x));
            self.handle_produced(out, now);
        }
        if self.auto_stop_at().is_some_and(|at| now >= at) {
            self.quiet_since = None;
            tracing::info!("auto-stop after silence");
            self.dispatch(Event::KeyDown, now);
        }
        if self.machine.next_deadline().is_some_and(|d| now >= d) {
            self.dispatch(Event::Tick, now);
        }
        if self.unload_at().is_some_and(|at| now >= at) {
            self.unload();
        }
        self.emit_ui();
    }

    fn auto_stop_at(&self) -> Option<Duration> {
        let after = self.settings.as_ref()?.auto_stop?;
        let State::Listening { warming: false } = self.machine.state() else {
            return None;
        };
        Some(self.quiet_since? + after)
    }

    fn unload_at(&self) -> Option<Duration> {
        let after = self.settings.as_ref()?.unload_after?;
        if self.engine.is_none() || self.machine.state().kind() != StateKind::Idle {
            return None;
        }
        Some(self.last_active + after)
    }

    fn starts_a_session(&self) -> bool {
        !matches!(
            self.machine.state().kind(),
            StateKind::Listening | StateKind::Finishing | StateKind::Cleaning | StateKind::Ready
        )
    }

    fn begin_session(&mut self) {
        match self.backend.settings() {
            Ok(s) => {
                self.machine.set_config(machine_config(&s));
                if self
                    .engine
                    .as_ref()
                    .is_some_and(|e| e.key != s.engine_key())
                {
                    self.drop_models();
                }
                self.settings = Some(s);
            }
            Err(e) => {
                tracing::warn!("settings unavailable: {e}");
                self.settings = None;
            }
        }
        self.caption.clear();
        self.stable_words = 0;
        self.finished = None;
    }

    fn drop_models(&mut self) {
        self.engine = None;
        self.tidier = None;
        self.machine.step(Event::ModelUnloaded, Duration::ZERO);
    }

    fn unload(&mut self) {
        if self.engine.is_some() || self.tidier.is_some() {
            tracing::info!("models unloaded");
            self.drop_models();
        }
    }

    fn preload(&mut self) {
        if self.engine.is_some() {
            return;
        }
        if let Ok(s) = self.backend.settings() {
            self.settings = Some(s);
        }
        if self.ensure_engine().is_ok() {
            self.machine.step(Event::ModelLoaded, Duration::ZERO);
        }
    }

    fn ensure_engine(&mut self) -> Result<(), String> {
        let s = self.settings.clone().ok_or("no settings")?;
        if self.engine.as_ref().is_none_or(|e| e.key != s.engine_key()) {
            self.engine = None;
            let rec = self.backend.load_engine(&s)?;
            self.engine = Some(Loaded {
                key: s.engine_key(),
                rec,
            });
        }
        match &s.cleanup_key {
            None => self.tidier = None,
            Some(key) => {
                if let Some((k, t)) = self.tidier.as_mut()
                    && k == key
                {
                    t.set_words(s.vocabulary_words.clone());
                } else {
                    self.tidier = match self.backend.load_tidier(&s) {
                        Ok(t) => t.map(|t| (key.clone(), t)),
                        Err(e) => {
                            tracing::warn!("clean-up model unavailable: {e}");
                            None
                        }
                    };
                }
            }
        }
        Ok(())
    }

    fn dispatch(&mut self, event: Event, now: Duration) {
        let effects = self.machine.step(event, now);
        self.apply(effects, now);
    }

    fn apply(&mut self, effects: Vec<Effect>, now: Duration) {
        let mut queue: VecDeque<Effect> = effects.into();
        let mut load = false;
        while let Some(effect) = queue.pop_front() {
            match effect {
                Effect::LoadModel => load = true,
                Effect::StartMic => self.start_mic(),
                Effect::StopMic => self.stop_mic(),
                Effect::FinishTranscription => {
                    let text = self.finish_transcription();
                    queue.extend(self.machine.step(Event::Transcribed(text), now));
                }
                Effect::CancelTranscription => {
                    self.pipeline = None;
                    self.meta = None;
                    self.finished = None;
                }
                Effect::StartCleanup(text) => {
                    queue.extend(self.machine.step(Event::Cleaned(text), now));
                }
                Effect::Insert(text) => self.insert(text),
                Effect::Undo => (self.sink)(Output::Undo),
                Effect::ShowToast(_) | Effect::ClearToast => {}
            }
        }
        if load {
            self.emit_ui();
            let event = match self.ensure_engine() {
                Ok(()) => Event::ModelLoaded,
                Err(e) => {
                    tracing::warn!("model load failed: {e}");
                    Event::Failed(ErrorKind::ModelLoad)
                }
            };
            let more = self.machine.step(event, now);
            self.apply(more, now);
        }
    }

    fn start_mic(&mut self) {
        let Some(s) = &self.settings else { return };
        self.pipeline = Some(Pipeline::new(PipelineParams {
            engine: &s.engine,
            replacements: &s.replacements,
            vad: &s.vad,
            fillers: self.fillers.filter(|_| s.remove_fillers),
        }));
        self.heard_speech = false;
        self.quiet_since = None;
        self.meta = Some(Meta {
            started_at_ms: now_ms(),
            audio: Vec::new(),
            app: self.target.clone(),
        });
        self.mic_on = true;
        (self.sink)(Output::StartMic);
    }

    fn stop_mic(&mut self) {
        if std::mem::take(&mut self.mic_on) {
            (self.sink)(Output::StopMic);
        }
    }

    fn finish_transcription(&mut self) -> String {
        let (Some(mut p), Some(e)) = (self.pipeline.take(), self.engine.as_mut()) else {
            return String::new();
        };
        let mut out = Vec::new();
        p.finish(&mut *e.rec, tidier_mut(&mut self.tidier), &mut |x| {
            out.push(x)
        });
        self.handle_produced(out, Duration::ZERO);
        let text = p.text();
        let clean_ms = p.clean_ms().to_vec();
        self.finished = Some(Finished {
            text: text.clone(),
            raw: p.raw_text(),
            segments: p.segments().iter().cloned().zip(clean_ms).collect(),
        });
        text
    }

    fn handle_produced(&mut self, out: Vec<Produced>, now: Duration) {
        for p in out {
            match p {
                Produced::Partial { text, stable_words } => {
                    self.caption = text;
                    self.stable_words = stable_words;
                }
                Produced::DecodeFailed(e) => tracing::warn!("decode failed: {e}"),
                Produced::Speech(true) => {
                    self.heard_speech = true;
                    self.quiet_since = None;
                }
                Produced::Speech(false) => {
                    if self.heard_speech {
                        self.quiet_since = Some(now);
                    }
                }
                Produced::CleanFailed(e) => tracing::warn!("clean-up failed: {e}"),
                Produced::Segment(_) | Produced::Cleaned { .. } => {}
            }
        }
    }

    fn audio(&mut self, samples: &[f32], now: Duration) {
        if self.machine.state().kind() != StateKind::Listening {
            return;
        }
        let keep = self.settings.as_ref().is_some_and(|s| s.keep_audio);
        if keep
            && let Some(m) = self.meta.as_mut()
            && m.audio.len() < KEEP_AUDIO_MAX_SAMPLES
        {
            m.audio.extend_from_slice(samples);
        }
        let (Some(p), Some(e)) = (self.pipeline.as_mut(), self.engine.as_mut()) else {
            return;
        };
        let mut out = Vec::new();
        p.push(
            samples,
            &mut *e.rec,
            tidier_mut(&mut self.tidier),
            &mut |x| out.push(x),
        );
        self.handle_produced(out, now);
    }

    fn insert(&mut self, text: String) {
        let history_id = self.store();
        self.pending_history = history_id;
        (self.sink)(Output::Insert { text, history_id });
    }

    fn store(&mut self) -> Option<u64> {
        let (Some(f), Some(m), Some(s)) = (
            self.finished.as_ref(),
            self.meta.as_mut(),
            self.settings.as_ref(),
        ) else {
            return None;
        };
        let keep = s.keep_audio;
        let audio = std::mem::take(&mut m.audio);
        let rec = Record {
            started_at_ms: m.started_at_ms,
            ended_at_ms: now_ms(),
            app: m.app.clone(),
            engine: s.engine.clone(),
            duration_s: audio.len() as f64 / 16_000.0,
            inserted: false,
            segments: f.segments.clone(),
            audio: (keep && !audio.is_empty()).then_some(audio),
        };
        self.backend.record(rec)
    }

    fn inserted(&mut self, ok: bool, now: Duration) {
        if ok {
            if let Some(id) = self.pending_history.take() {
                self.backend.mark_inserted(id);
            }
        } else {
            self.pending_history = None;
            self.dispatch(Event::Failed(ErrorKind::Insert), now);
        }
    }

    fn emit_ui(&mut self) {
        let state = self.machine.state();
        let (text, original) = match (state.kind(), &self.finished) {
            (StateKind::Ready | StateKind::Inserted | StateKind::Error, Some(f)) => {
                (f.text.clone(), f.raw.clone())
            }
            _ => (String::new(), String::new()),
        };
        let ui = UiState {
            state: state.kind(),
            warming: matches!(state, State::Listening { warming: true }),
            caption: if state.kind() == StateKind::Listening || state.kind() == StateKind::Finishing
            {
                self.caption.clone()
            } else {
                String::new()
            },
            stable_words: self.stable_words,
            fixes: fixes(&original, &text),
            text,
            original,
            error: match state {
                State::Error { kind, .. } => Some(*kind),
                _ => None,
            },
            model_loaded: self.engine.is_some(),
            target: self.target.clone(),
        };
        if self.ui.as_ref() != Some(&ui) {
            self.ui = Some(ui.clone());
            (self.sink)(Output::State(ui));
        }
    }
}

fn tidier_mut(t: &mut Option<(String, Box<dyn Tidier>)>) -> Option<&mut dyn Tidier> {
    t.as_mut().map(|(_, t)| &mut **t as &mut dyn Tidier)
}

/// Words of `raw` that are missing from `text`, plus words `text` added.
fn fixes(raw: &str, text: &str) -> usize {
    let norm = |w: &str| {
        w.trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase()
    };
    let mut left: Vec<String> = text
        .split_whitespace()
        .map(norm)
        .filter(|w| !w.is_empty())
        .collect();
    let mut changed = 0;
    for w in raw.split_whitespace().map(norm).filter(|w| !w.is_empty()) {
        match left.iter().position(|l| *l == w) {
            Some(i) => {
                left.swap_remove(i);
            }
            None => changed += 1,
        }
    }
    changed + left.len()
}

/// Runs a [`Core`] on its own thread.
pub struct Controller {
    tx: Sender<Input>,
    thread: Option<JoinHandle<()>>,
}

impl Controller {
    /// Starts the host thread.
    pub fn spawn(
        backend: Box<dyn Backend>,
        sink: Box<dyn FnMut(Output) + Send>,
        fillers: Option<fn(&str) -> String>,
    ) -> std::io::Result<Self> {
        let (tx, rx) = mpsc::channel();
        let thread = thread::Builder::new()
            .name("hark-session".into())
            .spawn(move || run(Core::new(backend, sink, fillers), &rx))?;
        Ok(Self {
            tx,
            thread: Some(thread),
        })
    }

    /// Queues an input; never blocks.
    pub fn send(&self, input: Input) {
        let _ = self.tx.send(input);
    }
}

impl Drop for Controller {
    fn drop(&mut self) {
        let _ = self.tx.send(Input::Shutdown);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

fn run(mut core: Core, rx: &Receiver<Input>) {
    let start = Instant::now();
    loop {
        let now = start.elapsed();
        let first = match core.next_wake(now) {
            Some(d) => match rx.recv_timeout(d) {
                Ok(i) => Some(i),
                Err(RecvTimeoutError::Timeout) => None,
                Err(RecvTimeoutError::Disconnected) => return,
            },
            None => match rx.recv() {
                Ok(i) => Some(i),
                Err(_) => return,
            },
        };
        for input in first.into_iter().chain(rx.try_iter()) {
            if !core.step(input, start.elapsed()) {
                return;
            }
        }
        core.tick(start.elapsed());
    }
}
