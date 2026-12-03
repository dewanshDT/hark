//! The caption overlay, with the first-frame latency measured after the draw.

use hark_config::Captions;
use hark_overlay::{OverlayHandle, View};

use crate::ports::{Mark, OverlaySink};

/// [`OverlaySink`] over [`OverlayHandle`].
pub struct RealOverlay {
    handle: OverlayHandle,
}

impl RealOverlay {
    /// Drives `handle`.
    pub fn new(handle: OverlayHandle) -> Self {
        Self { handle }
    }
}

impl OverlaySink for RealOverlay {
    fn show(&mut self, view: View, mark: Option<Mark>) {
        self.handle.set_view(view);
        if let Some(m) = mark {
            self.handle.after_draw(move || {
                let ms = m.since.elapsed().as_millis();
                tracing::info!(target: "budget", "metric={} ms={ms}", m.metric);
            });
        }
    }

    fn hide(&mut self) {
        self.handle.hide();
    }

    fn set_config(&mut self, cfg: Captions) {
        self.handle.set_config(cfg);
    }
}
