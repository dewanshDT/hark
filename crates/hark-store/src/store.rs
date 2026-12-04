use std::path::{Path, PathBuf};
use std::time::Duration;

use hark_core::Segment;
use rusqlite::types::Value;
use rusqlite::{Connection, OpenFlags, OptionalExtension, Row, params, params_from_iter};
use time::{Date, OffsetDateTime};

use crate::StoreError;
use crate::model::{Cleaned, Cursor, DayGroup, Dictation, DictationId, NewDictation, Page};
use crate::model::{Query, StoredSegment};
use crate::schema::migrations;

const DAY_MS: i64 = 86_400_000;
const UNIX_EPOCH_JULIAN_DAY: i64 = 2_440_588;

type Result<T> = std::result::Result<T, StoreError>;

/// Handle on the history database and its audio directory.
///
/// Audio lives under `<dir of the db file>/audio/YYYY/MM/<id>.wav`.
pub struct Store {
    pub(crate) conn: Connection,
    root: PathBuf,
}

impl Store {
    /// Opens (creating and migrating if needed) the database for writing.
    pub fn open(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let root = root_of(path);
        std::fs::create_dir_all(&root).map_err(|e| StoreError::io(&root, e))?;
        let mut conn = Connection::open(path)?;
        configure(&conn)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        conn.pragma_update(None, "synchronous", "NORMAL")?;
        migrations().to_latest(&mut conn)?;
        Ok(Self { conn, root })
    }

    /// Opens the default database for a config: `<data dir>/history.db`.
    pub fn open_for(cfg: &hark_config::Config) -> Result<Self> {
        let dir = hark_config::data_dir(cfg).map_err(|e| StoreError::Import(e.to_string()))?;
        Self::open(dir.join("history.db"))
    }

    /// Opens an existing database read-only; it never writes, so it can run beside the writer.
    pub fn open_read_only(path: impl AsRef<Path>) -> Result<Self> {
        let path = path.as_ref();
        let conn = Connection::open_with_flags(
            path,
            OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
        )?;
        configure(&conn)?;
        Ok(Self {
            conn,
            root: root_of(path),
        })
    }

    /// Directory holding the database and the `audio` tree.
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Starts a dictation and returns its id.
    pub fn begin_dictation(&self, new: &NewDictation) -> Result<DictationId> {
        self.conn.execute(
            "INSERT INTO dictations (started_at, app, engine) VALUES (?1, ?2, ?3)",
            params![new.started_at, new.app, new.engine],
        )?;
        Ok(DictationId(self.conn.last_insert_rowid()))
    }

    /// Appends a segment and returns its index.
    pub fn add_segment(&self, id: DictationId, seg: &Segment) -> Result<u32> {
        self.require(id)?;
        let idx: u32 = self.conn.query_row(
            "SELECT COALESCE(MAX(idx) + 1, 0) FROM segments WHERE dictation_id = ?1",
            [id.0],
            |r| r.get(0),
        )?;
        insert_segment(&self.conn, id, idx, seg, None)?;
        Ok(idx)
    }

    /// Adds the cleanup result to a segment, leaving `raw` and `text` alone.
    pub fn set_cleaned(
        &self,
        id: DictationId,
        idx: u32,
        cleaned: Cleaned,
        clean_ms: i64,
    ) -> Result<()> {
        let (clean, rejected) = match cleaned {
            Cleaned::Accepted(t) => (Some(t), None),
            Cleaned::Rejected(t) => (None, Some(t)),
        };
        let n = self.conn.execute(
            "UPDATE segments SET clean = ?3, clean_rejected = ?4, clean_ms = ?5
             WHERE dictation_id = ?1 AND idx = ?2",
            params![id.0, idx, clean, rejected, clean_ms],
        )?;
        if n == 0 {
            return Err(StoreError::NotFound(id));
        }
        Ok(())
    }

    /// Marks a dictation finished.
    pub fn finish_dictation(
        &self,
        id: DictationId,
        ended_at: i64,
        duration_s: f64,
        inserted: bool,
    ) -> Result<()> {
        let n = self.conn.execute(
            "UPDATE dictations SET ended_at = ?2, duration_s = ?3, inserted = ?4 WHERE id = ?1",
            params![id.0, ended_at, duration_s, inserted],
        )?;
        if n == 0 {
            return Err(StoreError::NotFound(id));
        }
        Ok(())
    }

