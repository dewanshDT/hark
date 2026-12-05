//! C entry points of CoreGraphics and QuartzCore, and the geometry types they share with AppKit.

use std::ffi::c_void;

use objc2::encode::{Encode, Encoding};

#[link(name = "CoreGraphics", kind = "framework")]
unsafe extern "C" {}

#[link(name = "QuartzCore", kind = "framework")]
unsafe extern "C" {}

#[link(name = "Foundation", kind = "framework")]
unsafe extern "C" {}

unsafe extern "C" {
    pub fn CGColorCreateGenericRGB(r: f64, g: f64, b: f64, a: f64) -> *mut c_void;
    pub fn CGColorRelease(color: *mut c_void);
    pub fn CGDataProviderCreateWithData(
        info: *mut c_void,
        data: *const c_void,
        size: usize,
        release: *const c_void,
    ) -> *mut c_void;
    pub fn CGDataProviderRelease(provider: *mut c_void);
    pub fn CGFontCreateWithDataProvider(provider: *mut c_void) -> *mut c_void;
    pub fn CGPathCreateMutable() -> *mut c_void;
    pub fn CGPathMoveToPoint(path: *mut c_void, m: *const c_void, x: f64, y: f64);
    pub fn CGPathAddLineToPoint(path: *mut c_void, m: *const c_void, x: f64, y: f64);
    pub fn CGPathRelease(path: *mut c_void);
    pub fn CGColorSpaceCreateDeviceRGB() -> *mut c_void;
    pub fn CGColorSpaceRelease(space: *mut c_void);
    pub fn CGBitmapContextCreate(
        data: *mut c_void,
        width: usize,
        height: usize,
        bits_per_component: usize,
        bytes_per_row: usize,
        space: *mut c_void,
        bitmap_info: u32,
    ) -> *mut c_void;
    pub fn CGContextScaleCTM(ctx: *mut c_void, sx: f64, sy: f64);
    pub fn CGContextRelease(ctx: *mut c_void);
    pub fn CACurrentMediaTime() -> f64;
}

/// `CGPoint`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

/// `CGSize`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct Size {
    pub w: f64,
    pub h: f64,
}

/// `CGRect`.
#[repr(C)]
#[derive(Clone, Copy, Debug)]
pub struct CgRect {
    pub origin: Point,
    pub size: Size,
}

unsafe impl Encode for Point {
    const ENCODING: Encoding = Encoding::Struct("CGPoint", &[f64::ENCODING, f64::ENCODING]);
}

unsafe impl Encode for Size {
    const ENCODING: Encoding = Encoding::Struct("CGSize", &[f64::ENCODING, f64::ENCODING]);
}

unsafe impl Encode for CgRect {
    const ENCODING: Encoding = Encoding::Struct("CGRect", &[Point::ENCODING, Size::ENCODING]);
}

impl CgRect {
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        Self {
            origin: Point { x, y },
            size: Size { w, h },
        }
    }
}
