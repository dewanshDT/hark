use std::ffi::c_void;
use std::sync::Mutex;

use block2::RcBlock;
use core_foundation::base::TCFType;
use core_foundation::boolean::CFBoolean;
use core_foundation::dictionary::CFDictionary;
use core_foundation::string::CFString;
use objc2::runtime::Bool;
use objc2::{class, msg_send};

use super::objc::nsstring;
use crate::perm::{Permission, Permissions, from_av_status, from_hid_access};

#[link(name = "AVFoundation", kind = "framework")]
unsafe extern "C" {}

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXIsProcessTrusted() -> bool;
    fn AXIsProcessTrustedWithOptions(options: *const c_void) -> bool;
}

#[link(name = "IOKit", kind = "framework")]
unsafe extern "C" {
    fn IOHIDCheckAccess(request: u32) -> u32;
    fn IOHIDRequestAccess(request: u32) -> bool;
}

const HID_LISTEN_EVENT: u32 = 1;
const MEDIA_TYPE_AUDIO: &str = "soun";

pub(crate) fn permissions() -> Permissions {
    let mic: isize = unsafe {
        let media = nsstring(MEDIA_TYPE_AUDIO);
        msg_send![class!(AVCaptureDevice), authorizationStatusForMediaType: &*media]
    };
    Permissions {
        microphone: from_av_status(mic),
        input_monitoring: from_hid_access(unsafe { IOHIDCheckAccess(HID_LISTEN_EVENT) }),
        accessibility: if unsafe { AXIsProcessTrusted() } {
            Permission::Granted
        } else {
            Permission::Denied
        },
    }
}

pub(crate) fn is_trusted() -> bool {
    unsafe { AXIsProcessTrusted() }
}

pub(crate) fn request_microphone(done: Box<dyn FnOnce(bool) + Send>) {
    let done = Mutex::new(Some(done));
    let block = RcBlock::new(move |granted: Bool| {
        if let Some(f) = done.lock().ok().and_then(|mut g| g.take()) {
            f(granted.as_bool());
        }
    });
    unsafe {
        let media = nsstring(MEDIA_TYPE_AUDIO);
        let _: () = msg_send![
            class!(AVCaptureDevice),
            requestAccessForMediaType: &*media,
            completionHandler: &*block
        ];
    }
}

pub(crate) fn request_input_monitoring() {
    unsafe {
        IOHIDRequestAccess(HID_LISTEN_EVENT);
    }
}

pub(crate) fn request_accessibility() -> bool {
    let options = CFDictionary::from_CFType_pairs(&[(
        CFString::from_static_string("AXTrustedCheckOptionPrompt"),
        CFBoolean::true_value(),
    )]);
    unsafe { AXIsProcessTrustedWithOptions(options.as_concrete_TypeRef() as *const c_void) }
}
