use std::ffi::{CStr, CString, c_char};

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};

use crate::{AppInfo, Error, Result};

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

pub(super) fn nsstring(s: &str) -> Retained<AnyObject> {
    let c = CString::new(s.replace('\0', "")).unwrap_or_default();
    unsafe { msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()] }
}

pub(super) fn to_rust(s: &AnyObject) -> String {
    unsafe {
        let p: *const c_char = msg_send![s, UTF8String];
        if p.is_null() {
            String::new()
        } else {
            CStr::from_ptr(p).to_string_lossy().into_owned()
        }
    }
}

pub(crate) fn frontmost_app() -> Option<AppInfo> {
    if let Some(pid) = super::focus::focused_app_pid()
        && let Some(info) = app_info(pid)
    {
        return Some(info);
    }
    unsafe {
        let ws: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
        let app: Option<Retained<AnyObject>> = msg_send![&*ws, frontmostApplication];
        let app = app?;
        describe(&app)
    }
}

fn app_info(pid: i32) -> Option<AppInfo> {
    unsafe {
        let app: Option<Retained<AnyObject>> =
            msg_send![class!(NSRunningApplication), runningApplicationWithProcessIdentifier: pid];
        let app = app?;
        describe(&app)
    }
}

fn describe(app: &AnyObject) -> Option<AppInfo> {
    unsafe {
        let pid: i32 = msg_send![app, processIdentifier];
        let name: Option<Retained<AnyObject>> = msg_send![app, localizedName];
        let bundle: Option<Retained<AnyObject>> = msg_send![app, bundleIdentifier];
        Some(AppInfo {
            name: name.map(|n| to_rust(&n)).unwrap_or_default(),
            bundle_id: bundle.map(|b| to_rust(&b)),
            pid,
        })
    }
}

pub(crate) fn play_sound(name: &str) {
    unsafe {
        let name = nsstring(name);
        let sound: Option<Retained<AnyObject>> = msg_send![class!(NSSound), soundNamed: &*name];
        if let Some(sound) = sound {
            let _: Bool = msg_send![&*sound, play];
        }
    }
}

pub(crate) fn open_url(url: &str) -> Result<()> {
    unsafe {
        let s = nsstring(url);
        let nsurl: Option<Retained<AnyObject>> = msg_send![class!(NSURL), URLWithString: &*s];
        let nsurl = nsurl.ok_or_else(|| Error::System(format!("bad url {url}")))?;
        let ws: Retained<AnyObject> = msg_send![class!(NSWorkspace), sharedWorkspace];
        let ok: Bool = msg_send![&*ws, openURL: &*nsurl];
        if ok.as_bool() {
            Ok(())
        } else {
            Err(Error::System(format!("could not open {url}")))
        }
    }
}

pub(crate) fn activate_app(pid: i32) {
    unsafe {
        let app: Option<Retained<AnyObject>> =
            msg_send![class!(NSRunningApplication), runningApplicationWithProcessIdentifier: pid];
        if let Some(app) = app {
            let _: Bool = msg_send![&*app, activateWithOptions: 2usize];
        }
    }
}

pub(crate) fn app_name(pid: i32) -> Option<String> {
    unsafe {
        let app: Option<Retained<AnyObject>> =
            msg_send![class!(NSRunningApplication), runningApplicationWithProcessIdentifier: pid];
        let name: Option<Retained<AnyObject>> = msg_send![&*app?, localizedName];
        name.map(|n| to_rust(&n))
    }
}
