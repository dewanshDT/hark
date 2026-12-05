mod fnkey;
mod focus;
mod hotkey;
mod insert;
mod login;
mod objc;
mod perms;
mod secure;

pub(crate) use fnkey::{fn_key_raw, set_fn_key_raw};
pub(crate) use focus::{focused_field, insert_selected_text};
pub(crate) use hotkey::HotkeyInner;
pub(crate) use insert::{copy_to_clipboard, paste, send_undo, type_text};
pub(crate) use login::{login_item_enabled, set_login_item};
pub(crate) use objc::{activate_app, frontmost_app, open_url, play_sound};
pub(crate) use perms::{permissions, request_accessibility, request_microphone};
pub(crate) use secure::secure_input;