    /// Loads one dictation with its segments.
    pub fn get(&self, id: DictationId) -> Result<Option<Dictation>> {
        let row = self
            .conn
            .query_row(
                &format!("{SELECT_DICTATION} WHERE id = ?1 AND deleted_at IS NULL"),
                [id.0],
                |r| self.dictation_row(r),
            )
            .optional()?;
        row.map(|d| self.with_segments(d)).transpose()
    }

    /// Returns one newest-first page of dictations matching the query.
    pub fn list(&self, q: &Query) -> Result<Page> {
        let (clause, mut args) = filter(q, true);
        let limit = q.limit.max(1);
        args.push(Value::Integer(limit as i64 + 1));
        let sql = format!(
            "{SELECT_DICTATION} WHERE {clause} ORDER BY started_at DESC, id DESC LIMIT ?{}",
            args.len()
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let mut rows = stmt
            .query_map(params_from_iter(args), |r| self.dictation_row(r))?
            .collect::<std::result::Result<Vec<_>, _>>()?;
        let more = rows.len() > limit;
        rows.truncate(limit);
        let next = more.then(|| rows.last()).flatten().map(|d| Cursor {
            started_at: d.started_at,
            id: d.id.0,
        });
        let items = rows
            .into_iter()
            .map(|d| self.with_segments(d))
            .collect::<Result<_>>()?;
        Ok(Page { items, next })
    }

    /// Counts the dictations matching the query's filters (cursor and limit are ignored).
    pub fn count(&self, q: &Query) -> Result<usize> {
        let (clause, args) = filter(q, false);
        let n: i64 = self.conn.query_row(
            &format!("SELECT COUNT(*) FROM dictations WHERE {clause}"),
            params_from_iter(args),
            |r| r.get(0),
        )?;
        Ok(n as usize)
    }

    /// Dictation counts per local day, newest day first. `utc_offset_s` is the local offset.
    pub fn day_groups(&self, q: &Query, utc_offset_s: i32) -> Result<Vec<DayGroup>> {
        let (clause, mut args) = filter(q, false);
        args.push(Value::Integer(i64::from(utc_offset_s) * 1000));
        let sql = format!(
            "SELECT (started_at + ?{n}) / {DAY_MS} - ((started_at + ?{n}) % {DAY_MS} < 0) AS day,
                    COUNT(*) FROM dictations WHERE {clause} GROUP BY day ORDER BY day DESC",
            n = args.len()
        );
        let mut stmt = self.conn.prepare(&sql)?;
        let rows = stmt.query_map(params_from_iter(args), |r| {
            Ok((r.get::<_, i64>(0)?, r.get::<_, i64>(1)?))
        })?;
        let mut out = Vec::new();
        for row in rows {
            let (day, count) = row?;
            let jd = i32::try_from(day + UNIX_EPOCH_JULIAN_DAY).map_err(|_| StoreError::Time)?;
            let date = Date::from_julian_day(jd).map_err(|_| StoreError::Time)?;
            out.push(DayGroup {
                date,
                count: count as usize,
            });
        }
        Ok(out)
    }

    /// Distinct target app names of the live dictations, alphabetical.
    pub fn apps(&self) -> Result<Vec<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT DISTINCT app FROM dictations
             WHERE deleted_at IS NULL AND app IS NOT NULL AND app <> '' ORDER BY app COLLATE NOCASE",
        )?;
        let rows = stmt.query_map([], |r| r.get::<_, String>(0))?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// Deletes one dictation, its segments and its audio file.
    pub fn delete(&self, id: DictationId) -> Result<bool> {
        Ok(self.delete_where("id = ?1", vec![Value::Integer(id.0)])? > 0)
    }

    /// Deletes every dictation that started on the given local day.
    pub fn delete_day(&self, date: Date, utc_offset_s: i32) -> Result<usize> {
        let start = (i64::from(date.to_julian_day()) - UNIX_EPOCH_JULIAN_DAY) * DAY_MS
            - i64::from(utc_offset_s) * 1000;
        self.delete_where(
            "started_at >= ?1 AND started_at < ?2",
            vec![Value::Integer(start), Value::Integer(start + DAY_MS)],
        )
    }

