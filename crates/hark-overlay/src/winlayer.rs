//! The Windows overlay: one layered window (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW |
//! WS_EX_NOACTIVATE`, topmost) whose pixels come from [`crate::soft`] through `UpdateLayeredWindow`
//! with premultiplied BGRA, so every pixel carries its own alpha.

use std::ffi::c_void;
use std::sync::OnceLock;
use std::time::Instant;

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, ReleaseDC,
    SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, GetSystemMetrics,
    GetWindowLongPtrW, HWND_TOPMOST, MA_NOACTIVATE, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN,
    SPI_GETWORKAREA, SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    SystemParametersInfoW, ULW_ALPHA, UpdateLayeredWindow, WM_MOUSEACTIVATE, WNDCLASSW,
    WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

use crate::layout::Plan;
use crate::placement::{self, Rect, Screen};
use crate::soft::{self, Raster, State};
use crate::surface::{Draw, Surface};

fn dpi_scale() -> f32 {
    static SCALE: OnceLock<f32> = OnceLock::new();
    *SCALE.get_or_init(|| {
        // SAFETY: process-wide DPI mode; fails harmlessly when a manifest already set it.
        unsafe {
            let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
            let dc = GetDC(None);
            let dpi = windows::Win32::Graphics::Gdi::GetDeviceCaps(
                Some(dc),
                windows::Win32::Graphics::Gdi::LOGPIXELSX,
            );
            ReleaseDC(None, dc);
            if dpi > 0 { dpi as f32 / 96.0 } else { 1.0 }
        }
    })
}

/// The primary screen and its work area in layout points.
pub fn screen() -> Option<Screen> {
    let s = dpi_scale();
    // SAFETY: plain metric queries into a local RECT.
    unsafe {
        let frame = Rect {
            x: 0.0,
            y: 0.0,
            w: GetSystemMetrics(SM_CXSCREEN) as f32 / s,
            h: GetSystemMetrics(SM_CYSCREEN) as f32 / s,
        };
        let mut work = RECT::default();
        SystemParametersInfoW(
            SPI_GETWORKAREA,
            0,
            Some((&raw mut work).cast::<c_void>()),
            SYSTEM_PARAMETERS_INFO_UPDATE_FLAGS(0),
        )
        .ok()?;
        Some(Screen {
            frame,
            visible: Rect {
                x: work.left as f32 / s,
                y: work.top as f32 / s,
                w: (work.right - work.left) as f32 / s,
                h: (work.bottom - work.top) as f32 / s,
            },
        })
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if msg == WM_MOUSEACTIVATE {
        return LRESULT(MA_NOACTIVATE as isize);
    }
    // SAFETY: default handling for everything else.
    unsafe { DefWindowProcW(hwnd, msg, wp, lp) }
}

fn register() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        // SAFETY: registers a window class once for the process.
        unsafe {
            let wc = WNDCLASSW {
                lpfnWndProc: Some(wndproc),
                hInstance: GetModuleHandleW(None).unwrap_or_default().into(),
                lpszClassName: w!("HarkOverlay"),
                ..Default::default()
            };
            RegisterClassW(&wc);
        }
    });
}

/// The layered window.
pub struct Layer {
    hwnd: HWND,
    shown: bool,
    click_through: bool,
}

impl Layer {
    /// Creates the window, hidden.
    pub fn new() -> Option<Self> {
        register();
        // SAFETY: creates a top-level popup that never takes focus.
        let hwnd = unsafe {
            CreateWindowExW(
                WS_EX_LAYERED
                    | WS_EX_TRANSPARENT
                    | WS_EX_TOOLWINDOW
                    | WS_EX_NOACTIVATE
                    | WS_EX_TOPMOST,
                w!("HarkOverlay"),
                w!("Hark"),
                WS_POPUP,
                0,
                0,
                1,
                1,
                None,
                None,
                GetModuleHandleW(None).ok().map(Into::into),
                None,
            )
            .ok()?
        };
        Some(Self {
            hwnd,
            shown: false,
            click_through: true,
        })
    }

    /// The window handle, for tests.
    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    /// Whether clicks fall through to the window below.
    pub fn set_click_through(&mut self, on: bool) {
        if on == self.click_through {
            return;
        }
        self.click_through = on;
        // SAFETY: toggles one extended style bit on our own window.
        unsafe {
            let ex = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            let bit = WS_EX_TRANSPARENT.0 as isize;
            SetWindowLongPtrW(
                self.hwnd,
                GWL_EXSTYLE,
                if on { ex | bit } else { ex & !bit },
            );
        }
    }

