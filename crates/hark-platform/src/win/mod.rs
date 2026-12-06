//! Windows backend: low-level keyboard hook, `SendInput` / clipboard insertion, UI Automation focus
//! and the Run-key autostart. None of it needs a permission prompt.

mod focus;
mod hook;
mod input;
mod login;
pub(crate) mod machine;
mod privacy;

use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::{HSTRING, w};

pub use focus::{FocusInfo, focus_info};
pub(crate) use focus::{activate_app, focused_field, frontmost_app};
pub(crate) use hook::HotkeyInner;
pub use input::clipboard_text;
pub(crate) use input::{copy_to_clipboard, paste, send_undo};
pub(crate) use login::{enabled as login_item_enabled, set as set_login_item, taskbar_is_light};

use crate::{Error, Permission, Permissions, Result, SecureInput};

pub(crate) fn permissions() -> Permissions {
    Permissions {
        microphone: if privacy::microphone_blocked() {
            Permission::Denied
        } else {
            Permission::Granted
        },
        accessibility: Permission::Granted,
    }
}

pub(crate) fn request_microphone(done: Box<dyn FnOnce(bool) + Send>) {
    done(true);
}

pub(crate) fn request_accessibility() -> bool {
    true
}

pub(crate) fn open_url(url: &str) -> Result<()> {
    // SAFETY: ShellExecuteW with a valid NUL-terminated URL.
    let rc = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            &HSTRING::from(url),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if rc.0 as isize > 32 {
        Ok(())
    } else {
        Err(Error::System(format!("cannot open {url}")))
    }
}

pub(crate) fn insert_selected_text(_: &str) -> bool {
    false
}

pub(crate) fn type_text(text: &str, _: Option<i32>) -> Result<()> {
    input::type_text(text)
}

pub(crate) fn fn_key_raw() -> Result<Option<i32>> {
    Err(Error::Unsupported)
}

pub(crate) fn set_fn_key_raw(_: i32) -> Result<()> {
    Err(Error::Unsupported)
}

pub(crate) fn play_sound(_: &str) {}

pub(crate) fn secure_input() -> Option<SecureInput> {
    None
}

#[cfg(test)]
mod tests;