    /// Deletes everything.
    pub fn clear_all(&self) -> Result<usize> {
        self.delete_where("1 = 1", vec![])
    }

    /// Deletes dictations older than `keep_days` at `now` (UTC ms) and their audio.
    ///
    /// `0` deletes every finished dictation (in-progress ones survive); `-1` keeps forever.
    /// A dictation exactly `keep_days` old is kept. Returns the number deleted.
    pub fn apply_retention(&self, keep_days: i32, now: i64) -> Result<usize> {
        match keep_days {
            ..=-1 => Ok(0),
            0 => self.delete_where("ended_at IS NOT NULL", vec![]),
            n => self.delete_where(
                "started_at < ?1",
                vec![Value::Integer(now - i64::from(n) * DAY_MS)],
            ),
        }
    }

    /// Writes 16 kHz mono samples as a 16-bit WAV and records the path on the dictation.
    pub fn save_audio(&self, id: DictationId, samples: &[f32]) -> Result<PathBuf> {
        let started_at: i64 = self
            .conn
            .query_row(
                "SELECT started_at FROM dictations WHERE id = ?1",
                [id.0],
                |r| r.get(0),
            )
            .optional()?
            .ok_or(StoreError::NotFound(id))?;
        let rel = audio_rel_path(id, started_at)?;
        let abs = self.root.join(&rel);
        write_wav(&abs, samples)?;
        self.conn.execute(
            "UPDATE dictations SET audio_path = ?2 WHERE id = ?1",
            params![id.0, rel.to_string_lossy()],
        )?;
        Ok(abs)
    }

    pub(crate) fn audio_dest(
        &self,
        id: DictationId,
        started_at: i64,
    ) -> Result<(PathBuf, PathBuf)> {
        let rel = audio_rel_path(id, started_at)?;
        let abs = self.root.join(&rel);
        Ok((rel, abs))
    }

    fn require(&self, id: DictationId) -> Result<()> {
        let found = self
            .conn
            .query_row("SELECT 1 FROM dictations WHERE id = ?1", [id.0], |_| Ok(()))
            .optional()?;
        found.ok_or(StoreError::NotFound(id))
    }

    fn delete_where(&self, clause: &str, args: Vec<Value>) -> Result<usize> {
        let tx = self.conn.unchecked_transaction()?;
        let paths: Vec<String> = {
            let mut stmt = tx.prepare(&format!(
                "SELECT audio_path FROM dictations WHERE {clause} AND audio_path IS NOT NULL"
            ))?;
            stmt.query_map(params_from_iter(args.iter()), |r| r.get(0))?
                .collect::<std::result::Result<_, _>>()?
        };
        let n = tx.execute(
            &format!("DELETE FROM dictations WHERE {clause}"),
            params_from_iter(args.iter()),
        )?;
        tx.commit()?;
        for p in paths {
            let _ = std::fs::remove_file(self.resolve(&p));
        }
        Ok(n)
    }

    fn resolve(&self, stored: &str) -> PathBuf {
        let p = Path::new(stored);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.root.join(p)
        }
    }

    fn dictation_row(&self, r: &Row<'_>) -> rusqlite::Result<Dictation> {
        let audio: Option<String> = r.get(5)?;
        Ok(Dictation {
            id: DictationId(r.get(0)?),
            started_at: r.get(1)?,
            ended_at: r.get(2)?,
            app: r.get(3)?,
            engine: r.get(4)?,
            audio_path: audio.map(|p| self.resolve(&p)),
            duration_s: r.get(6)?,
            inserted: r.get(7)?,
            source_id: r.get(8)?,
            segments: Vec::new(),
        })
    }

    fn with_segments(&self, mut d: Dictation) -> Result<Dictation> {
        let mut stmt = self.conn.prepare_cached(
            "SELECT idx, start, end, raw, text, clean, clean_rejected, proc_s, latency_s, engine,
                    clean_ms
             FROM segments WHERE dictation_id = ?1 ORDER BY idx",
        )?;
        d.segments = stmt
            .query_map([d.id.0], |r| {
                Ok(StoredSegment {
                    idx: r.get(0)?,
                    segment: Segment {
                        start: r.get(1)?,
                        end: r.get(2)?,
                        raw: r.get(3)?,
                        text: r.get(4)?,
                        clean: r.get(5)?,
                        clean_rejected: r.get(6)?,
                        proc_s: r.get(7)?,
                        latency_s: r.get(8)?,
                        engine: r.get(9)?,
                    },
                    clean_ms: r.get(10)?,
                })
            })?
            .collect::<std::result::Result<_, _>>()?;
        Ok(d)
    }
}

