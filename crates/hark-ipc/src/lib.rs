//! Hark's inter-process protocol: how the agent, the speech worker and the app talk.
//!
//! # Wire format
//!
//! A stream carries *frames*. Each frame is
//!
//! ```text
//! +--------+----------------+-----------------+
//! | kind   | length (u32 LE)| payload         |
//! | 1 byte | 4 bytes        | `length` bytes  |
//! +--------+----------------+-----------------+
//! ```
//!
//! - kind `0`: a JSON-encoded [`Message`] (control).
//! - kind `1`: raw PCM, `f32` little-endian, 16 kHz mono (audio).
//!
//! `length` may not exceed [`MAX_FRAME_LEN`]. The first frame each side sends is
//! [`Message::Hello`], carrying [`PROTOCOL_VERSION`]; a different version fails the handshake
//! with [`Error::VersionMismatch`].
//!
//! Everything is generic over [`std::io::Read`] / [`std::io::Write`], so it runs over local
//! sockets (see [`socket`]) and over in-memory buffers in tests.

mod error;
mod frame;
mod message;
pub mod socket;

pub use error::{Error, Result};
pub use frame::{
    Frame, KIND_AUDIO, KIND_CONTROL, MAX_FRAME_LEN, Peer, expect_hello, handshake, read_frame,
    send_hello, write_audio, write_frame, write_message,
};
pub use message::{
    AppEvent, AppPage, CleanupSpec, MemoryInfo, Message, PROTOCOL_VERSION, PermissionKind,
    PermissionState, PermissionsInfo, RecordOutcome, Role, SettingsPane, Status, TestAction,
    UpdateInfo, UpdateState, WorkerErrorKind,
};