    /// Replaces the window's pixels and puts it at `(x, y)` in device pixels.
    pub fn present(&mut self, raster: &Raster, x: i32, y: i32, opacity: u8) -> bool {
        let (w, h) = (raster.width as i32, raster.height as i32);
        let bgra = raster.to_bgra();
        // SAFETY: a DIB section is filled from `bgra` and handed to UpdateLayeredWindow, then freed.
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let info = BITMAPINFO {
                bmiHeader: BITMAPINFOHEADER {
                    biSize: size_of::<BITMAPINFOHEADER>() as u32,
                    biWidth: w,
                    biHeight: -h,
                    biPlanes: 1,
                    biBitCount: 32,
                    biCompression: BI_RGB.0,
                    ..Default::default()
                },
                ..Default::default()
            };
            let mut bits: *mut c_void = std::ptr::null_mut();
            let Ok(bmp) = CreateDIBSection(Some(mem), &info, DIB_RGB_COLORS, &mut bits, None, 0)
            else {
                let _ = DeleteDC(mem);
                ReleaseDC(None, screen);
                return false;
            };
            std::ptr::copy_nonoverlapping(bgra.as_ptr(), bits.cast::<u8>(), bgra.len());
            let old = SelectObject(mem, bmp.into());
            let blend = BLENDFUNCTION {
                BlendOp: AC_SRC_OVER as u8,
                BlendFlags: 0,
                SourceConstantAlpha: opacity,
                AlphaFormat: AC_SRC_ALPHA as u8,
            };
            let ok = UpdateLayeredWindow(
                self.hwnd,
                Some(screen),
                Some(&POINT { x, y }),
                Some(&SIZE { cx: w, cy: h }),
                Some(mem),
                Some(&POINT { x: 0, y: 0 }),
                COLORREF(0),
                Some(&blend),
                ULW_ALPHA,
            )
            .is_ok();
            SelectObject(mem, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            if ok && !self.shown {
                let _ = ShowWindow(self.hwnd, SW_SHOWNOACTIVATE);
                let _ = SetWindowPos(
                    self.hwnd,
                    Some(HWND_TOPMOST),
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
                );
                self.shown = true;
            }
            ok
        }
    }
}

impl Drop for Layer {
    fn drop(&mut self) {
        // SAFETY: destroys the window this struct created, on the thread that made it.
        let _ = unsafe { DestroyWindow(self.hwnd) };
    }
}

/// Draws `plan` for the overlay state machine.
pub fn draw(layer: &mut Layer, plan: &Plan, pos: (f32, f32), state: &State<'_>) -> bool {
    let Some(raster) = soft::render(plan, state) else {
        return false;
    };
    layer.set_click_through(!plan.interactive());
    let (x, y) = (
        (pos.0 * state.scale).round() as i32,
        (pos.1 * state.scale).round() as i32,
    );
    layer.present(&raster, x, y, (state.opacity.clamp(0.0, 1.0) * 255.0) as u8)
}

/// The overlay's [`Surface`] on Windows.
#[derive(Default)]
pub struct WinSurface {
    layer: Option<Layer>,
    started: Option<Instant>,
}

impl Surface for WinSurface {
    fn present(&mut self, d: &Draw<'_>) -> bool {
        let scale = dpi_scale();
        let size = (d.plan.width, d.plan.height);
        let pos = screen().map_or((0.0, 0.0), |s| placement::position(s, size, d.cfg));
        if self.layer.is_none() {
            self.layer = Layer::new();
            self.started = Some(Instant::now());
        }
        let Some(layer) = self.layer.as_mut() else {
            return false;
        };
        let time = self.started.map_or(0.0, |t| t.elapsed().as_secs_f32());
        let state = State {
            scale,
            time,
            word_alpha: d.alpha,
            hovered: None,
            opacity: 1.0,
        };
        draw(layer, d.plan, pos, &state)
    }

    fn set_fading(&mut self, _: bool) {}

    fn dismiss(&mut self) -> Option<Box<dyn FnOnce()>> {
        let layer = self.layer.take()?;
        Some(Box::new(move || drop(layer)))
    }
}
