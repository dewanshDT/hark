//! The real microphone: a pump thread moves frames from `hark-audio` into the controller.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::thread;

use hark_audio::MicSource;

use crate::ports::{Input, Mic, MicError};

/// [`Mic`] over [`MicSource`].
pub struct RealMic {
    tx: Sender<Input>,
    stop: Option<Arc<AtomicBool>>,
}

impl RealMic {
    /// A mic that delivers into `tx`.
    pub fn new(tx: Sender<Input>) -> Self {
        Self { tx, stop: None }
    }
}

impl Mic for RealMic {
    fn start(&mut self, session: u64, device: &str) -> Result<(), MicError> {
        self.stop();
        let selector = (!device.is_empty()).then_some(device);
        let mut source =
            MicSource::start(selector).map_err(|e| MicError::Unavailable(e.to_string()))?;
        tracing::info!(device = source.device_name(), session, "mic open");
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(Arc::clone(&stop));
        let tx = self.tx.clone();
        let spawned = thread::Builder::new()
            .name("hark-mic-pump".into())
            .spawn(move || {
                // Frames arrive every 30 ms, so the stop flag is seen promptly.
                while !stop.load(Ordering::SeqCst) {
                    match source.next() {
                        Some(samples) => {
                            if tx.send(Input::Audio { session, samples }).is_err() {
                                return;
                            }
                        }
                        None => break,
                    }
                }
                source.stop();
                for samples in &mut source {
                    let _ = tx.send(Input::Audio { session, samples });
                }
                let _ = tx.send(Input::MicClosed { session });
            });
        spawned
            .map(drop)
            .map_err(|e| MicError::Unavailable(e.to_string()))
    }

    fn stop(&mut self) {
        if let Some(stop) = self.stop.take() {
            stop.store(true, Ordering::SeqCst);
        }
    }
}