const SELECT_DICTATION: &str = "SELECT id, started_at, ended_at, app, engine, audio_path, \
     duration_s, inserted, source_id FROM dictations";

pub(crate) fn insert_segment(
    conn: &Connection,
    id: DictationId,
    idx: u32,
    s: &Segment,
    clean_ms: Option<i64>,
) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO segments (dictation_id, idx, start, end, raw, text, clean, clean_rejected,
                               proc_s, latency_s, engine, clean_ms)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
        params![
            id.0,
            idx,
            s.start,
            s.end,
            s.raw,
            s.text,
            s.clean,
            s.clean_rejected,
            s.proc_s,
            s.latency_s,
            s.engine,
            clean_ms
        ],
    )?;
    Ok(())
}

fn configure(conn: &Connection) -> rusqlite::Result<()> {
    conn.busy_timeout(Duration::from_secs(5))?;
    conn.pragma_update(None, "foreign_keys", true)
}

fn root_of(db: &Path) -> PathBuf {
    match db.parent() {
        Some(p) if !p.as_os_str().is_empty() => p.to_path_buf(),
        _ => PathBuf::from("."),
    }
}

fn audio_rel_path(id: DictationId, started_at: i64) -> Result<PathBuf> {
    let t = OffsetDateTime::from_unix_timestamp(started_at.div_euclid(1000))
        .map_err(|_| StoreError::Time)?;
    Ok(PathBuf::from(format!(
        "audio/{:04}/{:02}/{}.wav",
        t.year(),
        u8::from(t.month()),
        id.0
    )))
}

pub(crate) fn write_wav(path: &Path, samples: &[f32]) -> Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| StoreError::io(dir, e))?;
    }
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: 16_000,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut w = hound::WavWriter::create(path, spec)?;
    for s in samples {
        w.write_sample((s.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16)?;
    }
    w.finalize()?;
    Ok(())
}

/// Builds the WHERE clause (and arguments) for a query; `paged` adds the keyset condition.
fn filter(q: &Query, paged: bool) -> (String, Vec<Value>) {
    let mut parts = vec!["deleted_at IS NULL".to_string()];
    let mut args: Vec<Value> = Vec::new();
    if let Some(m) = q.text.as_deref().and_then(match_expr) {
        args.push(Value::Text(m));
        parts.push(format!(
            "id IN (SELECT s.dictation_id FROM segments_fts f JOIN segments s ON s.id = f.rowid
                    WHERE segments_fts MATCH ?{})",
            args.len()
        ));
    }
    if let Some(app) = &q.app {
        args.push(Value::Text(app.clone()));
        parts.push(format!("app = ?{}", args.len()));
    }
    if let Some(from) = q.from {
        args.push(Value::Integer(from));
        parts.push(format!("started_at >= ?{}", args.len()));
    }
    if let Some(to) = q.to {
        args.push(Value::Integer(to));
        parts.push(format!("started_at < ?{}", args.len()));
    }
    if let (true, Some(c)) = (paged, q.before_cursor) {
        args.push(Value::Integer(c.started_at));
        args.push(Value::Integer(c.id));
        let n = args.len();
        parts.push(format!(
            "(started_at < ?{a} OR (started_at = ?{a} AND id < ?{n}))",
            a = n - 1
        ));
    }
    (parts.join(" AND "), args)
}

/// Turns free text into an FTS5 expression: quoted words, the last as a prefix.
fn match_expr(text: &str) -> Option<String> {
    let words: Vec<&str> = text
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .collect();
    let last = words.len().checked_sub(1)?;
    Some(
        words
            .iter()
            .enumerate()
            .map(|(i, w)| format!("\"{w}\"{}", if i == last { "*" } else { "" }))
            .collect::<Vec<_>>()
            .join(" "),
    )
}
