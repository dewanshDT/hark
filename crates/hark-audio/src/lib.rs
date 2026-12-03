//! Audio sources for Hark.
//!
//! Every source yields [`Frame`]s: 30 ms of 16 kHz mono `f32` audio ([`FRAME_SAMPLES`]
//! samples). [`FileSource`] reads a WAV file; [`MicSource`] (feature `mic`, on by default)
//! captures the default or a named input device. Both implement [`AudioFrames`], so the
//! pipeline cannot tell them apart.

mod error;
mod file;
#[cfg(feature = "mic")]
mod framer;
mod resample;

#[cfg(feature = "mic")]
mod mic;

pub use error::{Error, Result};
pub use file::{FileSource, Pace};
pub use resample::{StreamResampler, resample_to_16k};

#[cfg(feature = "mic")]
pub use mic::{InputDevice, MicSource};

/// Sample rate of every [`Frame`], in Hz.
pub const SAMPLE_RATE: u32 = 16_000;

/// Samples per [`Frame`] (30 ms).
pub const FRAME_SAMPLES: usize = 480;

/// Duration of one [`Frame`].
pub const FRAME_DURATION: std::time::Duration = std::time::Duration::from_millis(30);

/// 30 ms of 16 kHz mono audio, `f32` in `[-1, 1]`.
pub type Frame = Vec<f32>;

/// A stream of [`Frame`]s that ends (`None`) when the source is exhausted or stopped.
pub trait AudioFrames: Iterator<Item = Frame> + Send {}

impl<T: Iterator<Item = Frame> + Send> AudioFrames for T {}
