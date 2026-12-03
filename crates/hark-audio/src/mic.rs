use std::sync::mpsc::{self, Receiver, Sender};
use std::thread::{self, JoinHandle};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat};

use crate::framer::Framer;
use crate::resample::StreamResampler;
use crate::{Error, Frame, Result};

/// An audio input device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InputDevice {
    /// Position in [`MicSource::list_devices`]; usable with [`MicSource::start`].
    pub index: usize,
    /// Human-readable name.
    pub name: String,
    /// Whether this is the system default input.
    pub is_default: bool,
}

fn backend(e: impl std::fmt::Display) -> Error {
    Error::Backend(e.to_string())
}

fn input_devices(host: &cpal::Host) -> Result<Vec<cpal::Device>> {
    Ok(host
        .devices()
        .map_err(backend)?
        .filter(|d| d.supports_input())
        .collect())
}

fn describe(device: &cpal::Device) -> String {
    device
        .description()
        .map(|d| d.to_string())
        .or_else(|_| device.id().map(|i| i.to_string()))
        .unwrap_or_else(|_| "unknown".to_owned())
}

/// Live microphone capture as 16 kHz mono 30 ms [`Frame`]s.
///
/// The OS stream lives on its own thread and is closed by [`stop`](Self::stop) or on drop.
/// Iterating blocks until the next frame; after `stop` the already captured frames drain
/// and then iteration ends.
pub struct MicSource {
    frames: Receiver<Frame>,
    stop: Option<Sender<()>>,
    worker: Option<JoinHandle<()>>,
    device_name: String,
}

impl MicSource {
    /// Lists input devices.
    pub fn list_devices() -> Result<Vec<InputDevice>> {
        let host = cpal::default_host();
        let default = host.default_input_device().map(|d| describe(&d));
        Ok(input_devices(&host)?
            .iter()
            .enumerate()
            .map(|(index, d)| {
                let name = describe(d);
                InputDevice {
                    index,
                    is_default: default.as_deref() == Some(name.as_str()),
                    name,
                }
            })
            .collect())
    }

    /// Starts capturing from the default input (`None`) or the device whose index or
    /// (case-insensitive, partial) name matches `device`.
    pub fn start(device: Option<&str>) -> Result<Self> {
        let selector = device.map(str::to_owned);
        let (frame_tx, frames) = mpsc::channel();
        let (stop_tx, stop_rx) = mpsc::channel::<()>();
        let (ready_tx, ready_rx) = mpsc::channel::<Result<String>>();

        let worker = thread::Builder::new()
            .name("hark-mic".into())
            .spawn(move || {
                // cpal streams are not Send on every platform, so build and drop it here.
                match open_stream(selector.as_deref(), frame_tx) {
                    Ok((stream, name)) => {
                        let _ = ready_tx.send(Ok(name));
                        let _ = stop_rx.recv();
                        drop(stream);
                    }
                    Err(e) => {
                        let _ = ready_tx.send(Err(e));
                    }
                }
            })
            .map_err(backend)?;

        match ready_rx.recv() {
            Ok(Ok(device_name)) => Ok(Self {
                frames,
                stop: Some(stop_tx),
                worker: Some(worker),
                device_name,
            }),
            Ok(Err(e)) => {
                let _ = worker.join();
                Err(e)
            }
            Err(_) => Err(Error::Backend("audio thread exited during start".into())),
        }
    }

    /// Name of the device in use.
    pub fn device_name(&self) -> &str {
        &self.device_name
    }

    /// Closes the OS stream. Frames already captured remain readable.
    pub fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            let _ = stop.send(());
        }
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

impl Iterator for MicSource {
    type Item = Frame;

    fn next(&mut self) -> Option<Frame> {
        self.frames.recv().ok()
    }
}

impl Drop for MicSource {
    fn drop(&mut self) {
        self.stop();
    }
}

