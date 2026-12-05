//! Finished dictations go to the SQLite history through `hark-store`.

use hark_config::Config;
use hark_store::{Cleaned, DictationId, NewDictation, Query, Store, StoreError};

use crate::ports::{Entry, History, Record};

/// The agent is the single writer of the history database.
pub struct StoreHistory {
    store: Option<Store>,
}

impl StoreHistory {
    /// Opens the database for `cfg`; history is skipped (and logged) if that fails.
    pub fn open(cfg: &Config) -> Self {
        let store = Store::open_for(cfg)
            .map_err(|e| tracing::warn!("history is unavailable: {e}"))
            .ok();
        Self { store }
    }
}

fn write(store: &Store, rec: Record) -> Result<DictationId, StoreError> {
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
    Ok(id)
}

impl History for StoreHistory {
    fn recent(&mut self, limit: usize) -> Vec<Entry> {
        let Some(store) = &self.store else {
            return Vec::new();
        };
        let query = Query {
            limit: limit.saturating_mul(2).max(1),
            ..Query::default()
        };
        match store.list(&query) {
            Ok(page) => page
                .items
                .into_iter()
                .map(|d| Entry {
                    id: d.id.0 as u64,
                    text: d.text(),
                    raw: d.raw_text(),
                })
                .filter(|e| !e.text.trim().is_empty())
                .take(limit)
                .collect(),
            Err(e) => {
                tracing::warn!("cannot read the latest dictations: {e}");
                Vec::new()
            }
        }
    }

    fn record(&mut self, rec: Record) -> Option<u64> {
        let store = self.store.as_ref()?;
        match write(store, rec) {
            Ok(id) => Some(id.0 as u64),
            Err(e) => {
                tracing::warn!("could not save the dictation: {e}");
                None
            }
        }
    }

    fn mark_inserted(&mut self, id: u64) {
        let Some(store) = &self.store else { return };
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

    fn apply_retention(&mut self, keep_days: i32) {
        let Some(store) = &self.store else { return };
        match store.apply_retention(keep_days, hark_store::now_ms()) {
            Ok(0) => {}
            Ok(n) => tracing::info!("history retention removed {n} dictations"),
            Err(e) => tracing::warn!("history retention failed: {e}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use hark_core::Segment;

    use super::*;

    #[test]
    fn writes_and_marks_inserted() {
        let dir = tempfile::tempdir().unwrap();
        let mut h = StoreHistory {
            store: Some(Store::open(dir.path().join("history.db")).unwrap()),
        };
        let mut seg =
            Segment::new(0.0, 1.0, "um hello", "moonshine-base").with_replaced("um hello");
        seg.clean = Some("Hello.".into());
        let id = h
            .record(Record {
                started_at_ms: 1_000,
                ended_at_ms: 3_000,
                app: Some("Notes".into()),
                bundle_id: Some("com.apple.Notes".into()),
                engine: "moonshine-base".into(),
                duration_s: 2.0,
                inserted: false,
                segments: vec![(seg, Some(80))],
                audio: Some(vec![0.0; 1600]),
            })
            .expect("recorded");
        h.mark_inserted(id);
        let store = h.store.as_ref().unwrap();
        let d = store.get(DictationId(id as i64)).unwrap().unwrap();
        assert!(d.inserted);
        assert_eq!(d.text(), "Hello.");
        assert_eq!(d.raw_text(), "um hello");
        assert_eq!(d.app.as_deref(), Some("Notes"));
        assert!(d.audio_path.is_some());
        assert_eq!(d.segments[0].clean_ms, Some(80));
    }
}
