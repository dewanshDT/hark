use std::io::{ErrorKind, Read, Write};

use crate::{Error, Message, PROTOCOL_VERSION, Result, Role};

/// Frame kind byte for a JSON [`Message`].
pub const KIND_CONTROL: u8 = 0;
/// Frame kind byte for raw `f32` LE PCM.
pub const KIND_AUDIO: u8 = 1;
/// Largest accepted payload, in bytes (about four minutes of audio).
pub const MAX_FRAME_LEN: usize = 16 * 1024 * 1024;

/// One decoded frame.
#[derive(Debug, Clone, PartialEq)]
pub enum Frame {
    /// A control message.
    Control(Message),
    /// 16 kHz mono samples.
    Audio(Vec<f32>),
}

fn write_raw<W: Write>(w: &mut W, kind: u8, payload: &[u8]) -> Result<()> {
    if payload.len() > MAX_FRAME_LEN {
        return Err(Error::FrameTooLarge {
            len: payload.len(),
            max: MAX_FRAME_LEN,
        });
    }
    let mut header = [0u8; 5];
    header[0] = kind;
    header[1..].copy_from_slice(&(payload.len() as u32).to_le_bytes());
    w.write_all(&header)?;
    w.write_all(payload)?;
    w.flush()?;
    Ok(())
}

/// Writes a control message.
pub fn write_message<W: Write>(w: &mut W, msg: &Message) -> Result<()> {
    write_raw(w, KIND_CONTROL, &serde_json::to_vec(msg)?)
}

/// Writes an audio frame.
pub fn write_audio<W: Write>(w: &mut W, samples: &[f32]) -> Result<()> {
    let bytes: Vec<u8> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
    write_raw(w, KIND_AUDIO, &bytes)
}

/// Writes either kind of frame.
pub fn write_frame<W: Write>(w: &mut W, frame: &Frame) -> Result<()> {
    match frame {
        Frame::Control(msg) => write_message(w, msg),
        Frame::Audio(samples) => write_audio(w, samples),
    }
}

/// Reads one frame, blocking. A clean end of stream between frames is [`Error::Closed`].
pub fn read_frame<R: Read>(r: &mut R) -> Result<Frame> {
    let mut header = [0u8; 5];
    match r.read_exact(&mut header) {
        Ok(()) => {}
        Err(e) if e.kind() == ErrorKind::UnexpectedEof => return Err(Error::Closed),
        Err(e) => return Err(e.into()),
    }
    let len = u32::from_le_bytes([header[1], header[2], header[3], header[4]]) as usize;
    if len > MAX_FRAME_LEN {
        return Err(Error::FrameTooLarge {
            len,
            max: MAX_FRAME_LEN,
        });
    }
    let mut payload = vec![0u8; len];
    r.read_exact(&mut payload)?;
    match header[0] {
        KIND_CONTROL => Ok(Frame::Control(serde_json::from_slice(&payload)?)),
        KIND_AUDIO if len.is_multiple_of(4) => Ok(Frame::Audio(
            payload
                .as_chunks::<4>()
                .0
                .iter()
                .map(|b| f32::from_le_bytes(*b))
                .collect(),
        )),
        KIND_AUDIO => Err(Error::BadAudioLength(len)),
        kind => Err(Error::UnknownKind(kind)),
    }
}

/// What a peer announced in its `Hello`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Peer {
    /// The peer's role.
    pub role: Role,
    /// The peer's process id.
    pub pid: u32,
}

/// Sends our `Hello`.
pub fn send_hello<W: Write>(w: &mut W, role: Role) -> Result<()> {
    write_message(w, &Message::hello(role))
}

/// Reads the peer's `Hello` and checks its protocol version.
pub fn expect_hello<R: Read>(r: &mut R) -> Result<Peer> {
    match read_frame(r)? {
        Frame::Control(Message::Hello {
            protocol,
            role,
            pid,
        }) if protocol == PROTOCOL_VERSION => Ok(Peer { role, pid }),
        Frame::Control(Message::Hello { protocol, .. }) => Err(Error::VersionMismatch {
            ours: PROTOCOL_VERSION,
            theirs: protocol,
        }),
        _ => Err(Error::ExpectedHello),
    }
}

/// Sends our `Hello`, then reads and checks the peer's. Both sides call this, so it does not
/// deadlock on a socket (each `Hello` fits in the buffer).
pub fn handshake<R: Read, W: Write>(r: &mut R, w: &mut W, role: Role) -> Result<Peer> {
    send_hello(w, role)?;
    expect_hello(r)
}
