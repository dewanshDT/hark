/// Protocol and transport errors.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The transport failed.
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    /// A control frame was not valid JSON for [`crate::Message`].
    #[error("bad control message: {0}")]
    Json(#[from] serde_json::Error),
    /// The peer speaks a different protocol version.
    #[error("protocol version mismatch: ours {ours}, theirs {theirs}")]
    VersionMismatch {
        /// Our [`crate::PROTOCOL_VERSION`].
        ours: u32,
        /// The version the peer announced.
        theirs: u32,
    },
    /// A frame announced a payload larger than [`crate::MAX_FRAME_LEN`].
    #[error("frame of {len} bytes exceeds the {max} byte limit")]
    FrameTooLarge {
        /// Announced payload length.
        len: usize,
        /// The limit.
        max: usize,
    },
    /// A frame had a kind byte this version does not know.
    #[error("unknown frame kind {0}")]
    UnknownKind(u8),
    /// An audio payload was not a whole number of `f32` samples.
    #[error("audio payload of {0} bytes is not a multiple of 4")]
    BadAudioLength(usize),
    /// The first message was not `Hello`.
    #[error("expected Hello as the first message")]
    ExpectedHello,
    /// The peer closed the stream between frames.
    #[error("connection closed")]
    Closed,
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;
