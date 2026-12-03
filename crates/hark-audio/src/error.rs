/// Errors from audio sources.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The WAV file could not be read.
    #[error("wav: {0}")]
    Wav(#[from] hound::Error),
    /// The resampler rejected the configuration or data.
    #[error("resample: {0}")]
    Resample(String),
    /// The WAV file uses a layout this crate does not decode.
    #[error("unsupported audio: {0}")]
    Unsupported(String),
    /// No matching input device.
    #[error("input device not found: {0}")]
    DeviceNotFound(String),
    /// The audio backend failed.
    #[error("audio backend: {0}")]
    Backend(String),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;
