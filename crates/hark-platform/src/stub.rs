use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::Sender;

use crate::{AppInfo, Error, KeyMsg, Permission, Permissions, Result, SecureInput, Shortcut};

pub(crate) struct HotkeyInner;

impl HotkeyInner {
    pub(crate) fn start(_: Sender<KeyMsg>, _: Arc<AtomicBool>, _: Shortcut) -> Result<Self> {
        Err(Error::Unsupported)
    }

    pub(crate) fn set_shortcut(&self, _: Shortcut) {}

    pub(crate) fn set_recording(&self, _: bool) {}

    pub(crate) fn set_paste_shortcut(&self, _: Option<Shortcut>) {}

    pub(crate) fn set_can_paste(&self, _: bool) {}
}

pub(crate) fn permissions() -> Permissions {
    Permissions {
        microphone: Permission::Denied,
        accessibility: Permission::Denied,
    }
}

pub(crate) fn request_microphone(done: Box<dyn FnOnce(bool) + Send>) {
    done(false);
}

pub(crate) fn request_accessibility() -> bool {
    false
}

pub(crate) fn open_url(_: &str) -> Result<()> {
    Err(Error::Unsupported)
}

pub(crate) fn frontmost_app() -> Option<AppInfo> {
    None
}

pub(crate) fn copy_to_clipboard(_: &str) -> Result<()> {
    Err(Error::Unsupported)
}

pub(crate) fn paste(_: &str) -> Result<()> {
    Err(Error::Unsupported)
}

pub(crate) fn insert_selected_text(_: &str) -> bool {
    false
}

pub(crate) fn type_text(_: &str, _: Option<i32>) -> Result<()> {
    Err(Error::Unsupported)
}

pub(crate) fn send_undo() -> Result<()> {
    Err(Error::Unsupported)
}

pub(crate) fn login_item_enabled() -> bool {
    false
}

pub(crate) fn set_login_item(_: bool) -> Result<()> {
    Err(Error::Unsupported)
}

pub(crate) fn play_sound(_: &str) {}

pub(crate) fn activate_app(_: i32) {}

pub(crate) fn secure_input() -> Option<SecureInput> {
    None
}

pub(crate) fn focused_field() -> crate::text::Field {
    crate::text::Field::Unknown
}

pub(crate) fn fn_key_raw() -> Result<Option<i32>> {
    Err(Error::Unsupported)
}

pub(crate) fn set_fn_key_raw(_: i32) -> Result<()> {
    Err(Error::Unsupported)
}
