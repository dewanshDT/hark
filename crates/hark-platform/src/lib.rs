//! Per-OS glue for Hark: the fn key event tap, permission checks, frontmost app,
//! text insertion and the login item. macOS only for now; other OSes get stubs
//! that return [`Error::Unsupported`] so the workspace still builds everywhere.

#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
mod keys;
mod perm;
mod text;

#[cfg(target_os = "macos")]
#[path = "mac/mod.rs"]
mod sys;
#[cfg(not(target_os = "macos"))]
#[path = "stub.rs"]
mod sys;

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;

pub use hark_core::shortcut::{Capture, Shortcut};
pub use keys::{KeyEvent, KeyMsg};
pub use perm::{Pane, Permission, Permissions};
pub use text::{InsertMethod, InsertOutcome};

/// Errors from the platform layer.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    /// This OS has no implementation.
    #[error("not supported on this platform")]
    Unsupported,
    /// The key event tap could not be created, usually a missing permission.
    #[error(
        "cannot create the key event tap: grant Input Monitoring to this app in System Settings"
    )]
    TapDenied,
    /// A system call failed.
    #[error("{0}")]
    System(String),
}

/// Result alias for this crate.
pub type Result<T> = std::result::Result<T, Error>;

/// The frontmost application.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppInfo {
    /// Localised display name.
    pub name: String,
    /// Bundle identifier, when the app has one.
    pub bundle_id: Option<String>,
    /// Process id.
    pub pid: i32,
}

/// A running shortcut / esc key watcher. Dropping it (or [`Hotkey::stop`]) removes the tap.
pub struct Hotkey {
    inner: sys::HotkeyInner,
}

impl Hotkey {
    /// Starts the tap on its own thread. Events are timestamped inside the tap callback.
    /// While `capture_esc` is true, esc is consumed so the app underneath never sees it
    /// (needs Accessibility; see [`Hotkey::can_swallow_esc`]).
    pub fn start(
        sender: Sender<KeyMsg>,
        capture_esc: Arc<AtomicBool>,
        shortcut: Shortcut,
    ) -> Result<Hotkey> {
        Ok(Hotkey {
            inner: sys::HotkeyInner::start(sender, capture_esc, shortcut)?,
        })
    }

    /// Watches `shortcut` from now on, without reinstalling the tap.
    pub fn set_shortcut(&self, shortcut: Shortcut) {
        self.inner.set_shortcut(shortcut);
    }

    /// While on, the tap reports what the user presses as [`KeyEvent::Captured`] (and swallows
    /// it, with Accessibility) instead of watching for the shortcut.
    pub fn set_recording(&self, on: bool) {
        self.inner.set_recording(on);
    }

    /// False when only a listen-only tap could be installed (Input Monitoring without
    /// Accessibility): esc is reported but reaches the app underneath too.
    pub fn can_swallow_esc(&self) -> bool {
        self.inner.active()
    }

    /// Stops the watcher and joins its thread.
    pub fn stop(self) {}
}

/// Current state of the three permissions Hark needs.
pub fn permissions() -> Permissions {
    sys::permissions()
}

/// Asks for microphone access; `done(granted)` runs on an arbitrary thread.
pub fn request_microphone(done: impl FnOnce(bool) + Send + 'static) {
    sys::request_microphone(Box::new(done));
}

/// Triggers the Input Monitoring prompt (once per app; later calls do nothing).
pub fn request_input_monitoring() {
    sys::request_input_monitoring();
}

/// Triggers the Accessibility prompt; returns whether access is already granted.
pub fn request_accessibility() -> bool {
    sys::request_accessibility()
}

/// Opens the matching pane of System Settings > Privacy & Security.
pub fn open_settings(pane: Pane) -> Result<()> {
    sys::open_url(pane.url())
}

/// The application that currently has focus.
pub fn frontmost_app() -> Option<AppInfo> {
    sys::frontmost_app()
}

/// Brings the app with process id `pid` to the front and waits briefly for it to get focus.
/// Returns whether it is frontmost afterwards.
pub fn activate_app(pid: i32) -> bool {
    sys::activate_app(pid);
    for _ in 0..30 {
        if sys::frontmost_app().is_some_and(|a| a.pid == pid) {
            return true;
        }
        std::thread::sleep(std::time::Duration::from_millis(20));
    }
    false
}

/// Puts `text` into the focused app. Without Accessibility, or when `target` is no longer
/// frontmost, the text goes to the clipboard and [`InsertOutcome::Copied`] is returned; when
/// no text field has focus it goes there too, as [`InsertOutcome::NoField`].
pub fn insert_text(text: &str, target: Option<i32>, method: InsertMethod) -> Result<InsertOutcome> {
    let trusted = perm::is_granted(sys::permissions().accessibility);
    let frontmost = sys::frontmost_app().map(|a| a.pid);
    let field = if trusted {
        sys::focused_field()
    } else {
        text::Field::Unknown
    };
    match text::plan(trusted, target, frontmost, method, field) {
        text::Plan::NoField => {
            sys::copy_to_clipboard(text)?;
            Ok(InsertOutcome::NoField)
        }
        text::Plan::Copy => {
            sys::copy_to_clipboard(text)?;
            Ok(InsertOutcome::Copied)
        }
        text::Plan::Paste => {
            sys::paste(text)?;
            Ok(InsertOutcome::Pasted)
        }
        text::Plan::Type => {
            sys::type_text(text)?;
            Ok(InsertOutcome::Typed)
        }
    }
}

/// Replaces the clipboard contents with `text`.
pub fn copy_to_clipboard(text: &str) -> Result<()> {
    sys::copy_to_clipboard(text)
}

/// Sends ⌘Z if `pid` is still frontmost; returns whether it was sent.
pub fn undo_last(pid: i32) -> bool {
    if sys::frontmost_app().map(|a| a.pid) != Some(pid) {
        return false;
    }
    sys::send_undo().is_ok()
}

/// Plays the system sound `name` (e.g. "Tink") in the background; does nothing if it is missing.
pub fn play_sound(name: &str) {
    sys::play_sound(name);
}

/// Whether Hark is registered to open at login.
pub fn login_item_enabled() -> bool {
    sys::login_item_enabled()
}

/// Registers or unregisters the app as a login item (needs to run from a bundle).
pub fn set_login_item(enabled: bool) -> Result<()> {
    sys::set_login_item(enabled)
}

/// An app that has turned on secure keyboard input (password fields, 1Password, `sudo`).
/// While it is on, macOS hides every key press, fn included, from the key tap.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SecureInput {
    /// Name of the app holding it, when macOS says which.
    pub owner: Option<String>,
}

/// Whether secure keyboard input is on right now. Cheap enough to poll every second.
pub fn secure_input() -> Option<SecureInput> {
    sys::secure_input()
}
