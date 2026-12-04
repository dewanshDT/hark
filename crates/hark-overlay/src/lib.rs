//! Hark's caption overlay.
//!
//! [`View`] and [`OverlayAction`] are plain data; [`model`] turns a view into a wrapped view
//! model; the Slint renderer draws it in a borderless window that is created on show and
//! destroyed on hide. Everything except [`Overlay`] and [`headless`] is toolkit-free, so an
//! AppKit implementation could replace the renderer.

pub mod diff;
pub mod headless;
pub mod layout;
pub mod model;
mod overlay;
pub mod placement;
mod platform;
pub mod text;
pub mod tokens;
mod ui;
pub mod view;

pub use overlay::{Overlay, OverlayError, OverlayHandle};
pub use platform::set_accessory_policy;
pub use view::{Caption, Notice, NoticeAction, OverlayAction, View};

/// Main-thread helpers for code that shares the overlay's event loop, such as the menu bar.
pub mod event_loop {
    pub use slint::{Timer, TimerMode};

    /// Runs `f` on the main thread inside the event loop (queued until the loop starts).
    pub fn invoke(f: impl FnOnce() + Send + 'static) {
        let _ = slint::invoke_from_event_loop(f);
    }
}

/// Licence notice for the About screen: Slint is used under its royalty-free licence.
pub const ATTRIBUTION: &str = "Captions are drawn with Slint (slint.dev), used under the Slint Royalty-Free License. Inter is licensed under the SIL Open Font License 1.1.";
