use std::path::Path;

use hark_core::Segment;
use rusqlite::{OptionalExtension, params};
use serde::Deserialize;

use crate::model::DictationId;
use crate::store::insert_segment;
use crate::{Store, StoreError};

/// Outcome of [`Store::import_python_sessions`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportReport {
    /// Sessions added.
    pub imported: usize,
    /// Sessions already present from an earlier import.
    pub skipped: usize,
    /// Sessions that could not be read, with the reason.
    pub failed: Vec<(String, String)>,
}

#[derive(Deserialize)]
struct Meta {
    started: f64,
    #[serde(default)]
    ended: Option<f64>,
    #[serde(default)]
    engine: String,
    #[serde(default)]
    audio_s: f64,
}

#[derive(Deserialize)]
struct Line {
    start: f64,
    end: f64,
    text: String,
    #[serde(default)]
    raw: Option<String>,
    #[serde(default)]
    clean: Option<String>,
    #[serde(default)]
    clean_s: Option<f64>,
    #[serde(default)]
    clean_rejected: Option<String>,
    #[serde(default)]
    proc_s: f64,
    #[serde(default)]
    latency_s: f64,
    #[serde(default)]
    engine: Option<String>,
}

impl Store {
    /// Imports the Python TUI's `<dir>/<id>/{meta.json,transcript.jsonl,audio.wav}` sessions.
    ///
    /// Idempotent: a session id already imported is skipped. Audio is copied, never moved.
    pub fn import_python_sessions(
        &self,
        sessions_dir: impl AsRef<Path>,
    ) -> Result<ImportReport, StoreError> {
        let dir = sessions_dir.as_ref();
        let mut report = ImportReport::default();
        let entries = std::fs::read_dir(dir).map_err(|e| StoreError::io(dir, e))?;
        let mut names: Vec<_> = entries
            .filter_map(|e| e.ok())
            .filter(|e| e.path().join("meta.json").is_file())
            .filter_map(|e| e.file_name().into_string().ok())
            .collect();
        names.sort();
        for name in names {
            match self.import_session(&dir.join(&name), &name) {
                Ok(true) => report.imported += 1,
                Ok(false) => report.skipped += 1,
                Err(e) => report.failed.push((name, e.to_string())),
            }
        }
        Ok(report)
    }

    fn import_session(&self, dir: &Path, sid: &str) -> Result<bool, StoreError> {
        let seen = self
            .conn
            .query_row(
                "SELECT 1 FROM dictations WHERE source_id = ?1",
                [sid],
                |_| Ok(()),
            )
            .optional()?;
        if seen.is_some() {
            return Ok(false);
        }
        let meta_path = dir.join("meta.json");
        let meta: Meta = serde_json::from_slice(
            &std::fs::read(&meta_path).map_err(|e| StoreError::io(&meta_path, e))?,
        )
        .map_err(|e| StoreError::Import(format!("meta.json: {e}")))?;
        let lines = read_lines(&dir.join("transcript.jsonl"))?;

        let started_at = (meta.started * 1000.0).round() as i64;
        let ended_at = meta.ended.map(|e| (e * 1000.0).round() as i64);
        let tx = self.conn.unchecked_transaction()?;
        tx.execute(
            "INSERT INTO dictations (started_at, ended_at, engine, duration_s, inserted, source_id)
             VALUES (?1, ?2, ?3, ?4, 0, ?5)",
            params![started_at, ended_at, meta.engine, meta.audio_s, sid],
        )?;
        let id = DictationId(tx.last_insert_rowid());
        for (idx, l) in lines.into_iter().enumerate() {
            let clean_ms = l.clean_s.map(|s| (s * 1000.0).round() as i64);
            let seg = Segment {
                start: l.start,
                end: l.end,
                raw: l.raw.unwrap_or_else(|| l.text.clone()),
                text: l.text,
                clean: l.clean.filter(|c| !c.is_empty()),
                clean_rejected: l.clean_rejected,
                proc_s: l.proc_s,
                latency_s: l.latency_s,
                engine: l.engine.unwrap_or_else(|| meta.engine.clone()),
            };
            insert_segment(&tx, id, idx as u32, &seg, clean_ms)?;
        }
        let wav = dir.join("audio.wav");
        let mut copied = None;
        if wav.is_file() {
            let (rel, abs) = self.audio_dest(id, started_at)?;
            if let Some(parent) = abs.parent() {
                std::fs::create_dir_all(parent).map_err(|e| StoreError::io(parent, e))?;
            }
            std::fs::copy(&wav, &abs).map_err(|e| StoreError::io(&wav, e))?;
            tx.execute(
                "UPDATE dictations SET audio_path = ?2 WHERE id = ?1",
                params![id.0, rel.to_string_lossy()],
            )?;
            copied = Some(abs);
        }
        if let Err(e) = tx.commit() {
            if let Some(p) = copied {
                let _ = std::fs::remove_file(p);
            }
            return Err(e.into());
        }
        Ok(true)
    }
}

fn read_lines(path: &Path) -> Result<Vec<Line>, StoreError> {
    let text = match std::fs::read_to_string(path) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(StoreError::io(path, e)),
    };
    text.lines()
        .filter(|l| !l.trim().is_empty())
        .map(|l| {
            serde_json::from_str(l)
                .map_err(|e| StoreError::Import(format!("transcript.jsonl: {e}")))
        })
        .collect()
}
