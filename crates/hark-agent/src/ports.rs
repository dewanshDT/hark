//! The small traits the controller talks to, so tests can drive it with fakes.

use std::path::{Path, PathBuf};
use std::time::Instant;

use hark_config::{Captions, Config};
use hark_core::Segment;
use hark_ipc::{AppPage, Message};
use hark_overlay::{OverlayAction, View};
use hark_platform::{AppInfo, InsertOutcome, KeyMsg, Pane, Permissions, SecureInput, Shortcut};
use hark_update::{CheckResult, Release};
use hark_worker_client::{SessionParams, WorkerEvent};

use crate::menu::{MenuAction, MenuModel};

/// Everything the controller reacts to, delivered on one channel.
#[derive(Debug)]
pub enum Input {
    /// A key event from the tap.
    Key(KeyMsg),
    /// A 30 ms mic frame, tagged with the session it belongs to.
    Audio {
        /// Session the frame was captured for.
        session: u64,
        /// 16 kHz mono samples.
        samples: Vec<f32>,
    },
    /// The mic stream ended and every frame has been delivered.
    MicClosed {
        /// Session whose mic closed.
        session: u64,
    },
    /// An event from worker process number `worker`.
    Worker {
        /// Which worker process sent it.
        worker: u64,
        /// What it said.
        event: WorkerEvent,
    },
    /// A button or timer in the overlay.
    Overlay(OverlayAction),
    /// A menu bar item.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Menu(MenuAction),
    /// The user opened Hark.app again, or launched it by hand: show Hark Settings.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Reopen,
    /// The config file changed.
    Config(Result<Box<Config>, String>),
    /// Progress of a model download.
    Download(Download),
    /// Progress of an update check or download.
    Update(UpdateEvent),
    /// A message from a Hark Settings client.
    App {
        /// Which connection sent it.
        client: u64,
        /// What it said.
        msg: Message,
    },
    /// Shut everything down.
    Quit,
}

/// Progress of the speech model download.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Download {
    /// Percent done.
    Progress(u8),
    /// Installed.
    Done,
    /// Failed, with the reason.
    Failed(String),
}

/// What the update worker threads report. `job` ties an event to the request that caused it, so
/// a cancelled download cannot finish a newer one.
#[derive(Debug)]
pub enum UpdateEvent {
    /// A check finished.
    Checked {
        /// The request.
        job: u64,
        /// When it finished, UTC unix ms.
        at_ms: i64,
        /// What GitHub said, or why it failed.
        result: Result<CheckResult, String>,
    },
    /// Percent of the download done.
    Progress {
        /// The request.
        job: u64,
        /// Percent.
        pct: u8,
    },
    /// The download finished.
    Downloaded {
        /// The request.
        job: u64,
        /// The verified zip, or why it failed.
        result: Result<PathBuf, String>,
    },
}

/// Monotonic time, replaceable in tests.
pub trait Clock {
    /// Now.
    fn now(&self) -> Instant;
}

/// Why the mic could not start.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MicError {
    /// No usable input device.
    Unavailable(String),
}

/// Microphone capture. Frames arrive as [`Input::Audio`]; after [`Mic::stop`] every captured
/// frame is delivered and then one [`Input::MicClosed`].
pub trait Mic {
    /// Opens the mic for `session`. `device` is empty for the system default.
    fn start(&mut self, session: u64, device: &str) -> Result<(), MicError>;
    /// Closes the mic; safe to call when it is not open.
    fn stop(&mut self);
}

/// What starting (or finding) the worker process cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spawn {
    /// Identifies the process in [`Input::Worker`].
    pub id: u64,
    /// A new process was started.
    pub cold: bool,
    /// Time to start and connect, in ms (0 when warm).
    pub spawn_ms: u64,
}

