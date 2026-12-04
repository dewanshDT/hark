use std::sync::Mutex;

use anyhow::{Context, Result, anyhow};
use hark_store::{Cursor, Query, Store};
use time::{Date, Month};

use crate::paths;

/// What to filter the history by. Times are Unix milliseconds.
pub struct FfiHistoryFilter {
    /// Words that must all match (the last as a prefix).
    pub text: Option<String>,
    /// Exact target app.
    pub app: Option<String>,
    /// Inclusive start.
    pub from_ms: Option<i64>,
    /// Exclusive end.
    pub to_ms: Option<i64>,
}

/// A keyset position, newest first.
pub struct FfiCursor {
    /// `started_at` of the last row of the previous page.
    pub at_ms: i64,
    /// Its id.
    pub id: i64,
}

/// One dictation.
pub struct FfiHistoryEntry {
    /// Row id.
    pub id: i64,
    /// Start time, Unix milliseconds.
    pub at_ms: i64,
    /// Target app, empty if unknown.
    pub app: String,
    /// Best text.
    pub text: String,
    /// Raw engine text.
    pub raw: String,
    /// Audio length in milliseconds.
    pub duration_ms: i64,
}

/// One page of history.
pub struct FfiHistoryPage {
    /// Entries, newest first.
    pub entries: Vec<FfiHistoryEntry>,
    /// Where the next page starts; none at the end.
    pub next: Option<FfiCursor>,
}

/// Dictations on one local day.
pub struct FfiDayGroup {
    /// Year.
    pub year: i32,
    /// Month, 1 to 12.
    pub month: u8,
    /// Day of month.
    pub day: u8,
    /// How many dictations.
    pub count: i64,
}

// For v1 the app deletes straight from the same WAL database the agent writes (SQLite
// serialises the writers); the architecture routes writes through the agent later.
static STORE: Mutex<Option<(std::path::PathBuf, Store)>> = Mutex::new(None);

fn with_store<T>(
    f: impl FnOnce(&Store) -> std::result::Result<T, hark_store::StoreError>,
) -> Result<T> {
    let path = paths::data_dir()?.join("history.db");
    let mut guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    if guard.as_ref().is_none_or(|(p, _)| *p != path) {
        let store = Store::open(&path).context("opening history database")?;
        *guard = Some((path, store));
    }
    let (_, store) = guard.as_ref().expect("just opened");
    Ok(f(store)?)
}

fn query(f: &FfiHistoryFilter, limit: usize, after: Option<FfiCursor>) -> Query {
    Query {
        text: f.text.clone().filter(|t| !t.trim().is_empty()),
        app: f.app.clone().filter(|a| !a.is_empty()),
        from: f.from_ms,
        to: f.to_ms,
        limit,
        before_cursor: after.map(|c| Cursor {
            started_at: c.at_ms,
            id: c.id,
        }),
    }
}

pub(crate) fn dictation_text(id: i64) -> Result<Option<String>> {
    with_store(|s| s.get(hark_store::DictationId(id))).map(|d| d.map(|d| d.text()))
}

/// One newest-first page.
pub fn history_page(
    filter: FfiHistoryFilter,
    after: Option<FfiCursor>,
    limit: u32,
) -> Result<FfiHistoryPage> {
    let page = with_store(|s| s.list(&query(&filter, limit as usize, after)))?;
    Ok(FfiHistoryPage {
        entries: page
            .items
            .iter()
            .map(|d| FfiHistoryEntry {
                id: d.id.0,
                at_ms: d.started_at,
                app: d.app.clone().unwrap_or_default(),
                text: d.text(),
                raw: d.raw_text(),
                duration_ms: (d.duration_s * 1000.0).round() as i64,
            })
            .collect(),
        next: page.next.map(|c| FfiCursor {
            at_ms: c.started_at,
            id: c.id,
        }),
    })
}

/// How many dictations match.
pub fn history_count(filter: FfiHistoryFilter) -> Result<i64> {
    Ok(with_store(|s| s.count(&query(&filter, 1, None)))? as i64)
}

/// Every app that has a dictation, alphabetical.
pub fn history_apps() -> Result<Vec<String>> {
    with_store(|s| s.apps())
}

/// Counts per local day, newest first; `utc_offset_s` is the local offset.
pub fn history_day_groups(filter: FfiHistoryFilter, utc_offset_s: i32) -> Result<Vec<FfiDayGroup>> {
    let groups = with_store(|s| s.day_groups(&query(&filter, 1, None), utc_offset_s))?;
    Ok(groups
        .into_iter()
        .map(|g| FfiDayGroup {
            year: g.date.year(),
            month: u8::from(g.date.month()),
            day: g.date.day(),
            count: g.count as i64,
        })
        .collect())
}

/// Deletes one dictation and its audio.
pub fn history_delete(id: i64) -> Result<bool> {
    with_store(|s| s.delete(hark_store::DictationId(id)))
}

/// Deletes every dictation of one local day.
pub fn history_clear_day(year: i32, month: u8, day: u8, utc_offset_s: i32) -> Result<i64> {
    let month = Month::try_from(month).map_err(|e| anyhow!("bad month: {e}"))?;
    let date = Date::from_calendar_date(year, month, day).map_err(|e| anyhow!("bad date: {e}"))?;
    Ok(with_store(|s| s.delete_day(date, utc_offset_s))? as i64)
}

/// Deletes everything.
pub fn history_clear_all() -> Result<i64> {
    Ok(with_store(|s| s.clear_all())? as i64)
}

/// Deletes dictations older than `keep_days` (-1 keeps all, 0 deletes all).
pub fn history_apply_retention(keep_days: i32) -> Result<i64> {
    Ok(with_store(|s| s.apply_retention(keep_days, hark_store::now_ms()))? as i64)
}
