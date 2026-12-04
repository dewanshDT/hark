use std::ffi::c_void;

use core_foundation::base::{CFRelease, CFTypeRef, TCFType};
use core_foundation::string::{CFString, CFStringRef};

use crate::text::{Field, classify};

type AxRef = *const c_void;

#[link(name = "ApplicationServices", kind = "framework")]
unsafe extern "C" {
    fn AXUIElementCreateSystemWide() -> AxRef;
    fn AXUIElementCopyAttributeValue(el: AxRef, attr: CFStringRef, out: *mut CFTypeRef) -> i32;
    fn AXUIElementSetAttributeValue(el: AxRef, attr: CFStringRef, value: CFTypeRef) -> i32;
    fn AXUIElementGetPid(el: AxRef, pid: *mut i32) -> i32;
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

/// The process that owns keyboard focus according to the accessibility system, which is
/// current even when `NSWorkspace.frontmostApplication` is stale in a background agent.
pub(crate) fn focused_app_pid() -> Option<i32> {
    unsafe {
        let system = AXUIElementCreateSystemWide();
        if system.is_null() {
            return None;
        }
        let app = attribute(system, "AXFocusedApplication");
        CFRelease(system);
        let app = app.ok()?;
        let mut pid = 0;
        let err = AXUIElementGetPid(app, &mut pid);
        CFRelease(app);
        (err == AX_OK && pid > 0).then_some(pid)
    }
}

/// Replaces the selection of the focused element with `text` through accessibility. False when
/// the element refuses, which many web and custom-drawn views do.
pub(crate) fn insert_selected_text(text: &str) -> bool {
    unsafe {
        let system = AXUIElementCreateSystemWide();
        if system.is_null() {
            return false;
        }
        let focused = attribute(system, "AXFocusedUIElement");
        CFRelease(system);
        let Ok(focused) = focused else { return false };
        let attr = CFString::from_static_string("AXSelectedText");
        let value = CFString::new(text);
        let err = AXUIElementSetAttributeValue(
            focused,
            attr.as_concrete_TypeRef(),
            value.as_concrete_TypeRef() as CFTypeRef,
        );
        CFRelease(focused);
        err == AX_OK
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
