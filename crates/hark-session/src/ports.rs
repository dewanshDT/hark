//! What the session host needs from its platform.

use std::path::PathBuf;
use std::time::Duration;

use hark_core::Segment;
use hark_core::session::SessionConfig;
use hark_core::vad::VadConfig;

/// A loaded speech engine.
pub trait Recognizer: Send {
    /// Transcribes one utterance of 16 kHz mono samples.
    fn transcribe(&mut self, samples: &[f32]) -> Result<String, String>;
}

/// What the clean-up model made of one segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Tidied {
    /// The accepted rewrite.
    pub clean: Option<String>,
    /// A rewrite the guard rejected.
    pub rejected: Option<String>,
    /// How long it took.
    pub ms: u64,
}

/// A loaded clean-up model.
pub trait Tidier: Send {
    /// Tidies one segment.
    fn clean(&mut self, text: &str) -> Result<Tidied, String>;
    /// Replaces the vocabulary the model must keep.
    fn set_words(&mut self, words: Vec<String>);
}

/// Everything one session needs from the config, resolved by the backend.
#[derive(Debug, Clone)]
pub struct Settings {
    /// Engine id.
    pub engine: String,
    /// Where the engine's model files are.
    pub model_dir: PathBuf,
    /// Engine threads (0 = pick).
    pub threads: u32,
    /// Spoken language code or `auto`.
    pub language: String,
    /// Words the engine is biased towards; empty when it has no hotwords.
    pub hotwords: Vec<String>,
    /// The vocabulary words, for the clean-up model.
    pub vocabulary_words: Vec<String>,
    /// Heard -> meant replacements.
    pub replacements: Vec<(String, String)>,
    /// Chunking.
    pub vad: VadConfig,
    /// State machine settings; the host forces toggle mode and handles clean-up itself.
    pub session: SessionConfig,
    /// Drop um/uh before delivery.
    pub remove_fillers: bool,
    /// Identifies the clean-up model; `None` runs no clean-up.
    pub cleanup_key: Option<String>,
    /// Unload the models after this long idle; `None` keeps them.
    pub unload_after: Option<Duration>,
    /// Finish a dictation after this much quiet once speech was heard; `None` never does.
    pub auto_stop: Option<Duration>,
    /// Keep each dictation's audio in history.
    pub keep_audio: bool,
}

impl Settings {
    pub(crate) fn engine_key(&self) -> (String, PathBuf, u32, Vec<String>, String) {
        (
            self.engine.clone(),
            self.model_dir.clone(),
            self.threads,
            self.hotwords.clone(),
            self.language.clone(),
        )
    }
}

/// A finished dictation for the history.
#[derive(Debug, Clone)]
pub struct Record {
    /// Start, UTC unix ms.
    pub started_at_ms: i64,
    /// End, UTC unix ms.
    pub ended_at_ms: i64,
    /// The app the text was for.
    pub app: Option<String>,
    /// Engine used.
    pub engine: String,
    /// Audio length in seconds.
    pub duration_s: f64,
    /// Whether the text went into the app.
    pub inserted: bool,
    /// Segments with their clean-up time.
    pub segments: Vec<(Segment, Option<u64>)>,
    /// The audio, when kept.
    pub audio: Option<Vec<f32>>,
}

/// The platform: config, models and history.
pub trait Backend: Send {
    /// The current settings (re-read when the config file changed).
    fn settings(&mut self) -> Result<Settings, String>;
    /// Loads the speech engine.
    fn load_engine(&mut self, settings: &Settings) -> Result<Box<dyn Recognizer>, String>;
    /// Loads the clean-up model, if `settings.cleanup_key` asks for one.
    fn load_tidier(&mut self, settings: &Settings) -> Result<Option<Box<dyn Tidier>>, String>;
    /// Stores a dictation and returns its id.
    fn record(&mut self, rec: Record) -> Option<u64>;
    /// Marks a stored dictation as inserted.
    fn mark_inserted(&mut self, id: u64);
}
