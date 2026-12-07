//! The dictation controller: owns the session state machine and turns its effects into calls
//! on the ports in [`crate::ports`]. It runs on one thread and sees every input in order, so
//! nothing here needs a lock.
//!
//! Cold start, end to end: key-down opens the mic and starts the worker process at once and
//! shows "Listening \u{b7} getting ready". Audio is queued here until the session has been
//! sent to the worker (a short hold first, so fn+arrow chords do not load the models), and the
//! worker queues it again until its models are loaded, so no words are lost.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

use hark_config::{CaptionPosition, Config, MemoryLoad};
use hark_core::Segment;
use hark_core::session::{Effect, ErrorKind, Event, Machine, SessionConfig, State, StateKind};
use hark_core::shortcut::{Shortcut, ShortcutError};
use hark_ipc::{
    AppEvent, AppPage, CleanupSpec, MemoryInfo, Message, PermissionKind, PermissionState,
    PermissionsInfo, RecordOutcome, SettingsPane, Status, TestAction, UpdateInfo, UpdateState,
    WorkerErrorKind,
};
use hark_overlay::{Caption, Notice, NoticeAction, OverlayAction, View};
use hark_platform::{
    AppInfo, InsertOutcome, KeyEvent, KeyMsg, Pane, Permission, Permissions, SecureInput,
};
use hark_update::{CheckResult, Release};
use hark_worker_client::{SessionParams, WorkerEvent};

use crate::command::Command;
use crate::level::LevelMeter;
use crate::menu::{self, Facts, MenuAction, ModelFact};
use crate::ports::{
    AppBus, Clock, Download, Entry as HistoryEntry, History, Host, Input, Mark, Mic, MicError,
    Models, OverlaySink, Record, Tray, UpdateEvent, WorkerPort,
};

/// How long a cold start waits before sending the session to the worker.
const CHORD_HOLD: Duration = Duration::from_millis(200);
/// How long to wait for the worker to finish after the key is released.
const FINISH_TIMEOUT: Duration = Duration::from_secs(60);
const POLL_EVERY: Duration = Duration::from_secs(2);
const FRONT_EVERY: Duration = Duration::from_secs(1);
const PERMS_EVERY: Duration = Duration::from_secs(1);
const RECORD_TIMEOUT: Duration = Duration::from_secs(15);
const HARK_BUNDLE_PREFIX: &str = "dev.dewansh.hark";
const RSS_LOG_EVERY: Duration = Duration::from_secs(60);
const HINT: Duration = Duration::from_secs(2);
/// A hint outlives the overlay's own fade, which is what normally removes it.
const HINT_HOLD: Duration = Duration::from_secs(3);
/// How long Quit waits for a dictation in progress to finish transcribing.
const QUIT_GRACE: Duration = Duration::from_secs(3);
const KEEP_AUDIO_MAX_SAMPLES: usize = 16_000 * 600;
const FOREVER_SECS: u64 = 31_536_000;
const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");
/// The first automatic update check waits this long after startup.
const FIRST_UPDATE_CHECK: Duration = Duration::from_secs(60);
const UPDATE_CHECK_EVERY: Duration = Duration::from_secs(24 * 60 * 60);
const UPDATE_RETRY_BUSY: Duration = Duration::from_secs(30);
const UPDATE_RECHECK_OFF: Duration = Duration::from_secs(60);
/// How long the installer may run before the update counts as failed.
const INSTALL_TIMEOUT: Duration = Duration::from_secs(10 * 60);
const RECENT_KEPT: usize = 5;
const INSTALL_LOG_HINT: &str =
    "The update didn't finish. Details are in ~/Library/Logs/Hark/update.log";
const NO_IDENTITY: &str = "Update signing isn't set up. Run the install command in Terminal (see INSTALL.md) to fix it, then update here";

/// The controller's collaborators.
pub struct Deps {
    /// Time.
    pub clock: Box<dyn Clock>,
    /// Microphone.
    pub mic: Box<dyn Mic>,
    /// Speech worker.
    pub worker: Box<dyn WorkerPort>,
    /// Operating system.
    pub host: Box<dyn Host>,
    /// Caption overlay.
    pub overlay: Box<dyn OverlaySink>,
    /// Menu bar.
    pub tray: Box<dyn Tray>,
    /// History store.
    pub history: Box<dyn History>,
    /// Model files.
    pub models: Box<dyn Models>,
    /// Hark Settings connections.
    pub app: Box<dyn AppBus>,
}

struct Session {
    id: u64,
    fn_down_at: Instant,
    started_ms: i64,
    app: Option<AppInfo>,
    warm: bool,
    cleanup: bool,
    start_at: Option<Instant>,
    sent_start: bool,
    awaiting_ready: bool,
    finish_requested: Option<Instant>,
    mic_closed: bool,
    end_sent: bool,
    pending: Vec<Vec<f32>>,
    audio: Vec<f32>,
    samples_total: usize,
    caption: Caption,
    first_partial_logged: bool,
    heard_speech: bool,
    quiet_since: Option<Instant>,
    first_frame_marked: bool,
    meter: LevelMeter,
    segments: Vec<Segment>,
    clean_ms: Vec<Option<u64>>,
    transcription_error: bool,
    raw: String,
    final_text: String,
    cleaned_joined: String,
    hist_id: Option<u64>,
    copied: bool,
    note: Option<String>,
}

impl Session {
    fn target(&self) -> Option<String> {
        self.app.as_ref().map(|a| a.name.clone())
    }

    fn app_name(&self) -> String {
        self.app
            .as_ref()
            .map_or_else(|| "the app".to_owned(), |a| a.name.clone())
    }
}

