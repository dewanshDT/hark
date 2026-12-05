//! Hark on Linux: global hotkey with hold semantics, text insertion, the overlay surface, the
//! tray icon and the focused-app lookup, for Wayland compositors and X11.
//!
//! Everything here is spike-quality contract code for the Linux platform stream: each module is
//! one backend behind a small API that `hark-platform` can call once it grows a Linux `sys`.

#![cfg(target_os = "linux")]

pub mod focus;
pub mod keymap;
pub mod overlay;
pub mod portal;
pub mod tray;
pub mod vkbd;
pub mod x11;

/// Errors from the Linux backends.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// The compositor or server lacks a protocol or portal the backend needs.
    #[error("unavailable: {0}")]
    Unavailable(String),
    /// A call failed.
    #[error("{0}")]
    System(String),
}

impl Error {
    pub(crate) fn sys(e: impl std::fmt::Display) -> Self {
        Error::System(e.to_string())
    }
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// A hotkey edge: the key went down or came up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edge {
    /// Pressed (portal `Activated`, X11 `KeyPress`, `dictate press`).
    Down,
    /// Released (portal `Deactivated`, X11 `KeyRelease`, `dictate release`).
    Up,
}

/// Which session type the process runs in, from the environment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Session {
    /// `WAYLAND_DISPLAY` is set.
    Wayland,
    /// Only `DISPLAY` is set.
    X11,
    /// Neither.
    None,
}

impl Session {
    /// Detects the session from `WAYLAND_DISPLAY` and `DISPLAY`.
    pub fn detect() -> Self {
        let set = |k| std::env::var_os(k).is_some_and(|v| !v.is_empty());
        if set("WAYLAND_DISPLAY") {
            Session::Wayland
        } else if set("DISPLAY") {
            Session::X11
        } else {
            Session::None
        }
    }
}
