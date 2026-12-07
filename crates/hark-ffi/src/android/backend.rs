//! [`Backend`] over hark-config, hark-models, hark-engines and hark-store.

use std::time::Duration;

use hark_config::{Config, MemoryConfig, MemoryLoad};
use hark_engines::SpeechEngine;
use hark_models::ModelStore;
use hark_session::{Backend, Recognizer, Record, Settings, Tidier};
use hark_store::{Cleaned, DictationId, NewDictation, Store};

use crate::paths;

struct Engine(Box<dyn SpeechEngine>);

impl Recognizer for Engine {
    fn transcribe(&mut self, samples: &[f32]) -> Result<String, String> {
        self.0.transcribe(samples).map_err(|e| e.to_string())
    }
}

/// Reads the config from the app's files directory and stores history beside it.
#[derive(Default)]
pub struct AndroidBackend {
    store: Option<Store>,
    retention_done: bool,
}

pub(crate) fn unload_after(m: &MemoryConfig) -> Option<Duration> {
    match m.load {
        MemoryLoad::Always => None,
        MemoryLoad::OnTalk => Some(Duration::from_secs(u64::from(m.unload_after_s).max(2))),
    }
}

pub(crate) fn settings_from(cfg: &Config, models: &ModelStore) -> Result<Settings, String> {
    let info = hark_engines::info(&cfg.engine.name)
        .ok_or_else(|| format!("unknown engine `{}`", cfg.engine.name))?;
    let model_dir = models
        .path(&cfg.engine.name)
        .map_err(|_| format!("speech model `{}` is not installed", cfg.engine.name))?;
    let threads = if cfg.engine.threads > 0 {
        cfg.engine.threads
    } else {
        std::thread::available_parallelism().map_or(4, |n| n.get().min(4) as u32)
    };
    Ok(Settings {
        engine: cfg.engine.name.clone(),
        model_dir,
        threads,
        language: cfg.engine.language.clone(),
        hotwords: if info.hotwords {
            cfg.vocabulary.words.clone()
        } else {
            Vec::new()
        },
        vocabulary_words: cfg.vocabulary.words.clone(),
        replacements: cfg.vocabulary.replace.clone(),
        vad: cfg.vad,
        session: cfg.session_config(),
        remove_fillers: cfg.cleanup.remove_fillers,
        cleanup_key: None,
        unload_after: unload_after(&cfg.memory),
        auto_stop: (cfg.shortcut.auto_stop_s > 0)
            .then(|| Duration::from_secs(u64::from(cfg.shortcut.auto_stop_s))),
        keep_audio: cfg.history.keep_audio && cfg.history.keep_days != 0,
    })
}

impl AndroidBackend {
    fn store(&mut self) -> Option<&Store> {
        if self.store.is_none() {
            let opened = paths::data_dir()
                .map_err(|e| e.to_string())
                .and_then(|d| Store::open(d.join("history.db")).map_err(|e| e.to_string()));
            match opened {
                Ok(s) => self.store = Some(s),
                Err(e) => tracing::warn!("history is unavailable: {e}"),
            }
        }
        self.store.as_ref()
    }
}

fn write(store: &Store, rec: Record) -> Result<i64, hark_store::StoreError> {
    let id = store.begin_dictation(&NewDictation {
        started_at: rec.started_at_ms,
        app: rec.app,
        engine: rec.engine,
    })?;
    for (segment, clean_ms) in &rec.segments {
        let idx = store.add_segment(id, segment)?;
        let cleaned = match (&segment.clean, &segment.clean_rejected) {
            (Some(c), _) => Some(Cleaned::Accepted(c.clone())),
            (None, Some(r)) => Some(Cleaned::Rejected(r.clone())),
            (None, None) => None,
        };
        if let (Some(cleaned), Some(ms)) = (cleaned, clean_ms) {
            store.set_cleaned(id, idx, cleaned, *ms as i64)?;
        }
    }
    if let Some(audio) = &rec.audio {
        store.save_audio(id, audio)?;
    }
    store.finish_dictation(id, rec.ended_at_ms, rec.duration_s, rec.inserted)?;
    Ok(id.0)
}

impl Backend for AndroidBackend {
    fn settings(&mut self) -> Result<Settings, String> {
        let cfg = paths::load_config().map_err(|e| e.to_string())?;
        if !self.retention_done {
            self.retention_done = true;
            let keep = cfg.history.keep_days;
            if let Some(store) = self.store()
                && let Err(e) = store.apply_retention(keep, hark_store::now_ms())
            {
                tracing::warn!("history retention failed: {e}");
            }
        }
        settings_from(&cfg, &ModelStore::new(paths::models_root()))
    }

    fn load_engine(&mut self, s: &Settings) -> Result<Box<dyn Recognizer>, String> {
        let engine = hark_engines::load_with_language(
            &s.engine,
            &s.model_dir,
            s.threads as usize,
            &s.hotwords,
            Some(&s.language),
        )
        .map_err(|e| format!("could not load engine `{}`: {e}", s.engine))?;
        Ok(Box::new(Engine(engine)))
    }

    fn load_tidier(&mut self, _: &Settings) -> Result<Option<Box<dyn Tidier>>, String> {
        Ok(None)
    }

    fn record(&mut self, rec: Record) -> Option<u64> {
        let store = self.store()?;
        match write(store, rec) {
            Ok(id) => Some(id as u64),
            Err(e) => {
                tracing::warn!("could not save the dictation: {e}");
                None
            }
        }
    }

    fn mark_inserted(&mut self, id: u64) {
        let Some(store) = self.store() else { return };
        let result = store.get(DictationId(id as i64)).and_then(|d| match d {
            Some(d) => {
                store.finish_dictation(d.id, d.ended_at.unwrap_or(d.started_at), d.duration_s, true)
            }
            None => Ok(()),
        });
        if let Err(e) = result {
            tracing::warn!("could not mark the dictation inserted: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use hark_core::Segment;

    use super::*;

    #[test]
    fn unload_follows_the_load_policy() {
        let mut m = MemoryConfig {
            load: MemoryLoad::OnTalk,
            unload_after_s: 120,
        };
        assert_eq!(unload_after(&m), Some(Duration::from_secs(120)));
        m.unload_after_s = 0;
        assert_eq!(unload_after(&m), Some(Duration::from_secs(2)));
        m.load = MemoryLoad::Always;
        assert_eq!(unload_after(&m), None);
    }

    #[test]
    fn a_missing_model_is_reported_by_name() {
        let cfg = Config::parse("").unwrap();
        let dir = tempfile::tempdir().unwrap();
        let err = settings_from(&cfg, &ModelStore::new(dir.path())).unwrap_err();
        assert!(err.contains("is not installed"), "{err}");
    }

    #[test]
    fn history_is_written_and_marked() {
        let dir = tempfile::tempdir().unwrap();
        let store = Store::open(dir.path().join("history.db")).unwrap();
        let mut seg = Segment::new(0.0, 1.0, "um hi", "moonshine-base").with_replaced("um hi");
        seg.clean = Some("Hi.".into());
        let id = write(
            &store,
            Record {
                started_at_ms: 1_000,
                ended_at_ms: 2_000,
                app: Some("com.chat".into()),
                engine: "moonshine-base".into(),
                duration_s: 1.0,
                inserted: false,
                segments: vec![(seg, Some(40))],
                audio: None,
            },
        )
        .unwrap();
        let d = store.get(DictationId(id)).unwrap().unwrap();
        assert_eq!(d.text(), "Hi.");
        assert_eq!(d.app.as_deref(), Some("com.chat"));
    }
}
