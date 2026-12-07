use std::path::PathBuf;
use std::time::Instant;

use hark_cleanup::{Cleaner, LlamaBackend};
use hark_engines::SpeechEngine;
use hark_ipc::{CleanupSpec, WorkerErrorKind};
use hark_session::{Recognizer, Tidied, Tidier};

use crate::SessionParams;

/// Models that stay loaded between sessions while the process lives.
#[derive(Default)]
pub(crate) struct Models {
    engine: Option<LoadedEngine>,
    cleaner: Option<LoadedCleaner>,
}

#[derive(PartialEq)]
struct EngineKey {
    id: String,
    dir: PathBuf,
    language: String,
    threads: usize,
    hotwords: Vec<String>,
}

struct LoadedEngine {
    key: EngineKey,
    engine: Box<dyn SpeechEngine>,
}

struct LoadedCleaner {
    spec: CleanupSpec,
    cleaner: Cleaner<LlamaBackend>,
}

/// A failure to report as a `WorkerError`.
pub(crate) struct Failure {
    pub kind: WorkerErrorKind,
    pub message: String,
}

pub(crate) fn resolve_threads(requested: u32) -> usize {
    if requested > 0 {
        return requested as usize;
    }
    std::thread::available_parallelism().map_or(4, |n| n.get().min(4))
}

impl Models {
    /// Makes the models for `params` ready, loading or swapping only what differs. Returns the
    /// load time in milliseconds (0 when everything was already loaded). A clean-up model that
    /// fails to load is put in `cleanup_error` and the session continues without it.
    pub fn prepare(
        &mut self,
        params: &SessionParams,
        cleanup_error: &mut Option<Failure>,
    ) -> Result<u64, Failure> {
        let started = Instant::now();
        self.prepare_engine(params)?;
        self.prepare_cleaner(params, cleanup_error);
        Ok(started.elapsed().as_millis() as u64)
    }

    fn prepare_engine(&mut self, params: &SessionParams) -> Result<(), Failure> {
        let info = hark_engines::info(&params.engine).ok_or_else(|| Failure {
            kind: WorkerErrorKind::ModelLoad,
            message: format!("unknown engine `{}`", params.engine),
        })?;
        let key = EngineKey {
            id: params.engine.clone(),
            dir: params.model_dir.clone(),
            language: params.language.clone(),
            threads: resolve_threads(params.threads),
            hotwords: if info.hotwords {
                params.vocabulary_words.clone()
            } else {
                Vec::new()
            },
        };
        if self.engine.as_ref().is_some_and(|e| e.key == key) {
            return Ok(());
        }
        self.engine = None;
        let engine = hark_engines::load_with_language(
            &key.id,
            &key.dir,
            key.threads,
            &key.hotwords,
            Some(&key.language),
        )
        .map_err(|e| Failure {
            kind: WorkerErrorKind::ModelLoad,
            message: format!("could not load engine `{}`: {e}", key.id),
        })?;
        self.engine = Some(LoadedEngine { key, engine });
        Ok(())
    }

    fn prepare_cleaner(&mut self, params: &SessionParams, error: &mut Option<Failure>) {
        let Some(spec) = &params.cleanup else {
            self.cleaner = None;
            return;
        };
        if let Some(loaded) = self.cleaner.as_mut().filter(|c| c.spec == *spec) {
            loaded.cleaner.set_words(params.vocabulary_words.clone());
            return;
        }
        self.cleaner = None;
        match LlamaBackend::load(&spec.model_path, spec.threads as usize) {
            Ok(backend) => {
                self.cleaner = Some(LoadedCleaner {
                    spec: spec.clone(),
                    cleaner: Cleaner::new(backend, params.vocabulary_words.clone()),
                });
            }
            Err(e) => {
                *error = Some(Failure {
                    kind: WorkerErrorKind::ModelLoad,
                    message: e.to_string(),
                });
            }
        }
    }

    /// The loaded engine and clean-up model, borrowed together.
    pub fn parts(
        &mut self,
    ) -> (
        Option<&mut (dyn SpeechEngine + 'static)>,
        Option<&mut Cleaner<LlamaBackend>>,
    ) {
        (
            self.engine.as_mut().map(|e| &mut *e.engine),
            self.cleaner.as_mut().map(|c| &mut c.cleaner),
        )
    }
}

/// A loaded speech engine as the pipeline's recognizer.
pub(crate) struct EngineRec<'a>(pub &'a mut (dyn SpeechEngine + 'static));

impl Recognizer for EngineRec<'_> {
    fn transcribe(&mut self, samples: &[f32]) -> Result<String, String> {
        self.0.transcribe(samples).map_err(|e| e.to_string())
    }
}

/// The loaded clean-up model as the pipeline's tidier.
pub(crate) struct LlamaTidy<'a>(pub &'a mut Cleaner<LlamaBackend>);

impl Tidier for LlamaTidy<'_> {
    fn clean(&mut self, text: &str) -> Result<Tidied, String> {
        let done = self.0.clean(text).map_err(|e| e.to_string())?;
        let (clean, rejected) = match done.outcome {
            hark_cleanup::CleanOutcome::Accepted(t) => (Some(t), None),
            hark_cleanup::CleanOutcome::Rejected(t) => (None, Some(t)),
        };
        Ok(Tidied {
            clean,
            rejected,
            ms: done.elapsed_ms,
        })
    }

    fn set_words(&mut self, words: Vec<String>) {
        self.0.set_words(words);
    }
}
