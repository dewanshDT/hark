//! Speech-to-text engines.
//!
//! Engines take 16 kHz mono `f32` samples and return text. They run on-device through
//! [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx); this crate never touches the
//! network. Model directories come from `hark-models` (engine ids equal model ids).

mod hotwords;
mod sherpa;
mod spec;

use std::path::Path;

pub use spec::{ENGINE_IDS, EngineInfo, info};

/// Errors from engines.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The engine id is not one of [`ENGINE_IDS`].
    #[error("unknown engine `{0}`")]
    UnknownEngine(String),
    /// A model file expected in the model directory is missing.
    #[error("model file missing: {0}")]
    MissingFile(String),
    /// sherpa-onnx could not create the recognizer (bad model files or runtime error).
    #[error("could not create recognizer for `{0}`")]
    Load(String),
    /// Input audio was unusable.
    #[error("{0}")]
    Input(String),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;

pub use hark_core::Locality;

/// A speech-to-text engine.
pub trait SpeechEngine: Send {
    /// Stable engine id, e.g. `moonshine-tiny`.
    fn id(&self) -> &str;

    /// Where audio is processed.
    fn locality(&self) -> Locality;

    /// Transcribes a whole utterance of 16 kHz mono samples in `[-1, 1]`.
    fn transcribe(&mut self, samples_16k: &[f32]) -> Result<String>;

    /// Whether [`load`] honours the `hotwords` argument for this engine.
    fn supports_hotwords(&self) -> bool;
}

/// Loads an engine from an extracted model directory.
///
/// `hotwords` are ignored (and [`SpeechEngine::supports_hotwords`] is `false`) for engines
/// without contextual biasing.
pub fn load(
    engine_id: &str,
    model_dir: &Path,
    threads: usize,
    hotwords: &[String],
) -> Result<Box<dyn SpeechEngine>> {
    load_with_language(engine_id, model_dir, threads, hotwords, None)
}

/// Like [`load`], with an ISO 639-1 language code for multilingual engines.
///
/// `None`, an empty string or `"auto"` selects automatic detection where the model has it
/// (Whisper, SenseVoice) and English for models that need a language (Canary, Cohere).
/// English-only and language-fixed engines ignore it.
pub fn load_with_language(
    engine_id: &str,
    model_dir: &Path,
    threads: usize,
    hotwords: &[String],
    language: Option<&str>,
) -> Result<Box<dyn SpeechEngine>> {
    let info = spec::info(engine_id).ok_or_else(|| Error::UnknownEngine(engine_id.to_owned()))?;
    Ok(Box::new(sherpa::SherpaEngine::load(
        info, model_dir, threads, hotwords, language,
    )?))
}
