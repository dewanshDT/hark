//! How Hark.app was opened, and what to do about it: a second launch hands over to the running
//! agent, a user launch or a reopen shows Hark Settings, a login launch stays in the menu bar.

use std::sync::mpsc::Sender;

use hark_config::Config;
use hark_ipc::{AppPage, Role, socket};

use crate::host;
use crate::ports::Input;

/// Why this process was started.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub enum LaunchReason {
    /// The user opened Hark.app.
    User,
    /// macOS started it at login.
    LoginItem,
}

/// `keyAELaunchedAsLogInItem` ('lgit'), the value of the open event's `keyAEPropData` ('prdt').
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
const LAUNCHED_AS_LOGIN_ITEM: u32 = u32::from_be_bytes(*b"lgit");

/// Reads the reason from the open event's `keyAEPropData`, absent when there is no such event.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn reason_from_prop_data(prop: Option<u32>) -> LaunchReason {
    match prop {
        Some(LAUNCHED_AS_LOGIN_ITEM) => LaunchReason::LoginItem,
        _ => LaunchReason::User,
    }
}

/// Whether a launch for this reason shows Hark Settings.
#[cfg_attr(not(target_os = "macos"), allow(dead_code))]
pub fn opens_settings(reason: LaunchReason) -> bool {
    reason == LaunchReason::User
}

/// The page to show: the first run until it is done, then Settings.
pub fn settings_page(first_run_done: bool) -> AppPage {
    if first_run_done {
        AppPage::Settings
    } else {
        AppPage::Welcome
    }
}

fn agent_running() -> bool {
    socket::socket_path(Role::Agent)
        .and_then(|p| socket::connect_at(&p))
        .is_ok()
}

/// When another agent is already running, opens Hark Settings (unless this is a login start) and
/// returns true: this process should exit instead of becoming a second agent.
pub fn hand_off_to_running_agent(login: bool) -> bool {
    if !agent_running() {
        return false;
    }
    if login {
        tracing::info!("another agent is running, exiting");
        return true;
    }
    let first_run_done = hark_config::config_path()
        .ok()
        .and_then(|p| Config::load_or_create(&p).ok())
        .is_none_or(|c| c.behaviour.first_run_done);
    tracing::info!("another agent is running, opening Hark Settings");
    host::open_settings(Some(settings_page(first_run_done).as_arg()));
    true
}

/// Watches for the system launching and reopening Hark.app. Call before the event loop starts.
#[cfg(target_os = "macos")]
pub fn install(tx: &Sender<Input>) {
    mac::install(tx.clone());
}

#[cfg(not(target_os = "macos"))]
pub fn install(_: &Sender<Input>) {}

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::Mutex;
    use std::sync::mpsc::Sender;

    use objc2::rc::Retained;
    use objc2::runtime::{AnyClass, AnyObject, ClassBuilder, Sel};
    use objc2::{class, msg_send, sel};

    use super::{opens_settings, reason_from_prop_data};
    use crate::ports::Input;

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}

    static TX: Mutex<Option<Sender<Input>>> = Mutex::new(None);

    fn fourcc(code: &[u8; 4]) -> u32 {
        u32::from_be_bytes(*code)
    }

    fn reopen() {
        let tx = TX.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(tx) = tx.as_ref() {
            let _ = tx.send(Input::Reopen);
        }
    }

    fn nsstring(s: &std::ffi::CStr) -> Retained<AnyObject> {
        unsafe { msg_send![class!(NSString), stringWithUTF8String: s.as_ptr()] }
    }

    fn apple_event_manager() -> Retained<AnyObject> {
        unsafe { msg_send![class!(NSAppleEventManager), sharedAppleEventManager] }
    }

    fn launch_prop_data() -> Option<u32> {
        unsafe {
            let event: Option<Retained<AnyObject>> =
                msg_send![&*apple_event_manager(), currentAppleEvent];
            let prop: Option<Retained<AnyObject>> =
                msg_send![&*event?, paramDescriptorForKeyword: fourcc(b"prdt")];
            let code: u32 = msg_send![&*prop?, enumCodeValue];
            Some(code)
        }
    }

    extern "C" fn did_finish_launching(this: &AnyObject, _: Sel, _: *mut AnyObject) {
        let reason = reason_from_prop_data(launch_prop_data());
        tracing::info!(?reason, "launched");
        if opens_settings(reason) {
            reopen();
        }
        // AppKit registers its own reopen handler while launching; registering after it wins.
        unsafe {
            let _: () = msg_send![
                &*apple_event_manager(),
                setEventHandler: this,
                andSelector: sel!(handleReopen:withReplyEvent:),
                forEventClass: fourcc(b"aevt"),
                andEventID: fourcc(b"rapp")
            ];
        }
    }

    extern "C" fn handle_reopen(_: &AnyObject, _: Sel, _: *mut AnyObject, _: *mut AnyObject) {
        tracing::info!("reopened");
        reopen();
    }

    fn observer_class() -> &'static AnyClass {
        let mut builder =
            ClassBuilder::new(c"HarkLaunchObserver", class!(NSObject)).expect("class name taken");
        unsafe {
            builder.add_method(
                sel!(didFinishLaunching:),
                did_finish_launching as extern "C" fn(_, _, _),
            );
            builder.add_method(
                sel!(handleReopen:withReplyEvent:),
                handle_reopen as extern "C" fn(_, _, _, _),
            );
        }
        builder.register()
    }

    pub fn install(tx: Sender<Input>) {
        *TX.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);
        unsafe {
            let observer: Retained<AnyObject> = msg_send![observer_class(), new];
            let center: Retained<AnyObject> =
                msg_send![class!(NSNotificationCenter), defaultCenter];
            let name = nsstring(c"NSApplicationDidFinishLaunchingNotification");
            let none: *const AnyObject = std::ptr::null();
            let _: () = msg_send![
                &*center,
                addObserver: &*observer,
                selector: sel!(didFinishLaunching:),
                name: &*name,
                object: none
            ];
            std::mem::forget(observer);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_login_item_launch_stays_in_the_menu_bar() {
        let reason = reason_from_prop_data(Some(u32::from_be_bytes(*b"lgit")));
        assert_eq!(reason, LaunchReason::LoginItem);
        assert!(!opens_settings(reason));
    }

    #[test]
    fn any_other_launch_opens_settings() {
        for prop in [None, Some(0), Some(u32::from_be_bytes(*b"svit"))] {
            assert!(opens_settings(reason_from_prop_data(prop)));
        }
    }

    #[test]
    fn the_first_run_comes_before_settings() {
        assert_eq!(settings_page(false), AppPage::Welcome);
        assert_eq!(settings_page(true), AppPage::Settings);
    }
}
