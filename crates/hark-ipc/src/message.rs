use std::path::PathBuf;

use hark_core::Segment;
use hark_core::session::{ErrorKind, StateKind};
use serde::{Deserialize, Serialize};

/// Version of this protocol. Bump on any incompatible change to frames or messages.
pub const PROTOCOL_VERSION: u32 = 1;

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
        /// Vocabulary to bias the engine toward and to give the cleanup model.
        vocabulary_words: Vec<String>,
        /// `(heard, meant)` replacements applied to engine text.
        replacements: Vec<(String, String)>,
        /// Cleanup model, if cleanup is on.
        cleanup: Option<CleanupSpec>,
        /// CPU threads for the engine; 0 means automatic.
        threads: u32,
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
    /// Agent → app: status snapshot.
    Status {
        /// Current dictation state.
        state: StateKind,
        /// Memory used by the worker and models.
        memory_mb: u64,
        /// Names of the models currently loaded.
        models_loaded: Vec<String>,
        /// Most recent error, if any.
        last_error: Option<String>,
    },
    /// App → agent: start receiving [`Message::Event`]s.
    Subscribe,
    /// Agent → app: a pushed event.
    Event(AppEvent),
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
