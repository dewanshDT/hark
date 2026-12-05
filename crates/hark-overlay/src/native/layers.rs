//! Thin wrappers over the handful of Core Animation calls the overlay needs.

use std::ffi::{CString, c_void};
use std::ptr;

use objc2::rc::Retained;
use objc2::runtime::{AnyObject, Bool};
use objc2::{class, msg_send};

use super::ffi::{self, CgRect};
use crate::layout::Rgba;
use crate::placement::Rect;

pub fn ns_string(s: &str) -> Retained<AnyObject> {
    let c = CString::new(s.replace('\0', "")).expect("no interior NUL");
    unsafe { msg_send![class!(NSString), stringWithUTF8String: c.as_ptr()] }
}

fn with_color<R>(c: Rgba, f: impl FnOnce(*mut c_void) -> R) -> R {
    let v = |x: u8| f64::from(x) / 255.0;
    unsafe {
        let color = ffi::CGColorCreateGenericRGB(v(c.r), v(c.g), v(c.b), v(c.a));
        let out = f(color);
        ffi::CGColorRelease(color);
        out
    }
}

/// Flips a top-left rectangle into the layer's bottom-left space of a canvas `height` tall.
pub fn cg_rect(r: Rect, height: f32) -> CgRect {
    CgRect::new(
        f64::from(r.x),
        f64::from(height - r.y - r.h),
        f64::from(r.w),
        f64::from(r.h),
    )
}

pub struct Layer {
    obj: Retained<AnyObject>,
}

impl Layer {
    pub fn plain() -> Self {
        Self {
            obj: unsafe { msg_send![class!(CALayer), layer] },
        }
    }

    pub fn text() -> Self {
        Self {
            obj: unsafe { msg_send![class!(CATextLayer), layer] },
        }
    }

    pub fn shape() -> Self {
        Self {
            obj: unsafe { msg_send![class!(CAShapeLayer), layer] },
        }
    }

    pub fn object(&self) -> &AnyObject {
        &self.obj
    }

    pub fn set_frame(&self, frame: CgRect) {
        unsafe {
            let _: () = msg_send![&*self.obj, setFrame: frame];
        }
    }

    pub fn set_scale(&self, scale: f64) {
        unsafe {
            let _: () = msg_send![&*self.obj, setContentsScale: scale];
        }
    }

    pub fn set_fill(&self, c: Rgba) {
        with_color(c, |color| unsafe {
            let _: () = msg_send![&*self.obj, setBackgroundColor: color];
        });
    }

    pub fn set_radius(&self, r: f32) {
        unsafe {
            let _: () = msg_send![&*self.obj, setCornerRadius: f64::from(r)];
        }
    }

    pub fn set_border(&self, border: Option<(f32, Rgba)>) {
        let (w, c) = border.unwrap_or((0.0, Rgba::CLEAR));
        unsafe {
            let _: () = msg_send![&*self.obj, setBorderWidth: f64::from(w)];
        }
        with_color(c, |color| unsafe {
            let _: () = msg_send![&*self.obj, setBorderColor: color];
        });
    }

    pub fn set_opacity(&self, o: f32) {
        unsafe {
            let _: () = msg_send![&*self.obj, setOpacity: o];
        }
    }

    pub fn add_sublayer(&self, child: &Layer) {
        unsafe {
            let _: () = msg_send![&*self.obj, addSublayer: &*child.obj];
        }
    }

    pub fn remove_from_superlayer(&self) {
        unsafe {
            let _: () = msg_send![&*self.obj, removeFromSuperlayer];
        }
    }

    pub fn remove_animation(&self, key: &str) {
        unsafe {
            let _: () = msg_send![&*self.obj, removeAnimationForKey: &*ns_string(key)];
        }
    }

    /// Animates opacity from `from` to `to` over `seconds`. A repeating animation swings back
    /// and forth and starts `phase_seconds` into its cycle.
    pub fn animate_opacity(
        &self,
        key: &str,
        from: f64,
        to: f64,
        seconds: f64,
        repeating: bool,
        phase_seconds: f64,
    ) {
        unsafe {
            let anim: Retained<AnyObject> = msg_send![
                class!(CABasicAnimation),
                animationWithKeyPath: &*ns_string("opacity")
            ];
            let a: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithDouble: from];
            let b: Retained<AnyObject> = msg_send![class!(NSNumber), numberWithDouble: to];
            let _: () = msg_send![&*anim, setFromValue: &*a];
            let _: () = msg_send![&*anim, setToValue: &*b];
            let _: () = msg_send![&*anim, setDuration: seconds];
            if repeating {
                let _: () = msg_send![&*anim, setRepeatCount: f32::INFINITY];
                let _: () = msg_send![&*anim, setAutoreverses: Bool::YES];
                let begin = ffi::CACurrentMediaTime() - phase_seconds;
                let _: () = msg_send![&*anim, setBeginTime: begin];
                let ease: Retained<AnyObject> = msg_send![
                    class!(CAMediaTimingFunction),
                    functionWithName: &*ns_string("easeInEaseOut")
                ];
                let _: () = msg_send![&*anim, setTimingFunction: &*ease];
            }
            let _: () = msg_send![&*self.obj, addAnimation: &*anim, forKey: &*ns_string(key)];
        }
    }

    pub fn set_text(&self, s: &str, size: f32, font: *mut c_void, color: Rgba, centered: bool) {
        let alignment = ns_string(if centered { "center" } else { "left" });
        unsafe {
            let _: () = msg_send![&*self.obj, setString: &*ns_string(s)];
            let _: () = msg_send![&*self.obj, setFontSize: f64::from(size)];
            if !font.is_null() {
                let _: () = msg_send![&*self.obj, setFont: font];
            }
            let _: () = msg_send![&*self.obj, setAlignmentMode: &*alignment];
            let _: () = msg_send![&*self.obj, setWrapped: Bool::NO];
        }
        with_color(color, |c| unsafe {
            let _: () = msg_send![&*self.obj, setForegroundColor: c];
        });
    }

    /// Draws the check mark as a rounded stroke in a `size` square, y down.
    pub fn set_check(&self, size: f32, color: Rgba) {
        let (s, flip) = (f64::from(size), |y: f64| f64::from(size) - y);
        let round = ns_string("round");
        unsafe {
            let path = ffi::CGPathCreateMutable();
            ffi::CGPathMoveToPoint(path, ptr::null(), 2.0, flip(6.5));
            ffi::CGPathAddLineToPoint(path, ptr::null(), 4.5, flip(9.0));
            ffi::CGPathAddLineToPoint(path, ptr::null(), s - 2.0, flip(3.5));
            let _: () = msg_send![&*self.obj, setPath: path];
            ffi::CGPathRelease(path);
            let _: () = msg_send![&*self.obj, setFillColor: ptr::null_mut::<c_void>()];
            let _: () = msg_send![&*self.obj, setLineWidth: 1.8f64];
            let _: () = msg_send![&*self.obj, setLineCap: &*round];
            let _: () = msg_send![&*self.obj, setLineJoin: &*round];
        }
        with_color(color, |c| unsafe {
            let _: () = msg_send![&*self.obj, setStrokeColor: c];
        });
    }
}

pub fn disable_actions<R>(f: impl FnOnce() -> R) -> R {
    unsafe {
        let _: () = msg_send![class!(CATransaction), begin];
        let _: () = msg_send![class!(CATransaction), setDisableActions: Bool::YES];
        let out = f();
        let _: () = msg_send![class!(CATransaction), commit];
        out
    }
}
