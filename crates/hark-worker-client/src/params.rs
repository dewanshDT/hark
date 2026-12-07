use std::path::PathBuf;

use hark_core::vad::VadConfig;
use hark_ipc::{CleanupSpec, Message};

/// Everything the worker needs to run one dictation session.
#[derive(Debug, Clone, PartialEq)]
pub struct SessionParams {
    /// Identifies the session in logs and storage.
    pub session_id: u64,
    /// Engine id, e.g. `moonshine-base`.
    pub engine: String,
    /// Directory holding the engine's model files.
    pub model_dir: PathBuf,
    /// Spoken language code or `auto`.
    pub language: String,
    /// Vocabulary for the engine (where supported) and the clean-up model.
    pub vocabulary_words: Vec<String>,
    /// `(heard, meant)` replacements applied to engine text.
    pub replacements: Vec<(String, String)>,
    /// Clean-up model, if clean-up is on.
    pub cleanup: Option<CleanupSpec>,
    /// Drop standalone filler words (um, uh) before clean-up.
    pub remove_fillers: bool,
    /// CPU threads for the engine; 0 means automatic.
    pub threads: u32,
    /// Speech detection settings.
    pub vad: VadConfig,
}

impl SessionParams {
    pub(crate) fn into_message(self) -> Message {
        Message::StartSession {
            session_id: self.session_id,
            engine: self.engine,
            model_dir: self.model_dir,
            language: self.language,
            vocabulary_words: self.vocabulary_words,
            replacements: self.replacements,
            cleanup: self.cleanup,
            remove_fillers: self.remove_fillers,
            threads: self.threads,
            vad: self.vad,
        }
    }
}