/// The speech worker, as the controller sees it. Events come back as [`Input::Worker`].
pub trait WorkerPort {
    /// Whether a worker process is connected.
    fn is_alive(&self) -> bool;
    /// Starts a worker unless one is alive. `idle_exit_secs` is how long it lives idle.
    fn ensure_running(&mut self, idle_exit_secs: u64) -> Result<Spawn, String>;
    /// Process id of the live worker.
    fn pid(&self) -> Option<u32>;
    /// Begins a session.
    fn start_session(&mut self, params: SessionParams) -> Result<(), String>;
    /// Sends audio for the running session.
    fn send_audio(&mut self, samples: &[f32]) -> Result<(), String>;
    /// Says the audio is over.
    fn end_audio(&mut self) -> Result<(), String>;
    /// Drops the session.
    fn cancel(&mut self);
    /// Loads the models for `params` without starting a session.
    fn preload(&mut self, params: SessionParams) -> Result<(), String>;
    /// Changes how long a running worker may idle; no effect when none runs.
    fn set_idle_exit(&mut self, secs: u64);
}

/// A latency to log once the view has actually been drawn.
#[derive(Debug, Clone, Copy)]
pub struct Mark {
    /// Metric name.
    pub metric: &'static str,
    /// Where the clock started.
    pub since: Instant,
}

/// The caption overlay.
pub trait OverlaySink {
    /// Shows `view`; logs `mark` once it is drawn.
    fn show(&mut self, view: View, mark: Option<Mark>);
    /// Hides the overlay.
    fn hide(&mut self);
    /// Applies new caption settings.
    fn set_config(&mut self, cfg: Captions);
}

/// The menu bar item.
pub trait Tray {
    /// Replaces the icon and menu.
    fn update(&mut self, model: MenuModel);
}

/// The operating system: permissions, the focused app, typing and the key tap.
pub trait Host {
    /// The app that has focus now.
    fn frontmost_app(&self) -> Option<AppInfo>;
    /// Types or pastes `text` into `target`.
    fn insert(&mut self, text: &str, target: Option<i32>) -> Result<InsertOutcome, String>;
    /// Puts `text` on the clipboard.
    fn copy(&mut self, text: &str) -> Result<(), String>;
    /// Sends undo to `pid`; false when it is no longer in front.
    fn undo(&mut self, pid: i32) -> bool;
    /// Current permissions.
    fn permissions(&self) -> Permissions;
    /// Triggers the microphone prompt.
    fn request_microphone(&mut self);
    /// Triggers the Accessibility prompt.
    fn request_accessibility(&mut self);
    /// Opens a System Settings pane.
    fn open_pane(&mut self, pane: Pane);
    /// Whether esc is consumed while Hark's result is on screen.
    fn set_capture_esc(&mut self, on: bool);
    /// Brings the app `pid` to the front; false if it did not get focus.
    fn activate(&mut self, pid: i32) -> bool;
    /// Watches this key from now on; applies to a running tap and to one started later.
    fn set_shortcut(&mut self, _shortcut: Shortcut) {}
    /// Watches this chord for "paste the last dictation"; `None` stops watching it.
    fn set_paste_shortcut(&mut self, _shortcut: Option<Shortcut>) {}
    /// Whether the paste chord has anything to do; it is swallowed only while true.
    fn set_can_paste(&mut self, _can: bool) {}
    /// Makes sure the key tap runs; false when it cannot (permission missing).
    fn ensure_hotkey(&mut self) -> bool;
    /// Reports the next shortcut the user presses as a key event instead of watching for the
    /// dictation shortcut; false when there is no tap to do it with.
    fn set_recording(&mut self, _on: bool) -> bool {
        false
    }
    /// Whether `Hark Settings.app` is installed beside this app.
    fn settings_app_available(&self) -> bool;
    /// Launches the settings app, optionally on a page.
    fn open_settings_app(&mut self, page: Option<&str>);
    /// Registers or unregisters Hark as a login item.
    fn set_login_item(&mut self, enabled: bool) -> Result<(), String>;
    /// Whether Hark is registered as a login item.
    fn login_item_enabled(&self) -> bool;
    /// Plays the short sound that marks the start of listening, without blocking.
    fn play_start_sound(&mut self);
    /// Resident memory of a process (`None` means this one), in bytes.
    fn rss_bytes(&self, pid: Option<u32>) -> Option<u64>;
    /// Whether secure keyboard input is on, which hides the shortcut from the key tap.
    fn secure_input(&self) -> Option<SecureInput> {
        None
    }
    /// Shows the log folder.
    fn open_logs(&mut self) {}
    /// Starts looking for a newer release; the answer arrives as [`UpdateEvent::Checked`].
    fn check_for_update(&mut self, _job: u64, _current: &str) {}
    /// Starts downloading `release`; progress arrives as [`UpdateEvent`]s.
    fn download_update(&mut self, _job: u64, _release: Release) {}
    /// Stops the running update download.
    fn cancel_update_download(&mut self) {}
    /// Runs the bundled installer on `zip`, detached, so it can quit and replace this app.
    fn install_update(&mut self, _zip: &Path) -> Result<(), String> {
        Err("not supported".into())
    }
    /// Whether the installer started by [`Host::install_update`] has exited while Hark still
    /// runs, and if so whether it succeeded.
    fn install_exited(&mut self) -> Option<bool> {
        None
    }
    /// Whether the local code-signing identity exists, which an in-app update needs to keep
    /// the user's permissions.
    fn signing_identity_present(&self) -> bool {
        true
    }
    /// Consumes the marker an in-app update leaves so the next launch opens About.
    fn take_after_update_marker(&mut self) -> bool {
        false
    }
    /// Writes a string into config.toml, keeping comments and the other keys.
    fn write_config_str(&mut self, _section: &str, _key: &str, _value: &str) -> Result<(), String> {
        Err("not supported".into())
    }
    /// Writes a boolean into config.toml so the file matches what really happened.
    fn write_config_bool(
        &mut self,
        _section: &str,
        _key: &str,
        _value: bool,
    ) -> Result<(), String> {
        Err("not supported".into())
    }
}