fn join<'a>(parts: impl Iterator<Item = &'a str>) -> String {
    parts
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn message(title: &str, body: &str) -> Notice {
    Notice::Message {
        title: title.into(),
        body: body.into(),
    }
}

struct Recording {
    client: u64,
    until: Instant,
}

fn all_granted(p: &Permissions) -> bool {
    [p.microphone, p.accessibility]
        .iter()
        .all(|x| *x == Permission::Granted)
}

/// The controller.
pub struct Controller {
    d: Deps,
    cfg: Config,
    t0: Instant,
    machine: Machine,
    session: Option<Session>,
    next_session_id: u64,
    worker_id: u64,
    sticky: Option<Notice>,
    suppressed: Option<View>,
    last_view: Option<View>,
    last_esc: bool,
    paused: bool,
    hotkey_ok: bool,
    perms: Permissions,
    recording: Option<Recording>,
    next_perms: Instant,
    model: ModelFact,
    cleanup_ready: bool,
    config_error: bool,
    agent_mb: Option<u64>,
    worker_mb: Option<u64>,
    last_menu: Option<menu::MenuModel>,
    recent: Vec<HistoryEntry>,
    settings_available: bool,
    quit_requested: bool,
    queue: VecDeque<Event>,
    last_app: Option<AppInfo>,
    talking_mb: Option<u64>,
    last_status: Option<Status>,
    last_state_pub: Option<StateKind>,
    hint: Option<(String, Instant)>,
    secure: Option<SecureInput>,
    own_download: bool,
    cleanup_noted: bool,
    quit_by: Option<Instant>,
    next_front: Instant,
    next_poll: Instant,
    next_rss_log: Instant,
    was_listening: bool,
    update: UpdateState,
    update_before_check: UpdateState,
    update_release: Option<Release>,
    update_zip: Option<std::path::PathBuf>,
    update_job: u64,
    update_manual: bool,
    update_checked_ms: Option<i64>,
    next_update_check: Instant,
    installing_since: Option<Instant>,
    last_update_pub: Option<UpdateInfo>,
}

fn mb(bytes: u64) -> u64 {
    (bytes + 512 * 1024) / (1024 * 1024)
}

impl Controller {
    /// Builds the controller and publishes the first menu.
    pub fn new(mut d: Deps, cfg: Config) -> Self {
        let t0 = d.clock.now();
        let perms = d.host.permissions();
        d.host.set_shortcut(cfg.shortcut.trigger());
        d.host.set_paste_shortcut(cfg.shortcut.paste_trigger());
        let hotkey_ok = d.host.ensure_hotkey();
        let mut c = Self {
            machine: Machine::new(SessionConfig::default(), false),
            d,
            cfg,
            t0,
            session: None,
            next_session_id: 1,
            worker_id: 0,
            sticky: None,
            suppressed: None,
            last_view: None,
            last_esc: false,
            paused: false,
            hotkey_ok,
            perms,
            recording: None,
            next_perms: t0 + PERMS_EVERY,
            model: ModelFact::Ready,
            cleanup_ready: false,
            config_error: false,
            agent_mb: None,
            worker_mb: None,
            last_menu: None,
            recent: Vec::new(),
            settings_available: false,
            quit_requested: false,
            queue: VecDeque::new(),
            last_app: None,
            talking_mb: None,
            last_status: None,
            last_state_pub: None,
            hint: None,
            secure: None,
            own_download: false,
            cleanup_noted: false,
            quit_by: None,
            next_front: t0 + FRONT_EVERY,
            next_poll: t0 + POLL_EVERY,
            next_rss_log: t0 + RSS_LOG_EVERY,
            was_listening: false,
            update: UpdateState::Idle,
            update_before_check: UpdateState::Idle,
            update_release: None,
            update_zip: None,
            update_job: 0,
            update_manual: false,
            update_checked_ms: None,
            next_update_check: t0 + FIRST_UPDATE_CHECK,
            installing_since: None,
            last_update_pub: None,
        };
        c.refresh_models();
        c.apply_machine_config();
        c.d.history.apply_retention(c.cfg.history.keep_days);
        c.settings_available = c.d.host.settings_app_available();
        c.refresh_recent();
        c.refresh_rss();
        c.sync_login_item(true);
        c.apply_memory(true);
        c.publish_menu();
        c
    }

    fn now(&self) -> Instant {
        self.d.clock.now()
    }

    fn elapsed(&self) -> Duration {
        self.now().saturating_duration_since(self.t0)
    }

    fn state_kind(&self) -> StateKind {
        self.machine.state().kind()
    }

    fn refresh_models(&mut self) {
        let engine = &self.cfg.engine.name;
        self.model = if self.d.models.speech_dir(engine).is_some() {
            ModelFact::Ready
        } else if self.own_download && matches!(self.model, ModelFact::Downloading(_)) {
            self.model
        } else if let Some(pct) = self.d.models.downloading(engine) {
            ModelFact::Downloading(pct)
        } else {
            ModelFact::Missing
        };
        self.cleanup_ready = self.cleanup_spec().is_some();
    }

    fn cleanup_spec(&self) -> Option<CleanupSpec> {
        if self.cfg.cleanup.backend != hark_config::CleanupBackend::Llama {
            return None;
        }
        self.d
            .models
            .cleanup_model(&self.cfg.cleanup.model)
            .map(|model_path| CleanupSpec {
                model_path,
                threads: 0,
            })
    }

    fn apply_machine_config(&mut self) {
        let mut sc = self.cfg.session_config();
        sc.cleanup = self.cleanup_ready;
        sc.hint_duration = HINT;
        self.machine.set_config(sc);
    }

    fn idle_exit_secs(&self) -> u64 {
        match self.cfg.memory.load {
            MemoryLoad::OnTalk => u64::from(self.cfg.memory.unload_after_s).max(2),
            MemoryLoad::Always => FOREVER_SECS,
        }
    }

    /// Feeds one input. Returns false once the controller wants to stop.
    pub fn handle(&mut self, input: Input) -> bool {
        match input {
            Input::Key(msg) => self.on_key(msg),
            Input::Audio { session, samples } => self.on_audio(session, samples),
            Input::MicClosed { session } => self.on_mic_closed(session),
            Input::Worker { worker, event } => self.on_worker(worker, event),
            Input::Overlay(action) => self.on_overlay(action),
            Input::Menu(action) => self.on_menu(action),
            Input::Reopen => {
                let page = if self.d.host.take_after_update_marker() {
                    AppPage::About
                } else {
                    crate::launch::settings_page(self.cfg.behaviour.first_run_done)
                };
                self.open_page(page);
            }
            Input::Config(result) => self.on_config(result),
            Input::Download(d) => self.on_download(d),
            Input::Update(e) => self.on_update_event(e),
            Input::App { client, msg } => self.on_app(client, msg),
            Input::Quit => self.queue_quit(),
        }
        self.settle();
        !self.quit_requested
    }

    /// Handles timers; call when [`Controller::wait`] elapses.
    pub fn tick(&mut self) {
        let now = self.now();
        let start_due = self
            .session
            .as_ref()
            .is_some_and(|s| !s.sent_start && s.start_at.is_some_and(|t| now >= t));
        if start_due {
            self.send_start();
        }
        self.expire_machine();
        if self.auto_stop_at().is_some_and(|t| now >= t) {
            if let Some(s) = self.session.as_mut() {
                s.quiet_since = None;
            }
            tracing::info!("auto-stop after silence");
            self.step(Event::KeyDown);
        }
        let stuck = self.session.as_ref().is_some_and(|s| {
            s.finish_requested
                .is_some_and(|t| now >= t + FINISH_TIMEOUT)
                && matches!(
                    self.state_kind(),
                    StateKind::Finishing | StateKind::Cleaning
                )
        });
        if stuck {
            self.fail(ErrorKind::Transcription, None);
        }
        if self.hint.as_ref().is_some_and(|(_, until)| now >= *until) {
            self.hint = None;
        }
        if self.quit_by.is_some_and(|t| now >= t) {
            self.finish_quit();
        }
        if now >= self.next_front {
            self.next_front = now + FRONT_EVERY;
            self.track_frontmost();
            self.poll_secure_input();
        }
        if now >= self.next_poll {
            self.next_poll = now + POLL_EVERY;
            self.poll();
            self.next_perms = now + PERMS_EVERY;
        } else if now >= self.next_perms {
            self.next_perms = now + PERMS_EVERY;
            if !self.perms_settled() {
                self.refresh_permissions();
            }
        }
        if self.recording.as_ref().is_some_and(|r| now >= r.until) {
            self.finish_recording(RecordOutcome::TimedOut);
        }
        if now >= self.next_update_check {
            self.auto_check_update(now);
        }
        self.poll_installer(now);
        if self.state_kind() == StateKind::Idle && now >= self.next_rss_log {
            self.next_rss_log = now + RSS_LOG_EVERY;
            crate::mem::trim();
            self.refresh_rss();
            if let Some(m) = self.agent_mb {
                tracing::info!(target: "budget", "metric=idle_rss mb={m}");
            }
        }
        self.settle();
    }

    /// How long until the next [`Controller::tick`] is needed.
    pub fn wait(&self) -> Duration {
        let now = self.now();
        let mut next = self.next_poll.min(self.next_front);
        if !self.perms_settled() {
            next = next.min(self.next_perms);
        }
        if let Some(r) = &self.recording {
            next = next.min(r.until);
        }
        if let Some(d) = self.machine.next_deadline() {
            next = next.min(self.t0 + d);
        }
        if self.state_kind() == StateKind::Idle {
            next = next.min(self.next_rss_log);
        }
        if let Some((_, until)) = &self.hint {
            next = next.min(*until);
        }
        if let Some(t) = self.quit_by {
            next = next.min(t);
        }
        next = next.min(self.next_update_check);
        if let Some(t) = self.installing_since {
            next = next.min(t + INSTALL_TIMEOUT);
        }
        if let Some(s) = &self.session {
            if !s.sent_start
                && let Some(t) = s.start_at
            {
                next = next.min(t);
            }
            if let Some(t) = s.finish_requested
                && matches!(
                    self.state_kind(),
                    StateKind::Finishing | StateKind::Cleaning
                )
            {
                next = next.min(t + FINISH_TIMEOUT);
            }
            if let Some(t) = self.auto_stop_at() {
                next = next.min(t);
            }
            if self.state_kind() == StateKind::Listening {
                let secs = now.saturating_duration_since(s.fn_down_at).as_secs() + 1;
                next = next.min(s.fn_down_at + Duration::from_secs(secs));
            }
        }
        next.saturating_duration_since(now)
    }

    fn auto_stop_at(&self) -> Option<Instant> {
        let secs = self.cfg.shortcut.auto_stop_s;
        if secs == 0
            || self.cfg.shortcut.mode != hark_core::session::ShortcutMode::Toggle
            || self.state_kind() != StateKind::Listening
        {
            return None;
        }
        let quiet = self.session.as_ref()?.quiet_since?;
        Some(quiet + Duration::from_secs(u64::from(secs)))
    }

    fn expire_machine(&mut self) {
        if let Some(d) = self.machine.next_deadline()
            && self.elapsed() >= d
        {
            self.step(Event::Tick);
        }
    }

    fn perms_settled(&self) -> bool {
        all_granted(&self.perms) && self.hotkey_ok
    }

    fn refresh_permissions(&mut self) {
        let perms = self.d.host.permissions();
        if perms != self.perms {
            tracing::info!(?perms, "permissions changed");
        }
        self.perms = perms;
        self.hotkey_ok = self.d.host.ensure_hotkey();
    }

    fn poll(&mut self) {
        self.refresh_permissions();
        self.refresh_models();
        self.settings_available = self.d.host.settings_app_available();
        if self.state_kind() == StateKind::Idle {
            self.apply_machine_config();
            self.refresh_recent();
        }
        self.refresh_rss();
    }

    fn refresh_rss(&mut self) {
        self.agent_mb = self.d.host.rss_bytes(None).map(mb);
        let pid = if self.d.worker.is_alive() {
            self.d.worker.pid()
        } else {
            None
        };
        self.worker_mb = pid.and_then(|p| self.d.host.rss_bytes(Some(p))).map(mb);
        if self.worker_mb.is_some() {
            self.talking_mb = self.worker_mb;
        }
    }

    fn step(&mut self, event: Event) {
        let now = self.elapsed();
        let effects = self.machine.step(event, now);
        self.exec(effects);
    }

    fn settle(&mut self) {
        while let Some(event) = self.queue.pop_front() {
            self.step(event);
        }
        if self.quit_by.is_some()
            && !matches!(
                self.state_kind(),
                StateKind::Listening | StateKind::Finishing | StateKind::Cleaning
            )
        {
            self.finish_quit();
        }
        self.cue_listening();
        self.render();
        self.publish_menu();
        self.publish_app();
    }

    fn cue_listening(&mut self) {
        let listening = self.state_kind() == StateKind::Listening;
        if listening && !self.was_listening && self.cfg.app.start_sound {
            self.d.host.play_start_sound();
        }
        self.was_listening = listening;
    }

    fn sync_login_item(&mut self, startup: bool) {
        let want = self.cfg.app.open_at_login;
        if startup && self.d.host.login_item_enabled() == want {
            return;
        }
        match self.d.host.set_login_item(want) {
            Ok(()) => tracing::info!(enabled = want, "login item updated"),
            Err(e) => {
                tracing::warn!("cannot change the login item: {e}");
                let actual = self.d.host.login_item_enabled();
                self.cfg.app.open_at_login = actual;
                if let Err(e) = self
                    .d
                    .host
                    .write_config_bool("app", "open_at_login", actual)
                {
                    tracing::warn!("cannot write the login item back to config.toml: {e}");
                }
            }
        }
    }

    fn apply_memory(&mut self, startup: bool) {
        if self.cfg.memory.load == MemoryLoad::Always {
            self.preload();
        } else if !startup {
            let secs = self.idle_exit_secs();
            self.d.worker.set_idle_exit(secs);
        }
    }

    fn preload(&mut self) {
        let Some(params) = self.params(0) else { return };
        let secs = self.idle_exit_secs();
        let spawn = match self.d.worker.ensure_running(secs) {
            Ok(spawn) => spawn,
            Err(e) => {
                tracing::warn!("worker did not preload: {e}");
                return;
            }
        };
        self.worker_id = spawn.id;
        if !spawn.cold {
            self.d.worker.set_idle_exit(secs);
        }
        if self.session.is_none()
            && let Err(e) = self.d.worker.preload(params)
        {
            tracing::warn!("preload failed: {e}");
        }
    }

    fn fail(&mut self, kind: ErrorKind, notice: Option<Notice>) {
        self.d.app.broadcast(Message::Event(AppEvent::Error {
            kind,
            message: kind.to_string(),
        }));
        let notice = notice.unwrap_or_else(|| self.default_notice(kind));
        self.sticky = Some(notice);
        self.queue.push_back(Event::Failed(kind));
    }

    fn on_key(&mut self, msg: KeyMsg) {
        if self.recording.is_some() {
            if let KeyEvent::Captured(c) = msg.event {
                self.finish_recording(match Shortcut::from_capture(c) {
                    Ok(s) => RecordOutcome::Recorded { key: s.to_string() },
                    Err(ShortcutError::Esc) => RecordOutcome::Cancelled,
                    Err(e) => RecordOutcome::Rejected {
                        reason: e.to_string(),
                    },
                });
            }
            return;
        }
        match msg.event {
            KeyEvent::Captured(_) => {}
            KeyEvent::FnDown => self.fn_down(msg.at),
            KeyEvent::FnUp => self.step(Event::KeyUp),
            KeyEvent::Esc => {
                if self.sticky.take().is_none() {
                    self.run(Command::Cancel);
                }
            }
            KeyEvent::PasteLast => self.run(Command::PasteLast),
            KeyEvent::FnChord => {
                if self.state_kind() == StateKind::Listening {
                    self.step(Event::Esc);
                }
            }
        }
    }

    fn start_recording(&mut self, client: u64) {
        if self.recording.is_some() {
            self.finish_recording(RecordOutcome::Cancelled);
        }
        self.hotkey_ok = self.d.host.ensure_hotkey();
        if !self.hotkey_ok || !self.d.host.set_recording(true) {
            self.d.app.send_to(
                client,
                Message::ShortcutRecorded {
                    outcome: RecordOutcome::Unavailable {
                        reason: "Hark can't see your keys yet. Allow Accessibility first.".into(),
                    },
                },
            );
            return;
        }
        self.recording = Some(Recording {
            client,
            until: self.now() + RECORD_TIMEOUT,
        });
    }

    fn finish_recording(&mut self, outcome: RecordOutcome) {
        let Some(r) = self.recording.take() else {
            return;
        };
        self.d.host.set_recording(false);
        self.d
            .app
            .send_to(r.client, Message::ShortcutRecorded { outcome });
    }

    fn fn_down(&mut self, at: Instant) {
        if self.paused {
            self.show_hint("Hark is paused \u{b7} Resume from the menu");
            return;
        }
        self.sticky = None;
        self.hint = None;
        if !self.d.worker.is_alive() {
            self.step(Event::ModelUnloaded);
        }
        let starting = matches!(
            self.state_kind(),
            StateKind::Idle
                | StateKind::Inserted
                | StateKind::NothingHeard
                | StateKind::Cancelled
                | StateKind::Error
        );
        if starting {
            self.refresh_models();
            if self.model != ModelFact::Ready {
                self.sticky = Some(if matches!(self.model, ModelFact::Downloading(_)) {
                    message(
                        "The speech model is still downloading",
                        "Try again when the menu says Ready.",
                    )
                } else {
                    message(
                        "Hark has no speech model yet",
                        &format!(
                            "Choose Download speech model in the Hark menu, then {} again.",
                            self.press_lower()
                        ),
                    )
                });
                return;
            }
            self.apply_machine_config();
            let id = self.next_session_id;
            self.next_session_id += 1;
            self.session = Some(self.new_session(id, at));
            self.note_missing_cleanup_model();
        }
        let now = self.elapsed();
        let effects = self.machine.step(Event::KeyDown, now);
        if starting {
            self.render();
        }
        self.exec(effects);
    }

    fn new_session(&mut self, id: u64, at: Instant) -> Session {
        let cleanup = self.cleanup_ready;
        let app = self.d.host.frontmost_app();
        Session {
            id,
            fn_down_at: at,
            started_ms: hark_store::now_ms(),
            app,
            warm: false,
            cleanup,
            start_at: None,
            sent_start: false,
            awaiting_ready: false,
            finish_requested: None,
            mic_closed: false,
            end_sent: false,
            pending: Vec::new(),
            audio: Vec::new(),
            samples_total: 0,
            caption: Caption::default(),
            first_partial_logged: false,
            heard_speech: false,
            quiet_since: None,
            first_frame_marked: false,
            meter: LevelMeter::default(),
            segments: Vec::new(),
            clean_ms: Vec::new(),
            transcription_error: false,
            raw: String::new(),
            final_text: String::new(),
            cleaned_joined: String::new(),
            hist_id: None,
            copied: false,
            note: None,
        }
    }

    fn exec(&mut self, effects: Vec<Effect>) {
        for effect in effects {
            match effect {
                Effect::StartMic => self.start_mic(),
                Effect::StopMic => self.d.mic.stop(),
                Effect::LoadModel | Effect::ClearToast => {}
                Effect::FinishTranscription => self.finish(),
                Effect::CancelTranscription => self.cancel(),
                Effect::StartCleanup(_) => {
                    let text = self
                        .session
                        .as_ref()
                        .map(|s| s.cleaned_joined.clone())
                        .unwrap_or_default();
                    self.queue.push_back(Event::Cleaned(text));
                }
                Effect::Insert(text) => self.insert(&text),
                Effect::Undo => {
                    if let Some(app) = self.session.as_ref().and_then(|s| s.app.as_ref()) {
                        let sent = self.d.host.undo(app.pid);
                        tracing::info!(sent, "undo");
                        if !sent {
                            self.show_hint("Couldn't undo \u{2014} you switched apps");
                        }
                    }
                }
                Effect::ShowToast(hark_core::session::Toast::Review) => self.record(false),
                Effect::ShowToast(_) => {}
            }
        }
    }

    fn start_mic(&mut self) {
        let Some(id) = self.session.as_ref().map(|s| s.id) else {
            return;
        };
        match self.d.host.permissions().microphone {
            Permission::Granted => {}
            Permission::NotDetermined => {
                self.d.host.request_microphone();
                self.show_hint("Allow the microphone in the macOS prompt");
                self.queue.push_back(Event::Esc);
                return;
            }
            Permission::Denied => {
                self.fail(ErrorKind::MicDenied, Some(Notice::MicDenied));
                return;
            }
        }
        if let Err(e) = self.d.mic.start(id, &self.cfg.audio.device) {
            match e {
                MicError::Unavailable(why) => {
                    tracing::warn!("mic unavailable: {why}");
                    self.fail(
                        ErrorKind::MicUnavailable,
                        Some(message(
                            "Hark can't find a microphone",
                            &format!(
                                "Plug one in or choose another input in System Settings, then {} again.",
                                self.press_lower()
                            ),
                        )),
                    );
                }
            }
            return;
        }
        let spawn = match self.d.worker.ensure_running(self.idle_exit_secs()) {
            Ok(spawn) => spawn,
            Err(e) => {
                tracing::warn!("worker did not start: {e}");
                self.d.mic.stop();
                self.fail(ErrorKind::ModelLoad, None);
                return;
            }
        };
        self.worker_id = spawn.id;
        if spawn.cold {
            tracing::info!(target: "budget", "metric=worker_spawn ms={}", spawn.spawn_ms);
        }
        let now = self.now();
        let warm = !spawn.cold;
        if let Some(s) = self.session.as_mut() {
            s.warm = warm;
            if !warm {
                s.start_at = Some(now + CHORD_HOLD);
            }
        }
        if warm {
            self.send_start();
        }
    }

    fn params(&self, session_id: u64) -> Option<SessionParams> {
        Some(SessionParams {
            session_id,
            engine: self.cfg.engine.name.clone(),
            model_dir: self.d.models.speech_dir(&self.cfg.engine.name)?,
            language: self.cfg.engine.language.clone(),
            vocabulary_words: self.cfg.vocabulary.words.clone(),
            replacements: self.cfg.vocabulary.replace.clone(),
            cleanup: self.cleanup_spec(),
            remove_fillers: self.cfg.cleanup.remove_fillers,
            threads: self.cfg.engine.threads,
            vad: self.cfg.vad,
        })
    }

    fn send_start(&mut self) {
        let Some(id) = self.session.as_mut().map(|s| {
            s.start_at = None;
            s.id
        }) else {
            return;
        };
        let Some(params) = self.params(id) else {
            self.fail(ErrorKind::ModelLoad, None);
            return;
        };
        if let Err(e) = self.d.worker.start_session(params) {
            tracing::warn!("start_session failed: {e}");
            self.fail(ErrorKind::ModelLoad, None);
            return;
        }
        let Some(s) = self.session.as_mut() else {
            return;
        };
        s.sent_start = true;
        s.awaiting_ready = true;
        let pending = std::mem::take(&mut s.pending);
        for chunk in pending {
            if let Err(e) = self.d.worker.send_audio(&chunk) {
                tracing::warn!("send_audio failed: {e}");
                self.fail(ErrorKind::Transcription, None);
                return;
            }
        }
        self.try_end();
    }

    fn on_audio(&mut self, id: u64, samples: Vec<f32>) {
        let keep = self.cfg.history.keep_audio && self.cfg.history.keep_days != 0;
        let Some(s) = self.session.as_mut().filter(|s| s.id == id && !s.end_sent) else {
            return;
        };
        s.samples_total += samples.len();
        s.meter.feed(&samples);
        if keep && s.audio.len() < KEEP_AUDIO_MAX_SAMPLES {
            s.audio.extend_from_slice(&samples);
        }
        if s.sent_start {
            if let Err(e) = self.d.worker.send_audio(&samples) {
                tracing::warn!("send_audio failed: {e}");
                self.fail(ErrorKind::Transcription, None);
            }
        } else {
            s.pending.push(samples);
        }
    }

    fn on_mic_closed(&mut self, id: u64) {
        if let Some(s) = self.session.as_mut().filter(|s| s.id == id) {
            s.mic_closed = true;
        }
        self.try_end();
    }

    fn finish(&mut self) {
        let now = self.now();
        if let Some(s) = self.session.as_mut() {
            s.finish_requested = Some(now);
        }
        self.try_end();
    }

    fn try_end(&mut self) {
        let ready = self
            .session
            .as_ref()
            .is_some_and(|s| s.finish_requested.is_some() && s.mic_closed && !s.end_sent);
        if !ready {
            return;
        }
        if !self.session.as_ref().is_some_and(|s| s.sent_start) {
            self.send_start();
            return;
        }
        if let Some(s) = self.session.as_mut() {
            s.end_sent = true;
        }
        if let Err(e) = self.d.worker.end_audio() {
            tracing::warn!("end_audio failed: {e}");
            self.fail(ErrorKind::Transcription, None);
        }
    }

    fn cancel(&mut self) {
        self.d.mic.stop();
        if self.session.as_ref().is_some_and(|s| s.sent_start) {
            self.d.worker.cancel();
        }
        self.session = None;
    }

    fn on_worker(&mut self, worker: u64, event: WorkerEvent) {
        if worker != self.worker_id {
            return;
        }
        let state = self.state_kind();
        let awaiting = self.session.as_ref().is_some_and(|s| s.awaiting_ready);
        match event {
            WorkerEvent::Ready { load_ms } => {
                let Some(s) = self.session.as_mut().filter(|s| s.awaiting_ready) else {
                    return;
                };
                s.awaiting_ready = false;
                if !s.warm {
                    tracing::info!(target: "budget", "metric=worker_load ms={load_ms}");
                }
                self.step(Event::ModelLoaded);
            }
            WorkerEvent::Partial { text, stable_words } => {
                if awaiting || state != StateKind::Listening {
                    return;
                }
                let now = self.now();
                self.d.app.broadcast(Message::Event(AppEvent::Caption {
                    text: text.clone(),
                    stable_words,
                }));
                if let Some(s) = self.session.as_mut() {
                    s.caption = Caption { text, stable_words };
                    if !s.first_partial_logged {
                        s.first_partial_logged = true;
                        let ms = now.saturating_duration_since(s.fn_down_at).as_millis();
                        tracing::info!(
                            target: "budget",
                            "metric=first_partial ms={ms} warm={}",
                            s.warm
                        );
                    }
                }
            }
            WorkerEvent::Speech { active } => {
                if awaiting || state != StateKind::Listening {
                    return;
                }
                let now = self.now();
                if let Some(s) = self.session.as_mut() {
                    if active {
                        s.heard_speech = true;
                        s.quiet_since = None;
                    } else if s.heard_speech {
                        s.quiet_since = Some(now);
                    }
                }
            }
            WorkerEvent::Segment(seg) => {
                if awaiting {
                    return;
                }
                if let Some(s) = self.session.as_mut() {
                    s.segments.push(seg);
                    s.clean_ms.push(None);
                }
            }
            WorkerEvent::Cleaned {
                index,
                clean,
                rejected,
                clean_ms,
            } => {
                if awaiting {
                    return;
                }
                if let Some(s) = self.session.as_mut()
                    && let Some(seg) = s.segments.get_mut(index)
                {
                    seg.clean = clean;
                    seg.clean_rejected = rejected;
                    s.clean_ms[index] = Some(clean_ms);
                }
            }
            WorkerEvent::SessionDone => {
                if awaiting {
                    return;
                }
                self.on_done();
            }
            WorkerEvent::Error { kind, message } => self.on_worker_error(kind, &message),
            WorkerEvent::Exited => {
                tracing::info!("worker exited");
                self.step(Event::ModelUnloaded);
                if matches!(
                    state,
                    StateKind::Listening | StateKind::Finishing | StateKind::Cleaning
                ) {
                    let kind = if awaiting {
                        ErrorKind::ModelLoad
                    } else {
                        ErrorKind::Transcription
                    };
                    self.fail(kind, None);
                }
            }
        }
    }

    fn on_worker_error(&mut self, kind: WorkerErrorKind, text: &str) {
        tracing::warn!(?kind, "worker error: {text}");
        match kind {
            WorkerErrorKind::Cleanup => {
                self.note_cleanup("Clean-up hit an error on this dictation.");
            }
            WorkerErrorKind::Transcription => {
                if let Some(s) = self.session.as_mut() {
                    s.transcription_error = true;
                }
            }
            WorkerErrorKind::ModelLoad => {
                // A clean-up model that fails to load is followed by Ready and the session goes on.
                if self.session.is_some()
                    && (text.starts_with("could not load engine")
                        || text.starts_with("unknown engine"))
                {
                    self.fail(ErrorKind::ModelLoad, None);
                } else {
                    self.note_cleanup("The clean-up model didn't load.");
                }
            }
            WorkerErrorKind::Protocol => self.fail(ErrorKind::Transcription, None),
        }
    }

    fn on_done(&mut self) {
        let Some(s) = self.session.as_mut() else {
            return;
        };
        if s.finish_requested.is_none() {
            return;
        }
        let text = join(s.segments.iter().map(|g| g.text.as_str()));
        s.raw = join(s.segments.iter().map(|g| g.raw.as_str()));
        s.cleaned_joined = join(
            s.segments
                .iter()
                .map(|g| g.clean.as_deref().unwrap_or(&g.text)),
        );
        s.final_text = if s.cleanup {
            s.cleaned_joined.clone()
        } else {
            text.clone()
        };
        if text.is_empty() && s.transcription_error {
            self.fail(ErrorKind::Transcription, None);
        } else {
            self.queue.push_back(Event::Transcribed(text));
        }
    }

    fn insert(&mut self, text: &str) {
        let Some(s) = self.session.as_ref() else {
            return;
        };
        let pid = s.app.as_ref().map(|a| a.pid);
        let app = s.app_name();
        let key_up = s.finish_requested;
        if self.quit_by.is_some() {
            self.record(false);
            return;
        }
        match self.d.host.insert(text, pid) {
            Ok(InsertOutcome::Pasted | InsertOutcome::Typed) => {
                if let Some(now) = self.d.host.frontmost_app()
                    && let Some(s) = self.session.as_mut()
                    && s.app.as_ref().map(|a| a.pid) != Some(now.pid)
                {
                    s.app = Some(now);
                }
                if self.session.as_ref().is_some_and(|s| s.note.is_some()) {
                    self.cleanup_noted = true;
                }
                if let Some(t) = key_up {
                    let ms = self.now().saturating_duration_since(t).as_millis();
                    tracing::info!(target: "budget", "metric=insert ms={ms}");
                }
                self.d.app.broadcast(Message::Event(AppEvent::Inserted {
                    text: text.to_owned(),
                    app: self
                        .session
                        .as_ref()
                        .and_then(|s| s.app.as_ref())
                        .map(|a| a.name.clone()),
                }));
                self.record(true);
            }
            Ok(InsertOutcome::Copied) => {
                self.perms = self.d.host.permissions();
                let notice = if self.perms.accessibility == Permission::Granted {
                    message(
                        "Copied to clipboard",
                        &format!(
                            "{app} wasn't in front when the text was ready. Paste with \u{2318}V."
                        ),
                    )
                } else {
                    Notice::CannotType { app }
                };
                self.record(false);
                self.fail(ErrorKind::Insert, Some(notice));
            }
            Ok(InsertOutcome::NoField) => {
                let notice = message(
                    "Copied to clipboard",
                    &format!("No text field was selected in {app}. Paste with \u{2318}V."),
                );
                self.record(false);
                self.fail(ErrorKind::Insert, Some(notice));
            }
            Err(e) => {
                tracing::warn!("insert failed: {e}");
                let _ = self.d.host.copy(text);
                self.record(false);
                self.fail(ErrorKind::Insert, None);
            }
        }
    }

    fn record(&mut self, inserted: bool) {
        let Some(s) = self.session.as_mut() else {
            return;
        };
        if let Some(id) = s.hist_id {
            if inserted {
                self.d.history.mark_inserted(id);
                self.d.app.broadcast(Message::HistoryChanged);
                self.refresh_recent();
            }
            return;
        }
        if self.cfg.history.keep_days == 0 {
            return;
        }
        let audio = (self.cfg.history.keep_audio && !s.audio.is_empty())
            .then(|| std::mem::take(&mut s.audio));
        let rec = Record {
            started_at_ms: s.started_ms,
            ended_at_ms: hark_store::now_ms(),
            app: s.app.as_ref().map(|a| a.name.clone()),
            bundle_id: s.app.as_ref().and_then(|a| a.bundle_id.clone()),
            engine: self.cfg.engine.name.clone(),
            duration_s: s.samples_total as f64 / 16_000.0,
            inserted,
            segments: s
                .segments
                .iter()
                .cloned()
                .zip(s.clean_ms.iter().copied())
                .collect(),
            audio,
        };
        s.hist_id = self.d.history.record(rec);
        if s.hist_id.is_some() {
            self.d.app.broadcast(Message::HistoryChanged);
            self.refresh_recent();
        }
    }

    fn on_overlay(&mut self, action: OverlayAction) {
        match action {
            OverlayAction::Insert => {
                if self.state_kind() == StateKind::Ready {
                    self.step(Event::KeyDown);
                }
            }
            OverlayAction::Copy => self.copy_result(),
            OverlayAction::Dismiss => {
                if self.sticky.take().is_none() && self.state_kind() == StateKind::Ready {
                    self.step(Event::Esc);
                }
            }
            OverlayAction::Undo => {
                if self.state_kind() == StateKind::Inserted {
                    self.step(Event::Esc);
                }
            }
            OverlayAction::OpenSettings => {
                let pane = match self.sticky.take() {
                    Some(Notice::MicDenied) => Pane::Microphone,
                    _ => Pane::Accessibility,
                };
                self.d.host.open_pane(pane);
            }
            OverlayAction::OpenHarkSettings => {
                self.sticky = None;
                self.open_page(AppPage::Settings);
            }
            OverlayAction::ShowLog => self.d.host.open_logs(),
            OverlayAction::Expired => {
                if self.hint.take().is_some() {
                    self.last_view = None;
                    return;
                }
                self.suppressed = self.last_view.take();
                self.expire_machine();
            }
        }
    }

    /// The one place a [`Command`] happens, whether a menu row or a key asked for it.
    fn run(&mut self, command: Command) {
        match command {
            Command::StartDictation => {
                if self.state_kind() != StateKind::Listening {
                    self.fn_down(self.now());
                }
            }
            Command::Finish => {
                if self.state_kind() == StateKind::Listening {
                    let toggle = self.cfg.shortcut.mode == hark_core::session::ShortcutMode::Toggle;
                    self.step(if toggle { Event::KeyDown } else { Event::KeyUp });
                }
            }
            Command::Cancel => self.step(Event::Esc),
            Command::PasteLast => self.paste_last(),
            Command::CopyRecent(n) => self.copy_recent(n),
            Command::ToggleCleanup => {
                let on = self.cfg.cleanup.backend != hark_config::CleanupBackend::Off;
                self.write_setting("cleanup", "backend", if on { "off" } else { "llama" });
            }
            Command::ToggleAutoInsert => {
                let auto = self.cfg.behaviour.after == hark_core::session::AfterMode::Insert;
                self.write_setting("behaviour", "after", if auto { "review" } else { "insert" });
            }
        }
    }

    fn write_setting(&mut self, section: &str, key: &str, value: &str) {
        if let Err(e) = self.d.host.write_config_str(section, key, value) {
            tracing::warn!("cannot save {section}.{key}: {e}");
            self.last_menu = None;
            self.show_hint("Couldn't save that setting");
        }
    }

    fn can_paste(&self) -> bool {
        !self.recent.is_empty()
            && !self.paused
            && self.perms.accessibility == Permission::Granted
            && matches!(
                self.state_kind(),
                StateKind::Idle
                    | StateKind::Inserted
                    | StateKind::NothingHeard
                    | StateKind::Cancelled
                    | StateKind::Error
            )
    }

    fn refresh_recent(&mut self) {
        self.recent = self.d.history.recent(RECENT_KEPT);
    }

    fn paste_last(&mut self) {
        if !self.can_paste() {
            return;
        }
        let Some(entry) = self.recent.first().cloned() else {
            return;
        };
        self.sticky = None;
        self.hint = None;
        let id = self.next_session_id;
        self.next_session_id += 1;
        let mut session = self.new_session(id, self.now());
        session.raw = entry.raw;
        session.final_text = entry.text.clone();
        session.hist_id = Some(entry.id);
        self.session = Some(session);
        self.step(Event::Paste(entry.text));
        self.render();
    }

    fn copy_recent(&mut self, n: usize) {
        let Some(text) = self.recent.get(n).map(|e| e.text.clone()) else {
            return;
        };
        match self.d.host.copy(&text) {
            Ok(()) => self.show_hint("Copied to the clipboard"),
            Err(e) => {
                tracing::warn!("copy failed: {e}");
                self.show_hint("Couldn't copy");
            }
        }
    }

    fn on_menu(&mut self, action: MenuAction) {
        match action {
            MenuAction::OpenSettingsApp => self.open_page(AppPage::Settings),
            MenuAction::OpenHistory => self.open_page(AppPage::History),
            MenuAction::TogglePause => {
                self.paused = !self.paused;
                if self.paused && self.state_kind() == StateKind::Listening {
                    self.step(Event::Esc);
                }
            }
            MenuAction::CheckForUpdates => {
                self.start_update_check(true);
                self.open_page(AppPage::About);
            }
            MenuAction::OpenUpdate => self.open_page(AppPage::About),
            MenuAction::Run(command) => self.run(command),
            MenuAction::Quit => self.queue_quit(),
            MenuAction::DownloadModel => {
                if !matches!(self.model, ModelFact::Downloading(_)) {
                    self.own_download = true;
                    self.model = ModelFact::Downloading(0);
                    self.d.models.start_download(&self.cfg.engine.name);
                }
            }
            MenuAction::AllowMicrophone => {
                if self.perms.microphone == Permission::NotDetermined {
                    self.d.host.request_microphone();
                } else {
                    self.d.host.open_pane(Pane::Microphone);
                }
            }
            MenuAction::AllowAccessibility => {
                self.d.host.request_accessibility();
                self.d.host.open_pane(Pane::Accessibility);
            }
        }
    }

    /// Opens the welcome flow when the user has not finished it yet.
    pub fn open_first_run(&mut self) {
        if !self.cfg.behaviour.first_run_done && self.settings_available {
            self.open_page(AppPage::Welcome);
        }
    }

    fn open_page(&mut self, page: AppPage) {
        self.track_frontmost();
        let running = self.d.app.navigate(page);
        self.d
            .host
            .open_settings_app((!running).then(|| page.as_arg()));
    }

    fn track_frontmost(&mut self) {
        if let Some(app) = self.d.host.frontmost_app()
            && !app
                .bundle_id
                .as_deref()
                .is_some_and(|b| b.starts_with(HARK_BUNDLE_PREFIX))
        {
            self.last_app = Some(app);
        }
    }

    fn on_app(&mut self, client: u64, msg: Message) {
        match msg {
            Message::Subscribe => {
                self.d.app.subscribe(client);
                self.refresh_permissions();
                let status = self.status();
                self.d.app.send_to(client, Message::Status(status));
                let info = self.update_info();
                self.d.app.send_to(client, Message::UpdateStatus(info));
            }
            Message::GetStatus => {
                self.refresh_permissions();
                let status = self.status();
                self.d.app.send_to(client, Message::Status(status));
                let info = self.update_info();
                self.d.app.send_to(client, Message::UpdateStatus(info));
            }
            Message::CheckForUpdates => self.start_update_check(true),
            Message::DownloadUpdate => self.start_update_download(),
            Message::CancelUpdate => self.cancel_update_download(),
            Message::InstallUpdate => self.start_update_install(),
            Message::RequestPermission { kind } => {
                match kind {
                    PermissionKind::Microphone => self.d.host.request_microphone(),
                    PermissionKind::Accessibility => self.d.host.request_accessibility(),
                }
                self.refresh_permissions();
            }
            Message::RecordShortcut => self.start_recording(client),
            Message::CancelRecordShortcut => {
                if self.recording.as_ref().is_some_and(|r| r.client == client) {
                    self.finish_recording(RecordOutcome::Cancelled);
                }
            }
            Message::OpenSystemSettings { pane } => self.d.host.open_pane(match pane {
                SettingsPane::Microphone => Pane::Microphone,
                SettingsPane::Accessibility => Pane::Accessibility,
                SettingsPane::Keyboard => Pane::Keyboard,
            }),
            Message::TestDictation { action } => self.on_test_dictation(action),
            Message::InsertText { text } => self.insert_for_app(&text),
            other => tracing::debug!(?other, "ignored app message"),
        }
    }

    fn on_test_dictation(&mut self, action: TestAction) {
        let listening = self.state_kind() == StateKind::Listening;
        match action {
            TestAction::Start if !listening => self.run(Command::StartDictation),
            TestAction::Stop if listening => self.run(Command::Finish),
            _ => {}
        }
    }

    fn insert_for_app(&mut self, text: &str) {
        if !matches!(
            self.state_kind(),
            StateKind::Idle | StateKind::Inserted | StateKind::NothingHeard | StateKind::Cancelled
        ) {
            return;
        }
        let error = |c: &mut Self, message: &str| {
            c.d.app.broadcast(Message::Event(AppEvent::Error {
                kind: ErrorKind::Insert,
                message: message.into(),
            }));
        };
        let Some(app) = self.last_app.clone() else {
            let _ = self.d.host.copy(text);
            error(self, "No app to insert into. The text is on the clipboard.");
            return;
        };
        if !self.d.host.activate(app.pid) {
            let _ = self.d.host.copy(text);
            error(self, "Couldn't switch back. The text is on the clipboard.");
            return;
        }
        match self.d.host.insert(text, Some(app.pid)) {
            Ok(InsertOutcome::Pasted | InsertOutcome::Typed) => {
                self.d.app.broadcast(Message::Event(AppEvent::Inserted {
                    text: text.to_owned(),
                    app: Some(app.name),
                }));
            }
            Ok(InsertOutcome::Copied) => {
                error(self, "Couldn't type that. The text is on the clipboard.");
            }
            Ok(InsertOutcome::NoField) => {
                error(
                    self,
                    "No text field was selected. The text is on the clipboard.",
                );
            }
            Err(e) => {
                tracing::warn!("insert for app failed: {e}");
                let _ = self.d.host.copy(text);
                error(self, "Couldn't type that. The text is on the clipboard.");
            }
        }
    }

    fn status(&self) -> Status {
        let p = |p: Permission| match p {
            Permission::Granted => PermissionState::Granted,
            Permission::Denied => PermissionState::Denied,
            Permission::NotDetermined => PermissionState::NotDetermined,
        };
        Status {
            state: self.state_kind(),
            permissions: PermissionsInfo {
                microphone: p(self.perms.microphone),
                accessibility: p(self.perms.accessibility),
            },
            memory: MemoryInfo {
                agent_mb: self.agent_mb,
                worker_mb: self.worker_mb,
                while_talking_mb: self.talking_mb,
            },
            model_ready: self.model == ModelFact::Ready,
            model_download: match self.model {
                ModelFact::Downloading(pct) => Some(pct),
                _ => None,
            },
            paused: self.paused,
            hotkey_ok: self.hotkey_ok,
        }
    }

    fn publish_app(&mut self) {
        let kind = self.state_kind();
        if self.last_state_pub != Some(kind) {
            self.last_state_pub = Some(kind);
            self.d
                .app
                .broadcast(Message::Event(AppEvent::StateChanged { state: kind }));
        }
        let status = self.status();
        if self.last_status.as_ref() != Some(&status) {
            self.d.app.broadcast(Message::Status(status.clone()));
            self.last_status = Some(status);
        }
        let info = self.update_info();
        if self.last_update_pub.as_ref() != Some(&info) {
            self.d.app.broadcast(Message::UpdateStatus(info.clone()));
            self.last_update_pub = Some(info);
        }
    }

    fn update_info(&self) -> UpdateInfo {
        UpdateInfo {
            current: CURRENT_VERSION.to_owned(),
            state: self.update.clone(),
            last_checked_ms: self.update_checked_ms,
        }
    }

    fn available_state(release: &Release) -> UpdateState {
        UpdateState::Available {
            version: release.version.to_string(),
            notes: release.notes.clone(),
            url: release.url.clone(),
        }
    }

    fn update_busy(&self) -> bool {
        matches!(
            self.update,
            UpdateState::Checking | UpdateState::Downloading { .. } | UpdateState::Installing
        )
    }

    fn dictating(&self) -> bool {
        self.session.is_some() || self.state_kind() != StateKind::Idle
    }

    /// Starts the daily check when it is due and nothing else is going on.
    fn auto_check_update(&mut self, now: Instant) {
        if !self.cfg.updates.auto_check {
            self.next_update_check = now + UPDATE_RECHECK_OFF;
        } else if self.dictating() {
            self.next_update_check = now + UPDATE_RETRY_BUSY;
        } else if self.update_busy()
            || matches!(
                self.update,
                UpdateState::Available { .. } | UpdateState::Ready { .. }
            )
        {
            self.next_update_check = now + UPDATE_CHECK_EVERY;
        } else {
            self.next_update_check = now + UPDATE_CHECK_EVERY;
            self.start_update_check(false);
        }
    }

    fn start_update_check(&mut self, manual: bool) {
        if self.update_busy() || matches!(self.update, UpdateState::Ready { .. }) {
            return;
        }
        self.update_job += 1;
        self.update_manual = manual;
        self.update_before_check = std::mem::replace(&mut self.update, UpdateState::Checking);
        self.d
            .host
            .check_for_update(self.update_job, CURRENT_VERSION);
    }

    fn start_update_download(&mut self) {
        let Some(release) = self.update_release.clone() else {
            return;
        };
        if !matches!(self.update, UpdateState::Available { .. }) {
            return;
        }
        self.update_job += 1;
        self.update = UpdateState::Downloading { pct: 0 };
        self.d.host.download_update(self.update_job, release);
    }

    fn cancel_update_download(&mut self) {
        if !matches!(self.update, UpdateState::Downloading { .. }) {
            return;
        }
        self.update_job += 1;
        self.d.host.cancel_update_download();
        self.update = match &self.update_release {
            Some(r) => Self::available_state(r),
            None => UpdateState::Idle,
        };
    }

    fn start_update_install(&mut self) {
        let UpdateState::Ready { .. } = self.update else {
            return;
        };
        let Some(zip) = self.update_zip.clone() else {
            return;
        };
        let fail = |c: &mut Self, reason: &str| {
            c.update = UpdateState::Failed {
                reason: reason.to_owned(),
            };
        };
        if self.dictating() {
            return fail(self, "Finish your dictation first, then update");
        }
        if !self.d.host.signing_identity_present() {
            return fail(self, NO_IDENTITY);
        }
        match self.d.host.install_update(&zip) {
            Ok(()) => {
                self.update = UpdateState::Installing;
                self.installing_since = Some(self.now());
            }
            Err(e) => {
                tracing::warn!("cannot start the installer: {e}");
                fail(self, &format!("Couldn't start the installer: {e}"));
            }
        }
    }

    fn poll_installer(&mut self, now: Instant) {
        let Some(since) = self.installing_since else {
            return;
        };
        let exited = self.d.host.install_exited().is_some();
        if exited || now >= since + INSTALL_TIMEOUT {
            self.installing_since = None;
            self.update = UpdateState::Failed {
                reason: INSTALL_LOG_HINT.into(),
            };
        }
    }

    fn on_update_event(&mut self, event: UpdateEvent) {
        match event {
            UpdateEvent::Checked { job, at_ms, result } => {
                if job != self.update_job || self.update != UpdateState::Checking {
                    return;
                }
                match result {
                    Ok(found) => {
                        self.update_checked_ms = Some(at_ms);
                        match found {
                            CheckResult::UpToDate => {
                                self.update_release = None;
                                self.update = UpdateState::UpToDate {
                                    checked_at_ms: at_ms,
                                };
                            }
                            CheckResult::Available(release) => {
                                self.update = Self::available_state(&release);
                                self.update_release = Some(*release);
                            }
                        }
                    }
                    Err(e) if self.update_manual => {
                        self.update = UpdateState::Failed { reason: e };
                    }
                    Err(e) => {
                        tracing::info!("update check failed: {e}");
                        self.update = self.update_before_check.clone();
                    }
                }
            }
            UpdateEvent::Progress { job, pct } => {
                if job == self.update_job && matches!(self.update, UpdateState::Downloading { .. })
                {
                    self.update = UpdateState::Downloading { pct };
                }
            }
            UpdateEvent::Downloaded { job, result } => {
                if job != self.update_job || !matches!(self.update, UpdateState::Downloading { .. })
                {
                    return;
                }
                match result {
                    Ok(zip) => {
                        let version = self
                            .update_release
                            .as_ref()
                            .map_or_else(String::new, |r| r.version.to_string());
                        self.update_zip = Some(zip);
                        self.update = UpdateState::Ready { version };
                    }
                    Err(reason) => self.update = UpdateState::Failed { reason },
                }
            }
        }
    }

    fn update_menu_version(&self) -> Option<String> {
        match self.update {
            UpdateState::Available { .. }
            | UpdateState::Downloading { .. }
            | UpdateState::Ready { .. } => {
                self.update_release.as_ref().map(|r| r.version.to_string())
            }
            _ => None,
        }
    }

    fn queue_quit(&mut self) {
        let dictating = self.session.is_some()
            && matches!(
                self.state_kind(),
                StateKind::Listening | StateKind::Finishing | StateKind::Cleaning
            );
        if dictating && self.quit_by.is_none() {
            self.quit_by = Some(self.now() + QUIT_GRACE);
            if self.state_kind() == StateKind::Listening {
                let toggle = self.cfg.shortcut.mode == hark_core::session::ShortcutMode::Toggle;
                self.step(if toggle { Event::KeyDown } else { Event::KeyUp });
            }
            return;
        }
        self.finish_quit();
    }

    /// Saves what was heard so far to History (never inserts it), then stops everything.
    fn finish_quit(&mut self) {
        if self
            .session
            .as_ref()
            .is_some_and(|s| !s.segments.is_empty())
        {
            self.record(false);
        }
        self.quit_by = None;
        self.shutdown();
        self.quit_requested = true;
    }

    fn on_config(&mut self, result: Result<Box<Config>, String>) {
        match result {
            Ok(cfg) => {
                self.config_error = false;
                if cfg.captions != self.cfg.captions {
                    self.d.overlay.set_config(cfg.captions.clone());
                }
                let login_changed = cfg.app.open_at_login != self.cfg.app.open_at_login;
                let memory_changed = cfg.memory != self.cfg.memory
                    || (cfg.engine != self.cfg.engine && cfg.memory.load == MemoryLoad::Always);
                if cfg.shortcut.key != self.cfg.shortcut.key {
                    self.d.host.set_shortcut(cfg.shortcut.trigger());
                }
                if cfg.shortcut.paste_last != self.cfg.shortcut.paste_last {
                    self.d.host.set_paste_shortcut(cfg.shortcut.paste_trigger());
                }
                self.cfg = *cfg;
                if login_changed {
                    self.sync_login_item(false);
                }
                self.refresh_models();
                if self.state_kind() == StateKind::Idle {
                    self.apply_machine_config();
                }
                self.d.history.apply_retention(self.cfg.history.keep_days);
                if memory_changed {
                    self.apply_memory(false);
                }
                tracing::info!("config reloaded");
            }
            Err(e) => {
                tracing::warn!("config.toml not applied: {e}");
                self.config_error = true;
            }
        }
    }

    fn on_download(&mut self, d: Download) {
        match d {
            Download::Progress(p) => self.model = ModelFact::Downloading(p),
            Download::Done => {
                self.own_download = false;
                self.model = ModelFact::Missing;
                self.refresh_models();
            }
            Download::Failed(why) => {
                tracing::warn!("model download failed: {why}");
                self.own_download = false;
                self.model = ModelFact::Missing;
                self.sticky = Some(message(
                    "The speech model didn't download",
                    "Check your connection and choose Download speech model again.",
                ));
            }
        }
    }

    fn shutdown(&mut self) {
        self.d.mic.stop();
        self.d.worker.cancel();
        self.d.overlay.hide();
        self.d.host.set_capture_esc(false);
    }

    fn compute_view(&self) -> Option<View> {
        if let Some(n) = &self.sticky {
            return Some(View::Notice(n.clone()));
        }
        if let Some((text, _)) = &self.hint {
            return Some(View::Hint(text.clone()));
        }
        let s = self.session.as_ref();
        Some(match self.machine.state() {
            State::Idle | State::Cancelled { .. } => return None,
            State::Listening { warming } => {
                let s = s?;
                View::Listening {
                    elapsed: Duration::from_secs(
                        self.now().saturating_duration_since(s.fn_down_at).as_secs(),
                    ),
                    warming: *warming,
                    toggle: self.cfg.shortcut.mode == hark_core::session::ShortcutMode::Toggle,
                    shortcut: self.key_label(),
                    app: s.target(),
                    caption: s.caption.clone(),
                    levels: if self.cfg.captions.position == CaptionPosition::Compact {
                        [0; 5]
                    } else {
                        s.meter.levels()
                    },
                }
            }
            State::Finishing | State::Cleaning => View::Working {
                app: s?.target(),
                caption: s?.caption.clone(),
            },
            State::Inserted { .. } => {
                let s = s?;
                View::Inserted {
                    app: s.app_name(),
                    raw: s.raw.clone(),
                    cleaned: s.final_text.clone(),
                    note: s.note.clone(),
                }
            }
            State::Ready { .. } => {
                let s = s?;
                View::Review {
                    app: s.target(),
                    fixes: hark_overlay::diff::fix_count(&s.raw, &s.final_text),
                    raw: s.raw.clone(),
                    cleaned: s.final_text.clone(),
                    shortcut: self.key_label(),
                    copied: s.copied,
                }
            }
            State::NothingHeard { .. } => View::NothingHeard {
                shortcut: self.key_label(),
                toggle: self.cfg.shortcut.mode == hark_core::session::ShortcutMode::Toggle,
            },
            State::Error { .. } => return None,
        })
    }

    fn render(&mut self) {
        let view = self.compute_view();
        let want_esc = self.sticky.is_some()
            || matches!(
                self.state_kind(),
                StateKind::Listening
                    | StateKind::Finishing
                    | StateKind::Cleaning
                    | StateKind::Inserted
                    | StateKind::Ready
            );
        if want_esc != self.last_esc {
            self.last_esc = want_esc;
            self.d.host.set_capture_esc(want_esc);
        }
        if view == self.last_view {
            return;
        }
        if view.is_some() && view == self.suppressed {
            return;
        }
        self.suppressed = None;
        match &view {
            Some(v) => {
                let mark = match (v, self.session.as_mut()) {
                    (View::Listening { .. }, Some(s)) if !s.first_frame_marked => {
                        s.first_frame_marked = true;
                        Some(Mark {
                            metric: "overlay_first_frame",
                            since: s.fn_down_at,
                        })
                    }
                    _ => None,
                };
                self.d.overlay.show(v.clone(), mark);
            }
            None => self.d.overlay.hide(),
        }
        self.last_view = view;
    }

    fn facts(&self) -> Facts {
        Facts {
            state: self.state_kind(),
            listening_s: self.listening_secs(),
            paused: self.paused,
            toggle: self.cfg.shortcut.mode == hark_core::session::ShortcutMode::Toggle,
            perms: self.perms,
            hotkey_ok: self.hotkey_ok,
            model: self.model,
            agent_mb: self.agent_mb,
            worker_mb: self.worker_mb,
            settings_available: self.settings_available,
            config_error: self.config_error,
            shortcut: self.key_label(),
            secure_input: self.secure.clone(),
            update_version: self.update_menu_version(),
            update_checking: self.update == UpdateState::Checking,
            load_always: self.cfg.memory.load == MemoryLoad::Always,
            unload_after_s: self.cfg.memory.unload_after_s,
            can_paste: self.can_paste(),
            paste_chord: self
                .cfg
                .shortcut
                .paste_trigger()
                .map(|_| self.cfg.shortcut.paste_last.clone()),
            recent: self.recent.iter().map(|e| e.text.clone()).collect(),
            cleanup_on: self.cfg.cleanup.backend != hark_config::CleanupBackend::Off,
            auto_insert: self.cfg.behaviour.after == hark_core::session::AfterMode::Insert,
        }
    }

    fn listening_secs(&self) -> u64 {
        match (&self.session, self.state_kind()) {
            (Some(s), StateKind::Listening) => {
                self.now().saturating_duration_since(s.fn_down_at).as_secs()
            }
            _ => 0,
        }
    }

    fn key_label(&self) -> String {
        self.cfg.shortcut.trigger().label()
    }

    fn press_lower(&self) -> String {
        let verb = if self.cfg.shortcut.mode == hark_core::session::ShortcutMode::Toggle {
            "tap"
        } else {
            "hold"
        };
        format!("{verb} {}", self.key_label())
    }

    fn press_upper(&self) -> String {
        let s = self.press_lower();
        let mut chars = s.chars();
        chars
            .next()
            .map_or(s.clone(), |c| c.to_uppercase().chain(chars).collect())
    }

    fn show_hint(&mut self, text: &str) {
        self.hint = Some((text.to_owned(), self.now() + HINT_HOLD));
    }

    fn default_notice(&self, kind: ErrorKind) -> Notice {
        match kind {
            ErrorKind::MicDenied | ErrorKind::MicUnavailable => Notice::MicDenied,
            ErrorKind::ModelLoad => Notice::Problem {
                title: "The speech model didn't load".into(),
                body: format!(
                    "Its files may be damaged or incomplete. Download the model again in Hark Settings, or show the log to see why. {} to try again.",
                    self.press_upper()
                ),
                actions: vec![NoticeAction::OpenHarkSettings, NoticeAction::ShowLog],
            },
            ErrorKind::Transcription => message(
                "Couldn't transcribe that",
                &format!("{} and try again.", self.press_upper()),
            ),
            ErrorKind::Insert => message(
                "Couldn't type that",
                "The text is on the clipboard. Paste with \u{2318}V.",
            ),
        }
    }

    fn copy_result(&mut self) {
        let Some(s) = self.session.as_ref() else {
            return;
        };
        match self.d.host.copy(&s.final_text) {
            Ok(()) => {
                if let Some(s) = self.session.as_mut() {
                    s.copied = true;
                }
            }
            Err(e) => {
                tracing::warn!("copy failed: {e}");
                self.show_hint("Couldn't copy");
            }
        }
    }

    fn note_cleanup(&mut self, cause: &str) {
        if self.cleanup_noted {
            return;
        }
        if let Some(s) = self
            .session
            .as_mut()
            .filter(|s| s.cleanup && s.note.is_none())
        {
            s.note = Some(format!(
                "Clean-up isn't ready \u{2014} inserted as heard. {cause}"
            ));
        }
    }

    fn note_missing_cleanup_model(&mut self) {
        let missing =
            self.cfg.cleanup.backend == hark_config::CleanupBackend::Llama && !self.cleanup_ready;
        if let Some(s) = self
            .session
            .as_mut()
            .filter(|_| missing && !self.cleanup_noted)
        {
            s.note = Some(
                "Clean-up isn't ready \u{2014} inserted as heard. The clean-up model isn't downloaded; add it in Hark Settings."
                    .into(),
            );
        }
    }

    fn poll_secure_input(&mut self) {
        let now = self.d.host.secure_input();
        if now == self.secure {
            return;
        }
        let was_off = self.secure.is_none();
        self.secure = now;
        if self.secure.is_some() && was_off && self.state_kind() == StateKind::Listening {
            self.show_hint("Secure input turned on \u{2014} Hark stopped listening");
            self.step(Event::Esc);
        }
    }

    fn publish_menu(&mut self) {
        self.d.host.set_can_paste(self.can_paste());
        let model = menu::build(&self.facts());
        if self.last_menu.as_ref() != Some(&model) {
            self.d.tray.update(model.clone());
            self.last_menu = Some(model);
        }
    }
}

#[cfg(test)]
#[path = "controller_tests.rs"]
mod tests;
