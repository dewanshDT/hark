//! Window behaviour the toolkit cannot give: non-activating, never key, all Spaces, status level,
//! click-through unless there are buttons. macOS only; other platforms get no-ops.

use crate::placement::Screen;

#[cfg(target_os = "macos")]
mod mac {
    use std::sync::OnceLock;

    use objc2::encode::{Encode, Encoding};
    use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
    use objc2::{class, msg_send, sel};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};

    use crate::placement::{Rect, Screen};

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}

    const ACCESSORY_POLICY: isize = 1;
    const STATUS_WINDOW_LEVEL: isize = 25;
    // canJoinAllSpaces | stationary | ignoresCycle | fullScreenAuxiliary
    const COLLECTION_BEHAVIOR: usize = 1 | (1 << 4) | (1 << 6) | (1 << 8);
    const NONACTIVATING_PANEL: usize = 1 << 7;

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
    struct NsRect {
        origin: Point,
        size: Size,
    }

    unsafe impl Encode for Point {
        const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
    }

    unsafe impl Encode for Size {
        const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
    }

    unsafe impl Encode for NsRect {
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

    // An NSPanel subclass lets the window carry the non-activating bit, so clicking a button does
    // not make Hark the active app. winit's window class has no instance variables to lose.
    fn panel_class() -> &'static AnyClass {
        static CLASS: OnceLock<&'static AnyClass> = OnceLock::new();
        CLASS.get_or_init(|| {
            let mut builder =
                ClassBuilder::new(c"HarkOverlayPanel", class!(NSPanel)).expect("class name taken");
            unsafe {
                builder.add_method(sel!(canBecomeKeyWindow), never as extern "C" fn(_, _) -> _);
                builder.add_method(sel!(canBecomeMainWindow), never as extern "C" fn(_, _) -> _);
            }
            builder.register()
        })
    }

    fn to_rect(r: NsRect, primary_height: f64) -> Rect {
        Rect {
            x: r.origin.x as f32,
            y: (primary_height - (r.origin.y + r.size.h)) as f32,
            w: r.size.w as f32,
            h: r.size.h as f32,
        }
    }

    pub fn screen() -> Option<Screen> {
        unsafe {
            let screens: &AnyObject = msg_send![class!(NSScreen), screens];
            let first: Option<&AnyObject> = msg_send![screens, firstObject];
            let primary: NsRect = msg_send![first?, frame];
            let main: Option<&AnyObject> = msg_send![class!(NSScreen), mainScreen];
            let main = main?;
            let frame: NsRect = msg_send![main, frame];
            let visible: NsRect = msg_send![main, visibleFrame];
            let h = primary.size.h;
            Some(Screen {
                frame: to_rect(frame, h),
                visible: to_rect(visible, h),
            })
        }
    }

    pub fn configure(window: &impl HasWindowHandle, interactive: bool) -> bool {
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

            let panel = panel_class();
            if !std::ptr::eq(win.class(), panel) {
                AnyObject::set_class(win, panel);
                let mask: usize = msg_send![win, styleMask];
                let _: () = msg_send![win, setStyleMask: mask | NONACTIVATING_PANEL];
                let _: () = msg_send![win, setBecomesKeyOnlyIfNeeded: Bool::YES];
            }

            let clear: &AnyObject = msg_send![class!(NSColor), clearColor];
            let _: () = msg_send![win, setOpaque: false];
            let _: () = msg_send![win, setBackgroundColor: clear];
            let _: () = msg_send![win, setHasShadow: false];
            let _: () = msg_send![win, setIgnoresMouseEvents: Bool::new(!interactive)];
            let _: () = msg_send![win, setHidesOnDeactivate: false];
            let _: () = msg_send![win, setLevel: STATUS_WINDOW_LEVEL];
            let _: () = msg_send![win, setCollectionBehavior: COLLECTION_BEHAVIOR];

            let is_key: Bool = msg_send![win, isKeyWindow];
            if is_key.as_bool() {
                let app: &AnyObject = msg_send![class!(NSApplication), sharedApplication];
                let _: () = msg_send![app, deactivate];
            }
            let _: () = msg_send![win, orderFrontRegardless];
        }
        true
    }
}

/// Hide the Dock icon and menu bar of this process (macOS). The agent normally does this itself;
/// the demo needs it.
pub fn set_accessory_policy() {
    #[cfg(target_os = "macos")]
    mac::set_accessory_policy();
}

/// The screen to place the overlay on, when the platform can tell.
pub fn screen() -> Option<Screen> {
    #[cfg(target_os = "macos")]
    return mac::screen();
    #[cfg(not(target_os = "macos"))]
    None
}

/// Apply the overlay window behaviour. Returns false when the native window was not reachable.
pub fn configure(window: &slint::Window, interactive: bool) -> bool {
    #[cfg(target_os = "macos")]
    {
        return mac::configure(&window.window_handle(), interactive);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let _ = (window, interactive);
        false
    }
}
