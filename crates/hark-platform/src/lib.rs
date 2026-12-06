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
#[cfg(windows)]
#[path = "win/mod.rs"]
mod sys;
#[cfg(not(any(target_os = "macos", windows)))]
#[path = "stub.rs"]
mod sys;

#[cfg(all(test, not(windows)))]
#[allow(dead_code)]
#[path = "win/machine.rs"]
mod win_machine;

#[cfg(windows)]
pub use sys::{FocusInfo, clipboard_text, focus_info};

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
    #[error("cannot create the key event tap: grant Accessibility to this app in System Settings")]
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
    /// (needs Accessibility, which the tap itself requires).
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

    /// Watches this chord as "paste the last dictation"; `None` stops watching it.
    pub fn set_paste_shortcut(&self, shortcut: Option<Shortcut>) {
        self.inner.set_paste_shortcut(shortcut);
    }

    /// Whether the paste chord has anything to do; while false it passes through to the app
    /// underneath instead of being swallowed.
    pub fn set_can_paste(&self, can: bool) {
        self.inner.set_can_paste(can);
    }

    /// While on, the tap reports what the user presses as [`KeyEvent::Captured`] (and swallows
    /// it, with Accessibility) instead of watching for the shortcut.
    pub fn set_recording(&self, on: bool) {
        self.inner.set_recording(on);
    }

    /// Stops the watcher and joins its thread.
    pub fn stop(self) {}
}

/// Whether the Windows taskbar uses the light theme; false elsewhere and when unknown.
pub fn taskbar_is_light() -> bool {
    #[cfg(windows)]
    {
        sys::taskbar_is_light()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

/// Current state of the permissions Hark needs.
pub fn permissions() -> Permissions {
    sys::permissions()
}

/// Asks for microphone access; `done(granted)` runs on an arbitrary thread.
pub fn request_microphone(done: impl FnOnce(bool) + Send + 'static) {
    sys::request_microphone(Box::new(done));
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
    let front = sys::frontmost_app();
    let frontmost = front.as_ref().map(|a| a.pid);
    let no_type_app = text::is_no_type_app(front.as_ref().and_then(|a| a.bundle_id.as_deref()));
    let field = if trusted {
        sys::focused_field()
    } else {
        text::Field::Unknown
    };
    match text::plan(trusted, target, frontmost, no_type_app, method, field) {
        text::Plan::NoField => {
            sys::copy_to_clipboard(text)?;
            Ok(InsertOutcome::NoField)
        }
        text::Plan::Copy => {
            sys::copy_to_clipboard(text)?;
            Ok(InsertOutcome::Copied)
        }
        text::Plan::Paste => insert_with(text, frontmost, method),
        text::Plan::Type => insert_with(text, frontmost, InsertMethod::Type),
    }
}

fn insert_with(text: &str, pid: Option<i32>, method: InsertMethod) -> Result<InsertOutcome> {
    let mut last = Error::Unsupported;
    for strategy in text::strategies(method) {
        let done = match strategy {
            text::Strategy::Unicode => sys::type_text(text, pid).map(|()| InsertOutcome::Typed),
            text::Strategy::Accessibility => {
                if sys::insert_selected_text(text) {
                    Ok(InsertOutcome::Typed)
                } else {
                    Err(Error::System("accessibility refused the text".into()))
                }
            }
            text::Strategy::Clipboard => sys::paste(text).map(|()| InsertOutcome::Pasted),
        };
        match done {
            Ok(outcome) => {
                tracing::info!(?strategy, ?pid, "inserted text");
                return Ok(outcome);
            }
            Err(e) => {
                tracing::warn!(?strategy, "insert path failed: {e}");
                last = e;
            }
        }
    }
    Err(last)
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

/// What macOS does when the fn key is pressed alone (System Settings > Keyboard).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FnKeyAction {
    /// "Do Nothing": fn belongs to Hark.
    DoNothing,
    /// Any other setting (emoji picker, input source, dictation), by its raw value.
    Other(i32),
    /// Never set, so the macOS default applies (the emoji picker on current releases).
    Unset,
}

impl FnKeyAction {
    pub(crate) fn from_raw(raw: Option<i32>) -> Self {
        match raw {
            Some(0) => Self::DoNothing,
            Some(n) => Self::Other(n),
            None => Self::Unset,
        }
    }
}

/// The current "Press fn key to" setting of this user.
pub fn fn_key_action() -> Result<FnKeyAction> {
    sys::fn_key_raw().map(FnKeyAction::from_raw)
}

/// Sets "Press fn key to" to "Do Nothing" and reads it back; fails if it did not stick.
pub fn set_fn_key_do_nothing() -> Result<FnKeyAction> {
    sys::set_fn_key_raw(0)?;
    let now = fn_key_action()?;
    if now == FnKeyAction::DoNothing {
        Ok(now)
    } else {
        Err(Error::System(format!(
            "fn key setting did not change: {now:?}"
        )))
    }
}

#[cfg(test)]
mod fn_key_tests {
    use super::FnKeyAction;

    #[test]
    fn raw_values_map_to_actions() {
        assert_eq!(FnKeyAction::from_raw(Some(0)), FnKeyAction::DoNothing);
        assert_eq!(FnKeyAction::from_raw(Some(2)), FnKeyAction::Other(2));
        assert_eq!(FnKeyAction::from_raw(None), FnKeyAction::Unset);
    }
}
