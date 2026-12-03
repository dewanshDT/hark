use std::path::Path;
use std::thread;
use std::time::Instant;

use crate::resample::resample_to_16k;
use crate::{Error, FRAME_DURATION, FRAME_SAMPLES, Frame, Result, SAMPLE_RATE};

/// How quickly a [`FileSource`] hands out frames.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Pace {
    /// One frame per 30 ms of wall-clock time, like a live microphone.
    #[default]
    Realtime,
    /// As fast as the consumer pulls.
    Fast,
}

/// A WAV file decoded to 16 kHz mono and served as 30 ms [`Frame`]s.
///
/// The final partial frame is zero-padded so every frame has [`FRAME_SAMPLES`] samples.
/// Iteration ends after the last frame.
#[derive(Debug)]
pub struct FileSource {
    samples: Vec<f32>,
    next: usize,
    pace: Pace,
    started: Option<Instant>,
}

impl FileSource {
    /// Reads and converts the WAV file at `path`.
    pub fn open(path: impl AsRef<Path>, pace: Pace) -> Result<Self> {
        let (samples, rate) = read_wav_mono(path.as_ref())?;
        Ok(Self::from_samples(resample_to_16k(&samples, rate)?, pace))
    }

    /// Serves already-16 kHz mono samples.
    pub fn from_samples(samples: Vec<f32>, pace: Pace) -> Self {
        Self {
            samples,
            next: 0,
            pace,
            started: None,
        }
    }

    /// The decoded 16 kHz mono samples (unpadded).
    pub fn samples(&self) -> &[f32] {
        &self.samples
    }

    /// Audio duration.
    pub fn duration(&self) -> std::time::Duration {
        std::time::Duration::from_secs_f64(self.samples.len() as f64 / f64::from(SAMPLE_RATE))
    }
}

impl Iterator for FileSource {
    type Item = Frame;

    fn next(&mut self) -> Option<Frame> {
        let start = self.next * FRAME_SAMPLES;
        if start >= self.samples.len() {
            return None;
        }
        if self.pace == Pace::Realtime {
            let started = *self.started.get_or_insert_with(Instant::now);
            let due = started + FRAME_DURATION * self.next as u32;
            if let Some(wait) = due.checked_duration_since(Instant::now()) {
                thread::sleep(wait);
            }
        }
        let end = (start + FRAME_SAMPLES).min(self.samples.len());
        let mut frame = self.samples[start..end].to_vec();
        frame.resize(FRAME_SAMPLES, 0.0);
        self.next += 1;
        Some(frame)
    }
}

fn read_wav_mono(path: &Path) -> Result<(Vec<f32>, u32)> {
    let mut reader = hound::WavReader::open(path)?;
    let spec = reader.spec();
    let channels = usize::from(spec.channels.max(1));

    let interleaved: Vec<f32> = match (spec.sample_format, spec.bits_per_sample) {
        (hound::SampleFormat::Float, 32) => reader
            .samples::<f32>()
            .collect::<std::result::Result<_, _>>()?,
        (hound::SampleFormat::Int, bits @ 8..=32) => {
            let scale = 1.0 / (1u64 << (bits - 1)) as f32;
            reader
                .samples::<i32>()
                .map(|s| s.map(|v| v as f32 * scale))
                .collect::<std::result::Result<_, _>>()?
        }
        (format, bits) => {
            return Err(Error::Unsupported(format!("{format:?} {bits}-bit")));
        }
    };

    let mono = interleaved
        .chunks_exact(channels)
        .map(|frame| frame.iter().sum::<f32>() / channels as f32)
        .collect();
    Ok((mono, spec.sample_rate))
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::*;

    fn write_wav(path: &Path, rate: u32, channels: u16, secs: f32) {
        let spec = hound::WavSpec {
            channels,
            sample_rate: rate,
            bits_per_sample: 16,
            sample_format: hound::SampleFormat::Int,
        };
        let mut w = hound::WavWriter::create(path, spec).unwrap();
        for i in 0..(rate as f32 * secs) as usize {
            let v = ((2.0 * std::f32::consts::PI * 440.0 * i as f32 / rate as f32).sin() * 16_000.0)
                as i16;
            for _ in 0..channels {
                w.write_sample(v).unwrap();
            }
        }
        w.finalize().unwrap();
    }

    #[test]
    fn frames_are_30ms_and_cover_the_clip() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("a.wav");
        write_wav(&path, 16_000, 1, 1.0);
        let src = FileSource::open(&path, Pace::Fast).unwrap();
        assert_eq!(src.samples().len(), 16_000);
        let frames: Vec<_> = src.collect();
        assert_eq!(frames.len(), 34);
        assert!(frames.iter().all(|f| f.len() == FRAME_SAMPLES));
        assert!(frames[33][16_000 - 33 * 480..].iter().all(|&s| s == 0.0));
    }

    #[test]
    fn stereo_44k_becomes_mono_16k() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("b.wav");
        write_wav(&path, 44_100, 2, 2.0);
        let src = FileSource::open(&path, Pace::Fast).unwrap();
        assert_eq!(src.samples().len(), 32_000);
        let peak = src.samples().iter().fold(0.0f32, |m, s| m.max(s.abs()));
        assert!((0.45..0.52).contains(&peak), "peak {peak}");
    }

    #[test]
    fn fast_pace_does_not_sleep() {
        let src = FileSource::from_samples(vec![0.1; FRAME_SAMPLES * 100], Pace::Fast);
        let t = Instant::now();
        assert_eq!(src.count(), 100);
        assert!(t.elapsed() < Duration::from_millis(300));
    }

    #[test]
    fn realtime_pace_tracks_the_clock() {
        let src = FileSource::from_samples(vec![0.1; FRAME_SAMPLES * 10], Pace::Realtime);
        let t = Instant::now();
        assert_eq!(src.count(), 10);
        let e = t.elapsed();
        assert!(e >= Duration::from_millis(9 * 30), "{e:?}");
        assert!(e < Duration::from_millis(9 * 30 + 150), "{e:?}");
    }

    #[test]
    fn works_through_the_trait_object() {
        let boxed: Box<dyn crate::AudioFrames> =
            Box::new(FileSource::from_samples(vec![0.0; 1000], Pace::Fast));
        assert_eq!(boxed.count(), 3);
    }
}