/// The connections to Hark Settings. Writes never block the controller.
pub trait AppBus {
    /// Remembers that `client` wants status and events.
    fn subscribe(&mut self, client: u64);
    /// Sends `msg` to one client.
    fn send_to(&mut self, client: u64, msg: Message);
    /// Sends `msg` to every subscribed client.
    fn broadcast(&mut self, msg: Message);
    /// Tells every connected client to show `page`; false when none is connected.
    fn navigate(&mut self, page: AppPage) -> bool;
}

/// One finished dictation, for history.
#[derive(Debug, Clone, PartialEq)]
pub struct Record {
    /// Start, UTC unix ms.
    pub started_at_ms: i64,
    /// End, UTC unix ms.
    pub ended_at_ms: i64,
    /// App the text was for.
    pub app: Option<String>,
    /// Its bundle id (logged; the store has no column for it).
    pub bundle_id: Option<String>,
    /// Engine used.
    pub engine: String,
    /// Audio length in seconds.
    pub duration_s: f64,
    /// Whether the text went into the app.
    pub inserted: bool,
    /// Segments with their clean-up time.
    pub segments: Vec<(Segment, Option<u64>)>,
    /// The recording, when the user keeps recordings.
    pub audio: Option<Vec<f32>>,
}

/// A stored dictation, as the menu and paste-last need it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// Store id.
    pub id: u64,
    /// The text that was (or would have been) inserted.
    pub text: String,
    /// What the engine heard, before clean-up.
    pub raw: String,
}

/// Where finished dictations go.
pub trait History {
    /// The latest dictations with text, newest first.
    fn recent(&mut self, limit: usize) -> Vec<Entry>;
    /// Stores a dictation and returns its id.
    fn record(&mut self, rec: Record) -> Option<u64>;
    /// Marks a stored dictation as inserted.
    fn mark_inserted(&mut self, id: u64);
    /// Deletes entries older than `keep_days` (`-1` keeps everything).
    fn apply_retention(&mut self, keep_days: i32);
}

/// Model files on disk.
pub trait Models {
    /// Where the installed speech model for `engine` lives.
    fn speech_dir(&self, engine: &str) -> Option<PathBuf>;
    /// The installed clean-up model named by `[cleanup] model`.
    fn cleanup_model(&self, model: &str) -> Option<PathBuf>;
    /// Starts downloading the speech model; progress arrives as [`Input::Download`].
    fn start_download(&mut self, engine: &str);
    /// Percent done while another process (Hark Settings) downloads the speech model.
    fn downloading(&self, _engine: &str) -> Option<u8> {
        None
    }
}
