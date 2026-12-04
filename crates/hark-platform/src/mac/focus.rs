use std::ffi::c_void;

use core_foundation::base::{CFRelease, CFTypeRef, TCFType};
use core_foundation::string::{CFString, CFStringRef};

use crate::text::{Field, classify};

type AxRef = *const c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateSystemWide() -> AxRef;
    fn AXUIElementCopyAttributeValue(el: AxRef, attr: CFStringRef, out: *mut CFTypeRef) -> i32;
    fn AXUIElementIsAttributeSettable(el: AxRef, attr: CFStringRef, out: *mut bool) -> i32;
}

const AX_OK: i32 = 0;
const AX_NO_VALUE: i32 = -25212;

fn attribute(el: AxRef, name: &'static str) -> Result<CFTypeRef, i32> {
    let mut out: CFTypeRef = std::ptr::null();
    let name = CFString::from_static_string(name);
    let err = unsafe { AXUIElementCopyAttributeValue(el, name.as_concrete_TypeRef(), &mut out) };
    if err == AX_OK && !out.is_null() {
        Ok(out)
    } else {
        Err(err)
    }
}

/// Whether the focused element takes text. Apps that do not answer accessibility queries
/// count as unknown so that pasting is still tried in them.
pub(crate) fn focused_field() -> Field {
    unsafe {
        let system = AXUIElementCreateSystemWide();
        if system.is_null() {
            return Field::Unknown;
        }
        let focused = attribute(system, "AXFocusedUIElement");
        CFRelease(system);
        let focused = match focused {
            Ok(f) => f,
            Err(AX_NO_VALUE) => return Field::NotEditable,
            Err(_) => return Field::Unknown,
        };
        let role = attribute(focused, "AXRole")
            .ok()
            .map(|r| CFString::wrap_under_create_rule(r as CFStringRef).to_string());
        let mut settable = false;
        let value = CFString::from_static_string("AXValue");
        AXUIElementIsAttributeSettable(focused, value.as_concrete_TypeRef(), &mut settable);
        CFRelease(focused);
        classify(role.as_deref(), settable)
    }
}
