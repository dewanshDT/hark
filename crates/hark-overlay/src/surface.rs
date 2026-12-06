//! What the overlay state machine needs from a drawing backend.
#![allow(dead_code)]

use hark_config::Captions;

use crate::layout::Plan;
use crate::model::ViewModel;

/// Everything a backend may draw from.
pub(crate) struct Draw<'a> {
    pub vm: &'a ViewModel,
    pub plan: &'a Plan,
    pub cfg: &'a Captions,
    /// Opacity of the caption word at an index while it fades in.
    pub alpha: &'a dyn Fn(usize) -> f32,
}

/// Pointer events a backend with its own windows reports.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Pointer {
    Move,
    Down,
    Up,
    Exit,
}

/// A place the overlay is drawn: creates its window on the first [`Surface::present`] and
/// destroys it on [`Surface::dismiss`].
pub(crate) trait Surface {
    /// Draw `d`, showing the window if it is not up. False when it could not be shown.
    fn present(&mut self, d: &Draw<'_>) -> bool;

    /// Redraw only what a word fade changes.
    fn refresh(&mut self, d: &Draw<'_>) {
        self.present(d);
    }

    /// Start or cancel the fade-out of the whole overlay.
    fn set_fading(&mut self, fading: bool);

    /// Detach the window now; the returned closure closes and drops it and must run on a later
    /// loop turn, outside the callback that asked for the dismissal.
    fn dismiss(&mut self) -> Option<Box<dyn FnOnce()>>;

    /// The backend animates new words itself; the overlay need not tick.
    fn animates_words(&self) -> bool {
        false
    }

    /// The backend draws pulses itself, so the overlay ticks while the plan has any.
    fn animates_pulses(&self) -> bool {
        false
    }

    /// The overlay is part-way through its fade-out and needs ticks until it is gone.
    fn is_fading(&self) -> bool {
        false
    }

    /// A pointer event at `(x, y)` in window points, top-left origin. Returns the index of a
    /// button that was just clicked.
    fn pointer(&mut self, _event: Pointer, _x: f32, _y: f32) -> Option<usize> {
        None
    }
}