fn open_stream(selector: Option<&str>, tx: Sender<Frame>) -> Result<(cpal::Stream, String)> {
    let host = cpal::default_host();
    let device = match selector {
        None => host
            .default_input_device()
            .ok_or_else(|| Error::DeviceNotFound("no default input device".into()))?,
        Some(sel) => {
            let mut all = input_devices(&host)?;
            let by_index = sel.parse::<usize>().ok().filter(|&i| i < all.len());
            let needle = sel.to_lowercase();
            let position = by_index.or_else(|| {
                all.iter()
                    .position(|d| describe(d).to_lowercase().contains(&needle))
            });
            let i = position.ok_or_else(|| Error::DeviceNotFound(sel.to_owned()))?;
            all.swap_remove(i)
        }
    };
    let name = describe(&device);
    let config = device.default_input_config().map_err(backend)?;
    let channels = usize::from(config.channels());
    let rate = config.sample_rate();
    let format = config.sample_format();
    let config = config.into();

    let sink = Sink::new(rate, channels, tx)?;
    let on_error = |e: cpal::Error| eprintln!("hark-audio: stream error: {e}");

    macro_rules! build {
        ($t:ty) => {{
            let mut sink = sink;
            device.build_input_stream(
                config,
                move |data: &[$t], _: &cpal::InputCallbackInfo| sink.push(data),
                on_error,
                None,
            )
        }};
    }
    let stream = match format {
        SampleFormat::F32 => build!(f32),
        SampleFormat::I16 => build!(i16),
        SampleFormat::I32 => build!(i32),
        SampleFormat::U16 => build!(u16),
        SampleFormat::I8 => build!(i8),
        other => return Err(Error::Backend(format!("unsupported sample format {other}"))),
    }
    .map_err(backend)?;
    stream.play().map_err(backend)?;
    Ok((stream, name))
}

/// Downmixes, resamples and frames device callbacks.
struct Sink {
    channels: usize,
    resampler: StreamResampler,
    framer: Framer,
    mono: Vec<f32>,
    resampled: Vec<f32>,
    tx: Sender<Frame>,
}

impl Sink {
    fn new(rate: u32, channels: usize, tx: Sender<Frame>) -> Result<Self> {
        Ok(Self {
            channels: channels.max(1),
            resampler: StreamResampler::new(rate)?,
            framer: Framer::default(),
            mono: Vec::new(),
            resampled: Vec::new(),
            tx,
        })
    }

    fn push<T: Sample>(&mut self, data: &[T])
    where
        f32: FromSample<T>,
    {
        self.mono.clear();
        self.mono.extend(
            data.chunks_exact(self.channels).map(|f| {
                f.iter().map(|&s| f32::from_sample(s)).sum::<f32>() / self.channels as f32
            }),
        );
        self.resampled.clear();
        if self
            .resampler
            .process(&self.mono, &mut self.resampled)
            .is_err()
        {
            return;
        }
        let tx = &self.tx;
        self.framer.push(&self.resampled, |frame| {
            let _ = tx.send(frame);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sink_downmixes_resamples_and_frames() {
        let (tx, rx) = mpsc::channel();
        let mut sink = Sink::new(48_000, 2, tx).unwrap();
        let stereo: Vec<f32> = (0..48_000 * 2)
            .map(|i| if i % 2 == 0 { 0.4 } else { 0.2 })
            .collect();
        for piece in stereo.chunks(960) {
            sink.push(piece);
        }
        let frames: Vec<Frame> = rx.try_iter().collect();
        assert!(frames.len() >= 30, "{}", frames.len());
        assert!(frames.iter().all(|f| f.len() == crate::FRAME_SAMPLES));
        let mid = &frames[frames.len() / 2];
        assert!((mid[100] - 0.3).abs() < 0.02, "{}", mid[100]);
    }

    #[test]
    fn listing_devices_does_not_panic_without_hardware() {
        let _ = MicSource::list_devices();
    }
}
