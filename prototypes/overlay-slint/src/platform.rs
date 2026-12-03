use std::sync::OnceLock;

use core_foundation::runloop::{CFRunLoop, kCFRunLoopCommonModes};
use core_graphics::event::{
    CGEventFlags, CGEventTap, CGEventTapLocation, CGEventTapOptions, CGEventTapPlacement,
    CGEventType,
};
use objc2::encode::{Encode, Encoding};
use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
use objc2::{class, msg_send, sel};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};

#[link(name = "AppKit", kind = "framework")]
unsafe extern "C" {}

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {
    fn CGPreflightListenEventAccess() -> bool;
    fn CGRequestListenEventAccess() -> bool;
}

const ACCESSORY_POLICY: isize = 1;
const STATUS_WINDOW_LEVEL: isize = 25;
// canJoinAllSpaces | stationary | ignoresCycle | fullScreenAuxiliary
const COLLECTION_BEHAVIOR: usize = 1 | (1 << 4) | (1 << 6) | (1 << 8);
const BOTTOM_OFFSET: f64 = 104.0;

#[repr(C)]
#[derive(Clone, Copy)]
struct Point {
    x: f64,
    y: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Size {
    w: f64,
    h: f64,
}

#[repr(C)]
#[derive(Clone, Copy)]
struct Rect {
    origin: Point,
    size: Size,
}

unsafe impl Encode for Point {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}

unsafe impl Encode for Size {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}

unsafe impl Encode for Rect {
    const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]);
}

pub fn set_accessory_policy() {
    unsafe {
        let app: &AnyObject = msg_send![class!(NSApplication), sharedApplication];
        let _: Bool = msg_send![app, setActivationPolicy: ACCESSORY_POLICY];
    }
}

extern "C" fn never(_this: &AnyObject, _sel: Sel) -> Bool {
    Bool::NO
}

fn non_key_class(base: &'static AnyClass) -> &'static AnyClass {
    static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
    CLASS.get_or_init(|| {
        let mut builder = ClassBuilder::new(c"HarkNonKeyWindow", base).expect("class name taken");
        unsafe {
            builder.add_method(sel!(canBecomeKeyWindow), never as extern "C" fn(_, _) -> _);
            builder.add_method(sel!(canBecomeMainWindow), never as extern "C" fn(_, _) -> _);
        }
        builder.register()
    })
}

pub fn configure_overlay(window: &impl HasWindowHandle) -> bool {
    let Ok(handle) = window.window_handle() else {
        return false;
    };
    let RawWindowHandle::AppKit(appkit) = handle.as_raw() else {
        return false;
    };
    unsafe {
        let view = &*(appkit.ns_view.as_ptr() as *const AnyObject);
        let win: Option<&AnyObject> = msg_send![view, window];
        let Some(win) = win else { return false };

        let key_class = non_key_class(win.class());
        AnyObject::set_class(win, key_class);

        let clear: &AnyObject = msg_send![class!(NSColor), clearColor];
        let _: () = msg_send![win, setOpaque: false];
        let _: () = msg_send![win, setBackgroundColor: clear];
        let _: () = msg_send![win, setHasShadow: false];
        let _: () = msg_send![win, setIgnoresMouseEvents: true];
        let _: () = msg_send![win, setHidesOnDeactivate: false];
        let _: () = msg_send![win, setLevel: STATUS_WINDOW_LEVEL];
        let _: () = msg_send![win, setCollectionBehavior: COLLECTION_BEHAVIOR];

        let screen: Option<&AnyObject> = msg_send![class!(NSScreen), mainScreen];
        if let Some(screen) = screen {
            let screen_frame: Rect = msg_send![screen, frame];
            let win_frame: Rect = msg_send![win, frame];
            let origin = Point {
                x: screen_frame.origin.x + (screen_frame.size.w - win_frame.size.w) / 2.0,
                y: screen_frame.origin.y + BOTTOM_OFFSET,
            };
            let _: () = msg_send![win, setFrameOrigin: origin];
        }

        let is_key: Bool = msg_send![win, isKeyWindow];
        if is_key.as_bool() {
            let app: &AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let _: () = msg_send![app, deactivate];
        }
        let _: () = msg_send![win, orderFrontRegardless];
    }
    true
}

pub enum FnEvent {
    Down,
    Up,
}

pub fn install_fn_tap(on_event: impl Fn(FnEvent) + 'static) -> Result<(), String> {
    unsafe {
        if !CGPreflightListenEventAccess() {
            CGRequestListenEventAccess();
        }
    }
    let held = std::cell::Cell::new(false);
    let tap = CGEventTap::new(
        CGEventTapLocation::HID,
        CGEventTapPlacement::HeadInsertEventTap,
        CGEventTapOptions::ListenOnly,
        vec![CGEventType::FlagsChanged],
        move |_proxy, _kind, event| {
            let down = event.get_flags().contains(CGEventFlags::CGEventFlagSecondaryFn);
            if down != held.get() {
                held.set(down);
                on_event(if down { FnEvent::Down } else { FnEvent::Up });
            }
            None
        },
    )
    .map_err(|()| {
        "cannot create the fn key event tap: grant Input Monitoring (and Accessibility) to this app in System Settings > Privacy & Security, then relaunch".to_string()
    })?;

    let source = tap
        .mach_port
        .create_runloop_source(0)
        .map_err(|()| "cannot create run loop source for the event tap".to_string())?;
    CFRunLoop::get_current().add_source(&source, unsafe { kCFRunLoopCommonModes });
    tap.enable();
    std::mem::forget(tap);
    Ok(())
}
