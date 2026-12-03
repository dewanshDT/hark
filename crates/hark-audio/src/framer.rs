use crate::{FRAME_SAMPLES, Frame};

/// Re-chunks an arbitrary sample stream into fixed [`FRAME_SAMPLES`] frames.
#[derive(Debug, Default)]
pub(crate) struct Framer {
    buf: Vec<f32>,
}

impl Framer {
    pub(crate) fn push(&mut self, samples: &[f32], mut emit: impl FnMut(Frame)) {
        self.buf.extend_from_slice(samples);
        let full = self.buf.len() / FRAME_SAMPLES * FRAME_SAMPLES;
        for chunk in self.buf[..full].as_chunks::<FRAME_SAMPLES>().0 {
            emit(chunk.to_vec());
        }
        self.buf.drain(..full);
    }
}
