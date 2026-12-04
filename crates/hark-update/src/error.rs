use std::io;

/// Errors from checking for and downloading an update.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The network request failed.
    #[error("couldn't reach GitHub: {0}")]
    Http(String),
    /// GitHub is limiting requests from this address.
    #[error("GitHub is limiting requests right now, try again later")]
    RateLimited,
    /// GitHub answered with an error status.
    #[error("GitHub answered with status {0}")]
    Status(u16),
    /// The response was not what a release looks like.
    #[error("unexpected release data: {0}")]
    Parse(String),
    /// The latest release has no Mac download.
    #[error("release {0} has no download for this Mac")]
    MissingAssets(String),
    /// A URL points somewhere other than GitHub.
    #[error("refusing to contact {0}")]
    ForeignHost(String),
    /// The download did not match its published checksum and was deleted.
    #[error("the download is corrupt (checksum mismatch) and was deleted")]
    Corrupt,
    /// The download was cancelled; partial data is kept for resume.
    #[error("download cancelled")]
    Cancelled,
    /// Filesystem failure.
    #[error("io: {0}")]
    Io(#[from] io::Error),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;
