//! Window behaviour the toolkit cannot give: accessory activation policy, screen geometry and the
//! non-activating panel the native overlay lives in. macOS only; other platforms get no-ops.

use crate::placement::Screen;

#[cfg(target_os = "macos")]
pub(crate) mod mac {
    use objc2::rc::{Allocated, Retained};
    use objc2::runtime::{AnyClass, AnyObject, Bool, ClassBuilder, Sel};
    use objc2::{class, msg_send, sel};
    use std::sync::OnceLock;

    use crate::native::ffi::CgRect;
    use crate::placement::{Rect, Screen};

    #[link(name = "AppKit", kind = "framework")]
    unsafe extern "C" {}

    const ACCESSORY_POLICY: isize = 1;
    const STATUS_WINDOW_LEVEL: isize = 25;
    // canJoinAllSpaces | stationary | ignoresCycle | fullScreenAuxiliary
    const COLLECTION_BEHAVIOR: usize = 1 | (1 << 4) | (1 << 6) | (1 << 8);
    const BORDERLESS_NONACTIVATING: usize = 1 << 7;
    const BACKING_BUFFERED: usize = 2;

    pub fn set_accessory_policy() {
        unsafe {
            let app: &AnyObject = msg_send![class!(NSApplication), sharedApplication];
            let _: Bool = msg_send![app, setActivationPolicy: ACCESSORY_POLICY];
        }
    }

    extern "C" fn never(_this: &AnyObject, _sel: Sel) -> Bool {
        Bool::NO
    }

    // An NSPanel subclass carries the non-activating bit and refuses key status, so clicking a
    // button never makes Hark the active app.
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

    fn to_rect(r: CgRect, primary_height: f64) -> Rect {
        Rect {
            x: r.origin.x as f32,
            y: (primary_height - (r.origin.y + r.size.h)) as f32,
            w: r.size.w as f32,
            h: r.size.h as f32,
        }
    }

    /// Height of the primary screen, the reference for flipping y between Cocoa and top-left.
    pub fn primary_height() -> Option<f64> {
        unsafe {
            let screens: &AnyObject = msg_send![class!(NSScreen), screens];
            let first: Option<&AnyObject> = msg_send![screens, firstObject];
            let primary: CgRect = msg_send![first?, frame];
            Some(primary.size.h)
        }
    }

    pub fn screen() -> Option<Screen> {
        unsafe {
            let h = primary_height()?;
            let main: Option<&AnyObject> = msg_send![class!(NSScreen), mainScreen];
            let main = main?;
            let frame: CgRect = msg_send![main, frame];
            let visible: CgRect = msg_send![main, visibleFrame];
            Some(Screen {
                frame: to_rect(frame, h),
                visible: to_rect(visible, h),
            })
        }
    }

    /// A clear, shadowless, borderless panel at `frame` (Cocoa coordinates) that floats over
    /// every Space without taking focus. Not shown yet.
    pub fn new_panel(frame: CgRect, interactive: bool) -> Retained<AnyObject> {
        unsafe {
            let alloc: Allocated<AnyObject> = msg_send![panel_class(), alloc];
            let win: Retained<AnyObject> = msg_send![
                alloc,
                initWithContentRect: frame,
                styleMask: BORDERLESS_NONACTIVATING,
                backing: BACKING_BUFFERED,
                defer: Bool::NO
            ];
            let clear: &AnyObject = msg_send![class!(NSColor), clearColor];
            let _: () = msg_send![&*win, setReleasedWhenClosed: Bool::NO];
            let _: () = msg_send![&*win, setBecomesKeyOnlyIfNeeded: Bool::YES];
            let _: () = msg_send![&*win, setOpaque: Bool::NO];
            let _: () = msg_send![&*win, setBackgroundColor: clear];
            let _: () = msg_send![&*win, setHasShadow: Bool::NO];
            let _: () = msg_send![&*win, setHidesOnDeactivate: Bool::NO];
            let _: () = msg_send![&*win, setLevel: STATUS_WINDOW_LEVEL];
            let _: () = msg_send![&*win, setCollectionBehavior: COLLECTION_BEHAVIOR];
            let _: () = msg_send![&*win, setAcceptsMouseMovedEvents: Bool::YES];
            set_interactive(&win, interactive);
            win
        }
    }

    pub fn set_interactive(win: &AnyObject, interactive: bool) {
        unsafe {
            let _: () = msg_send![win, setIgnoresMouseEvents: Bool::new(!interactive)];
        }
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
    #[cfg(all(windows, feature = "soft"))]
    return crate::winlayer::screen();
    #[cfg(not(any(target_os = "macos", all(windows, feature = "soft"))))]
    None
}
