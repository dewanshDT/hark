use std::io;

/// Errors from the model store.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The id is not in the manifest.
    #[error("unknown model `{0}`")]
    UnknownModel(String),
    /// The model has not been downloaded; `path` never fetches it.
    #[error("model `{0}` is not installed")]
    NotInstalled(String),
    /// Another download of this model is running, in this process or another.
    #[error("model `{0}` is already downloading")]
    Busy(String),
    /// The download was cancelled; partial data is kept for resume.
    #[error("download cancelled")]
    Cancelled,
    /// A downloaded file did not match the manifest and was deleted.
    #[error(
        "downloaded file for `{url}` is corrupt (sha256 {actual}, expected {expected}); deleted"
    )]
    Corrupt {
        /// Source URL.
        url: String,
        /// Expected digest.
        expected: String,
        /// Digest of what was received.
        actual: String,
    },
    /// HTTP failure.
    #[error("http: {0}")]
    Http(String),
    /// Filesystem failure.
    #[error("io: {0}")]
    Io(#[from] io::Error),
    /// The manifest is malformed.
    #[error("manifest: {0}")]
    Manifest(String),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;
