//! Local history for Hark: dictations and their segments in SQLite, with full-text search,
//! keyset pagination, retention, saved audio and import of the Python TUI's sessions.
//!
//! The agent process is the single writer; other processes open the database read-only.
//! All timestamps are UTC unix milliseconds.

mod error;
mod import;
mod model;
mod schema;
mod store;

pub use error::StoreError;
pub use import::ImportReport;
pub use model::{
    Cleaned, Cursor, DayGroup, Dictation, DictationId, NewDictation, Page, Query, StoredSegment,
    now_ms,
};
pub use store::Store;
