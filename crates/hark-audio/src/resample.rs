use rubato::audioadapter_buffers::direct::InterleavedSlice;
use rubato::{Fft, FixedSync, Resampler};

use crate::{Error, Result, SAMPLE_RATE};

const CHUNK: usize = 1024;

fn err(e: impl std::fmt::Display) -> Error {
    Error::Resample(e.to_string())
}

/// Streaming mono resampler to 16 kHz.
///
/// Input of any length may be pushed; output is delay-compensated, so the first output
/// sample lines up with the first input sample.
pub struct StreamResampler {
    inner: Option<Box<dyn Resampler<f32>>>,
    pending: Vec<f32>,
    out_buf: Vec<f32>,
    skip: usize,
    ratio: f64,
    total_in: u64,
    emitted: u64,
}

impl StreamResampler {
    /// A resampler from `from_hz` to 16 kHz. Pass-through when the rates already match.
    pub fn new(from_hz: u32) -> Result<Self> {
        let inner: Option<Box<dyn Resampler<f32>>> = if from_hz == SAMPLE_RATE {
            None
        } else {
            let r = Fft::<f32>::new(
                from_hz as usize,
                SAMPLE_RATE as usize,
                CHUNK,
                1,
                FixedSync::Input,
            )
            .map_err(err)?;
            Some(Box::new(r))
        };
        let (skip, out_buf, ratio) = match &inner {
            Some(r) => (
                r.output_delay(),
                vec![0.0; r.output_frames_max()],
                r.resample_ratio(),
            ),
            None => (0, Vec::new(), 1.0),
        };
        Ok(Self {
            inner,
            pending: Vec::new(),
            out_buf,
            skip,
            ratio,
            total_in: 0,
            emitted: 0,
        })
    }

    /// Resamples `input`, appending whatever output is ready to `out`.
    pub fn process(&mut self, input: &[f32], out: &mut Vec<f32>) -> Result<()> {
        self.total_in += input.len() as u64;
        if self.inner.is_none() {
            out.extend_from_slice(input);
            self.emitted += input.len() as u64;
            return Ok(());
        }
        self.pending.extend_from_slice(input);
        self.drain(out)
    }

    /// Flushes the tail so the total output length matches `input_len * 16000 / rate`.
    pub fn finish(&mut self, out: &mut Vec<f32>) -> Result<()> {
        if self.inner.is_none() {
            return Ok(());
        }
        let expected = (self.total_in as f64 * self.ratio).round() as u64;
        while self.emitted < expected {
            let need = self.inner.as_ref().map_or(0, |r| r.input_frames_next());
            self.pending.resize(self.pending.len().max(need), 0.0);
            self.drain(out)?;
        }
        out.truncate(out.len() - (self.emitted - expected) as usize);
        self.emitted = expected;
        Ok(())
    }

    fn drain(&mut self, out: &mut Vec<f32>) -> Result<()> {
        let Some(resampler) = self.inner.as_mut() else {
            return Ok(());
        };
        loop {
            let need = resampler.input_frames_next();
            if self.pending.len() < need {
                return Ok(());
            }
            let input = InterleavedSlice::new(&self.pending[..need], 1, need).map_err(err)?;
            let frames = self.out_buf.len();
            let mut output =
                InterleavedSlice::new_mut(&mut self.out_buf, 1, frames).map_err(err)?;
            let (used, produced) = resampler
                .process_into_buffer(&input, &mut output, None)
                .map_err(err)?;
            self.pending.drain(..used);

            let skip = self.skip.min(produced);
            self.skip -= skip;
            out.extend_from_slice(&self.out_buf[skip..produced]);
            self.emitted += (produced - skip) as u64;
        }
    }
}

/// Resamples a whole mono clip to 16 kHz.
pub fn resample_to_16k(samples: &[f32], from_hz: u32) -> Result<Vec<f32>> {
    let mut resampler = StreamResampler::new(from_hz)?;
    let mut out =
        Vec::with_capacity((samples.len() as f64 * 16_000.0 / from_hz as f64) as usize + CHUNK);
    resampler.process(samples, &mut out)?;
    resampler.finish(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sine(hz: f32, rate: u32, secs: f32) -> Vec<f32> {
        (0..(rate as f32 * secs) as usize)
            .map(|i| (2.0 * std::f32::consts::PI * hz * i as f32 / rate as f32).sin() * 0.5)
            .collect()
    }

    #[test]
    fn output_length_matches_ratio_for_common_rates() {
        for rate in [8_000, 22_050, 32_000, 44_100, 48_000, 96_000] {
            let input = sine(440.0, rate, 1.5);
            let out = resample_to_16k(&input, rate).unwrap();
            let expected = (input.len() as f64 * 16_000.0 / rate as f64).round() as usize;
            assert_eq!(out.len(), expected, "rate {rate}");
        }
    }

    #[test]
    fn tone_keeps_its_frequency_and_alignment() {
        let out = resample_to_16k(&sine(440.0, 48_000, 1.0), 48_000).unwrap();
        let expected = sine(440.0, 16_000, 1.0);
        let err: f32 = out[2000..14_000]
            .iter()
            .zip(&expected[2000..14_000])
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(err < 0.02, "max deviation {err}");
    }

    #[test]
    fn same_rate_is_identity() {
        let input = sine(300.0, 16_000, 0.1);
        assert_eq!(resample_to_16k(&input, 16_000).unwrap(), input);
    }

    #[test]
    fn streaming_in_odd_pieces_equals_one_shot() {
        let input = sine(500.0, 44_100, 1.0);
        let whole = resample_to_16k(&input, 44_100).unwrap();
        let mut r = StreamResampler::new(44_100).unwrap();
        let mut out = Vec::new();
        for piece in input.chunks(997) {
            r.process(piece, &mut out).unwrap();
        }
        r.finish(&mut out).unwrap();
        assert_eq!(out.len(), whole.len());
        let max = out
            .iter()
            .zip(&whole)
            .map(|(a, b)| (a - b).abs())
            .fold(0.0, f32::max);
        assert!(max < 1e-4);
    }
}
