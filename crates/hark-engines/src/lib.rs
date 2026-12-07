//! Speech-to-text engines.
//!
//! Engines take 16 kHz mono `f32` samples and return text. They run on-device through
//! [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx); this crate never touches the
//! network. Model directories come from `hark-models` (engine ids equal model ids).

mod chunks;
mod hotwords;
pub mod memory;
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
    /// The model cannot transcribe the configured language.
    #[error("{engine} does not support the language `{language}`")]
    UnsupportedLanguage {
        /// Engine id.
        engine: String,
        /// Requested language.
        language: String,
    },
    /// Not enough free memory to load the model.
    #[error(
        "not enough free memory for {engine}: needs about {needed_mb} MB, {available_mb} MB available"
    )]
    NotEnoughMemory {
        /// Engine id.
        engine: String,
        /// Memory the model needs, MiB.
        needed_mb: u64,
        /// Memory available, MiB.
        available_mb: u64,
    },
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

/// Extra memory kept free on top of a model's working set.
pub const MEMORY_MARGIN_MB: u64 = 300;

/// Checks that `engine_id` can run `language` (`"auto"` needs a model that detects it).
///
/// `None` and the empty string skip the check.
pub fn check_language(engine_id: &str, language: Option<&str>) -> Result<()> {
    let Some(language) = language.filter(|l| !l.is_empty()) else {
        return Ok(());
    };
    let manifest = hark_models::Manifest::embedded();
    match manifest.get(engine_id) {
        Ok(model) if !model.supports_language(language) => Err(Error::UnsupportedLanguage {
            engine: engine_id.to_owned(),
            language: language.to_owned(),
        }),
        _ => Ok(()),
    }
}

/// Checks that `available_mb` covers the model's working set plus [`MEMORY_MARGIN_MB`].
pub fn check_memory(engine_id: &str, available_mb: u64) -> Result<()> {
    let manifest = hark_models::Manifest::embedded();
    let needed = manifest
        .get(engine_id)
        .ok()
        .and_then(|m| m.caps())
        .map_or(0, |c| c.ram_mb);
    if available_mb < needed + MEMORY_MARGIN_MB {
        return Err(Error::NotEnoughMemory {
            engine: engine_id.to_owned(),
            needed_mb: needed,
            available_mb,
        });
    }
    Ok(())
}

/// Like [`load`], with a language code for multilingual engines.
///
/// An unsupported language fails with [`Error::UnsupportedLanguage`] and too little free memory
/// with [`Error::NotEnoughMemory`], before anything is loaded. `None` or an empty string selects
/// automatic detection where the model has it (Whisper, SenseVoice) and English for models that
/// need a language (Canary, Cohere); English-only models ignore it.
pub fn load_with_language(
    engine_id: &str,
    model_dir: &Path,
    threads: usize,
    hotwords: &[String],
    language: Option<&str>,
) -> Result<Box<dyn SpeechEngine>> {
    let info = spec::info(engine_id).ok_or_else(|| Error::UnknownEngine(engine_id.to_owned()))?;
    check_language(engine_id, language)?;
    check_memory(engine_id, memory::available_mb())?;
    Ok(Box::new(sherpa::SherpaEngine::load(
        info, model_dir, threads, hotwords, language,
    )?))
}
