use std::path::PathBuf;

use hark_core::Segment;
use hark_core::session::{ErrorKind, StateKind};
use hark_core::vad::VadConfig;
use serde::{Deserialize, Serialize};

/// Version of this protocol. Bump on any incompatible change to frames or messages.
pub const PROTOCOL_VERSION: u32 = 8;

/// Which process is speaking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Role {
    /// The long-running background agent (hotkey, mic, orchestration).
    Agent,
    /// The speech worker (engines and cleanup model).
    Worker,
    /// The user-facing app (settings, history, overlay).
    App,
}

/// Which model the worker should run for cleanup.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupSpec {
    /// Path to the GGUF file.
    pub model_path: PathBuf,
    /// CPU threads; 0 means automatic.
    pub threads: u32,
}

/// What kind of failure the worker is reporting.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WorkerErrorKind {
    /// A model could not be loaded.
    ModelLoad,
    /// The engine failed on audio.
    Transcription,
    /// The cleanup model failed.
    Cleanup,
    /// The agent sent something unexpected.
    Protocol,
}

/// One permission's state, as the app shows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionState {
    /// Allowed.
    Granted,
    /// Refused, or not granted.
    Denied,
    /// The user has not been asked yet.
    NotDetermined,
}

/// The permissions Hark.app (the agent) holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PermissionsInfo {
    /// Microphone capture.
    pub microphone: PermissionState,
    /// Seeing the shortcut and typing into other apps.
    pub accessibility: PermissionState,
}

/// Which permission prompt to trigger.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PermissionKind {
    /// Microphone.
    Microphone,
    /// Accessibility.
    Accessibility,
}

/// A System Settings pane to open.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SettingsPane {
    /// Privacy & Security > Microphone.
    Microphone,
    /// Privacy & Security > Accessibility.
    Accessibility,
    /// Keyboard (the fn key action).
    Keyboard,
}

/// A page of Hark Settings.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AppPage {
    /// The settings sections.
    Settings,
    /// Dictation history.
    History,
    /// The first-run welcome flow.
    Welcome,
    /// Settings, on the About section.
    About,
}

impl AppPage {
    /// The value of the `--page` command-line argument.
    pub fn as_arg(self) -> &'static str {
        match self {
            AppPage::Settings => "settings",
            AppPage::History => "history",
            AppPage::Welcome => "welcome",
            AppPage::About => "about",
        }
    }
}

/// Start or stop a dictation on the app's behalf.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TestAction {
    /// As if fn went down.
    Start,
    /// As if fn came up (or was tapped again in toggle mode).
    Stop,
}

/// Memory use, in whole megabytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct MemoryInfo {
    /// The agent, now.
    pub agent_mb: Option<u64>,
    /// The worker, now (absent while no worker runs).
    pub worker_mb: Option<u64>,
    /// The worker's size the last time it was seen running.
    pub while_talking_mb: Option<u64>,
}

/// How recording a shortcut ended.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum RecordOutcome {
    /// The user pressed an allowed shortcut; `key` is its config string.
    Recorded {
        /// Canonical `[shortcut] key` value, e.g. `right_ctrl`.
        key: String,
    },
    /// The user pressed something Hark cannot use.
    Rejected {
        /// Why, in words for the user.
        reason: String,
    },
    /// esc, or the app cancelled.
    Cancelled,
    /// Nothing was pressed in time.
    TimedOut,
    /// The agent cannot watch keys right now (Accessibility is missing).
    Unavailable {
        /// Why, in words for the user.
        reason: String,
    },
}

/// A snapshot of everything the app shows about the agent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Status {
    /// Dictation state.
    pub state: StateKind,
    /// Permissions held by Hark.app.
    pub permissions: PermissionsInfo,
    /// Memory use.
    pub memory: MemoryInfo,
    /// The speech model is installed.
    pub model_ready: bool,
    /// Percent downloaded while the speech model downloads.
    pub model_download: Option<u8>,
    /// The user paused dictation.
    pub paused: bool,
    /// The fn key tap is running.
    pub hotkey_ok: bool,
}

/// Where the update check, download and install stand.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum UpdateState {
    /// Nothing has been checked yet.
    Idle,
    /// Asking GitHub for the latest release.
    Checking,
    /// This build is the newest.
    UpToDate {
        /// When the check finished, UTC unix ms.
        checked_at_ms: i64,
    },
    /// A newer release exists.
    Available {
        /// Its version, such as `0.4.0`.
        version: String,
        /// Release notes, as Markdown.
        notes: String,
        /// The release page.
        url: String,
    },
    /// The new version is downloading.
    Downloading {
        /// Percent done.
        pct: u8,
    },
    /// Downloaded and verified; installing needs a restart.
    Ready {
        /// The version that will be installed.
        version: String,
    },
    /// The installer is replacing Hark; it will reopen by itself.
    Installing,
    /// The last check, download or install failed.
    Failed {
        /// Why, in words for the user.
        reason: String,
    },
}

/// What the agent reports about updates.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UpdateInfo {
    /// The running Hark's version.
    pub current: String,
    /// Where things stand.
    pub state: UpdateState,
    /// When the last check finished, UTC unix ms.
    pub last_checked_ms: Option<i64>,
}

