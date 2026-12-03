use std::path::PathBuf;

use crate::DictationId;

/// Everything that can go wrong in the store.
#[derive(Debug, thiserror::Error)]
pub enum StoreError {
    /// A SQLite failure.
    #[error("database error: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// Applying schema migrations failed.
    #[error("migration error: {0}")]
    Migration(#[from] rusqlite_migration::Error),
    /// A filesystem failure, with the path involved.
    #[error("{path}: {source}")]
    Io {
        /// The file or directory being accessed.
        path: PathBuf,
        /// The underlying error.
        source: std::io::Error,
    },
    /// Writing a WAV file failed.
    #[error("wav error: {0}")]
    Wav(#[from] hound::Error),
    /// The dictation (or segment) does not exist.
    #[error("dictation {0:?} not found")]
    NotFound(DictationId),
    /// A timestamp or date was out of range.
    #[error("time out of range")]
    Time,
    /// A Python session could not be imported.
    #[error("import: {0}")]
    Import(String),
}

impl StoreError {
    pub(crate) fn io(path: impl Into<PathBuf>, source: std::io::Error) -> Self {
        Self::Io {
            path: path.into(),
            source,
        }
    }
}
