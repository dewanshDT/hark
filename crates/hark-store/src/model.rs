use std::path::PathBuf;

use hark_core::Segment;
use time::Date;

/// Primary key of a dictation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DictationId(pub i64);

/// Current time as UTC unix milliseconds.
pub fn now_ms() -> i64 {
    (time::OffsetDateTime::now_utc().unix_timestamp_nanos() / 1_000_000) as i64
}

/// What is known when a dictation starts.
#[derive(Debug, Clone, PartialEq)]
pub struct NewDictation {
    /// UTC unix milliseconds.
    pub started_at: i64,
    /// Name of the app the text is destined for.
    pub app: Option<String>,
    /// Engine that transcribes it.
    pub engine: String,
}

/// The outcome of the cleanup layer for one segment.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cleaned {
    /// The rewrite passed the guard and becomes the best text.
    Accepted(String),
    /// The rewrite failed the guard; kept for diagnostics only.
    Rejected(String),
}

/// A segment as stored.
#[derive(Debug, Clone, PartialEq)]
pub struct StoredSegment {
    /// Position within the dictation, from 0.
    pub idx: u32,
    /// The segment itself.
    pub segment: Segment,
    /// How long cleanup took, if it ran.
    pub clean_ms: Option<i64>,
}

/// A dictation with its segments.
#[derive(Debug, Clone, PartialEq)]
pub struct Dictation {
    /// Primary key.
    pub id: DictationId,
    /// UTC unix milliseconds.
    pub started_at: i64,
    /// UTC unix milliseconds; `None` while still recording.
    pub ended_at: Option<i64>,
    /// Target app name.
    pub app: Option<String>,
    /// Engine name.
    pub engine: String,
    /// Absolute path of the saved WAV, if any (the file may since have vanished).
    pub audio_path: Option<PathBuf>,
    /// Audio length in seconds.
    pub duration_s: f64,
    /// Whether the text was inserted into the target app.
    pub inserted: bool,
    /// Segments in order.
    pub segments: Vec<StoredSegment>,
    /// Id of the Python session this was imported from.
    pub source_id: Option<String>,
}

impl Dictation {
    /// The best text of all segments joined with spaces.
    pub fn text(&self) -> String {
        join(self.segments.iter().map(|s| s.segment.best()))
    }

    /// The raw engine text of all segments joined with spaces.
    pub fn raw_text(&self) -> String {
        join(self.segments.iter().map(|s| s.segment.raw.as_str()))
    }
}

fn join<'a>(parts: impl Iterator<Item = &'a str>) -> String {
    parts
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// Position in the newest-first ordering; pass a page's `next` to get the following page.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Cursor {
    /// `started_at` of the last row returned.
    pub started_at: i64,
    /// `id` of the last row returned.
    pub id: i64,
}

/// A filter plus paging for [`crate::Store::list`] and [`crate::Store::count`].
#[derive(Debug, Clone, PartialEq)]
pub struct Query {
    /// Full-text search over best and raw text; every word must match, the last as a prefix.
    pub text: Option<String>,
    /// Exact target app name.
    pub app: Option<String>,
    /// Inclusive lower bound on `started_at`.
    pub from: Option<i64>,
    /// Exclusive upper bound on `started_at`.
    pub to: Option<i64>,
    /// Page size.
    pub limit: usize,
    /// Return rows strictly after this cursor.
    pub before_cursor: Option<Cursor>,
}

impl Default for Query {
    fn default() -> Self {
        Self {
            text: None,
            app: None,
            from: None,
            to: None,
            limit: 50,
            before_cursor: None,
        }
    }
}

/// One newest-first page.
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    /// The rows.
    pub items: Vec<Dictation>,
    /// Cursor for the next page, `None` at the end.
    pub next: Option<Cursor>,
}

/// How many dictations fall on one local day.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DayGroup {
    /// The local calendar day.
    pub date: Date,
    /// Dictations that day.
    pub count: usize,
}