/// Things the agent pushes to subscribed apps.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum AppEvent {
    /// The dictation state changed.
    StateChanged {
        /// New state.
        state: StateKind,
    },
    /// Live caption text.
    Caption {
        /// Text so far.
        text: String,
        /// How many leading words will not change any more.
        stable_words: usize,
    },
    /// Text was inserted into the focused app.
    Inserted {
        /// What was inserted.
        text: String,
        /// Name of the app it went into, when known.
        app: Option<String>,
    },
    /// Something failed.
    Error {
        /// What failed.
        kind: ErrorKind,
        /// Human-readable detail.
        message: String,
    },
}

/// Every control message. Serialised as JSON with a `type` tag in snake_case.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Message {
    /// First message each side sends.
    Hello {
        /// Sender's [`PROTOCOL_VERSION`].
        protocol: u32,
        /// Sender's role.
        role: Role,
        /// Sender's process id.
        pid: u32,
    },

    /// Agent → worker: begin a dictation session; audio frames follow.
    StartSession {
        /// Identifies the session in logs and storage.
        session_id: u64,
        /// Engine name, e.g. `moonshine-base`.
        engine: String,
        /// Directory holding the engine's model files.
        model_dir: PathBuf,
        /// Spoken language code (`en`, `de`, ...) or `auto` for engines that detect it.
        language: String,
        /// Vocabulary to bias the engine toward and to give the cleanup model.
        vocabulary_words: Vec<String>,
        /// `(heard, meant)` replacements applied to engine text.
        replacements: Vec<(String, String)>,
        /// Cleanup model, if cleanup is on.
        cleanup: Option<CleanupSpec>,
        /// Drop standalone filler words (um, uh) before cleanup.
        remove_fillers: bool,
        /// CPU threads for the engine; 0 means automatic.
        threads: u32,
        /// Speech detection settings for this session.
        vad: VadConfig,
    },
    /// Agent → worker: change how long the worker may sit idle before it exits.
    SetIdleExit {
        /// Seconds of idleness before exit.
        secs: u64,
    },
    /// Agent → worker: no more audio for this session; finish and report.
    EndAudio,
    /// Agent → worker: drop the session and keep nothing.
    Cancel,
    /// Agent → worker: exit.
    Shutdown,

    /// Worker → agent: models are loaded and the session can take audio.
    Ready {
        /// How long loading took.
        load_ms: u64,
    },
    /// Worker → agent: live caption text.
    Partial {
        /// Text so far.
        text: String,
        /// How many leading words are stable.
        stable_words: usize,
    },
    /// Worker → agent: the voice detector started or stopped hearing speech.
    Speech {
        /// True while speech is in progress.
        active: bool,
    },
    /// Worker → agent: a transcribed chunk.
    Segment(Segment),
    /// Worker → agent: cleanup result for segment `index`.
    Cleaned {
        /// Index of the segment, in the order the worker sent them.
        index: usize,
        /// Accepted rewrite.
        clean: Option<String>,
        /// Rewrite that failed the guard.
        rejected: Option<String>,
        /// Cleanup time.
        clean_ms: u64,
    },
    /// Worker → agent: everything for the session has been sent.
    SessionDone,
    /// Worker → agent: something failed.
    WorkerError {
        /// What failed.
        kind: WorkerErrorKind,
        /// Human-readable detail.
        message: String,
    },

    /// App → agent: ask for a status snapshot.
    GetStatus,
    /// Agent → app: status snapshot; sent on [`Message::Subscribe`] and whenever a field changes.
    Status(Status),
    /// App → agent: start receiving [`Message::Status`] and [`Message::Event`]s.
    Subscribe,
    /// Agent → app: a pushed event.
    Event(AppEvent),
    /// App → agent: `config.toml` was edited; read it now instead of waiting for the watcher.
    ReloadConfig,
    /// App → agent: look for a newer release now.
    CheckForUpdates,
    /// App → agent: download the available update.
    DownloadUpdate,
    /// App → agent: install the downloaded update; Hark quits and reopens.
    InstallUpdate,
    /// App → agent: stop a running update download.
    CancelUpdate,
    /// Agent → app: update status; sent on [`Message::Subscribe`] and [`Message::GetStatus`]
    /// (after the [`Message::Status`]) and whenever it changes.
    UpdateStatus(UpdateInfo),
    /// App → agent: trigger a permission prompt.
    RequestPermission {
        /// Which permission.
        kind: PermissionKind,
    },
    /// App → agent: open a System Settings pane.
    OpenSystemSettings {
        /// Which pane.
        pane: SettingsPane,
    },
    /// App → agent: capture the next shortcut the user presses; answered by
    /// [`Message::ShortcutRecorded`]. Dictation does not start meanwhile.
    RecordShortcut,
    /// App → agent: stop recording; answered by [`RecordOutcome::Cancelled`].
    CancelRecordShortcut,
    /// Agent → app: how recording ended.
    ShortcutRecorded {
        /// The result.
        outcome: RecordOutcome,
    },
    /// App → agent: begin or end a dictation as if fn were pressed, for the app's own text field.
    TestDictation {
        /// Start or stop.
        action: TestAction,
    },
    /// App → agent: insert `text` into the app that was in front before Hark Settings.
    InsertText {
        /// Text to insert.
        text: String,
    },
    /// Agent → app: show this page.
    Navigate {
        /// The page.
        page: AppPage,
    },
    /// Either way: `config.toml` changed on disk; reload.
    ConfigChanged,
    /// Either way: session history changed; refresh lists.
    HistoryChanged,
}

impl Message {
    /// The `Hello` for this process.
    pub fn hello(role: Role) -> Self {
        Message::Hello {
            protocol: PROTOCOL_VERSION,
            role,
            pid: std::process::id(),
        }
    }
}
