//! Hark's caption overlay.
//!
//! [`View`] and [`OverlayAction`] are plain data; [`model`] turns a view into a wrapped view
//! model and [`layout`] into positioned rectangles and text. A backend draws that plan in a
//! borderless window created on show and destroyed on hide: Core Animation layers on macOS, a
//! Slint window elsewhere. Everything except [`Overlay`], [`headless`] and `native` is
//! toolkit-free.

pub mod diff;
#[cfg(feature = "soft")]
mod fallback;
mod frame;
#[cfg(not(target_os = "macos"))]
pub mod headless;
pub mod layout;
pub mod model;
#[cfg(target_os = "macos")]
pub mod native;
mod overlay;
pub mod placement;
mod platform;
#[cfg(not(target_os = "macos"))]
mod slint_surface;
#[cfg(feature = "soft")]
pub mod soft;
mod surface;
pub mod text;
pub mod tokens;
#[cfg(not(target_os = "macos"))]
mod ui;
pub mod view;
#[cfg(all(windows, feature = "soft"))]
pub mod winlayer;

pub use frame::Frame;
pub use overlay::{Overlay, OverlayError, OverlayHandle};
pub use platform::set_accessory_policy;
pub use view::{Caption, Levels, Notice, NoticeAction, OverlayAction, View};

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
