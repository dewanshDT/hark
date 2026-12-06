//! The Windows overlay: one layered window (`WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOOLWINDOW |
//! WS_EX_NOACTIVATE`, topmost) whose pixels come from [`crate::soft`] through `UpdateLayeredWindow`
//! with premultiplied BGRA, so every pixel carries its own alpha.

use std::cell::Cell;
use std::ffi::c_void;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::{COLORREF, HWND, LPARAM, LRESULT, POINT, RECT, SIZE, WPARAM};
use windows::Win32::Graphics::Gdi::{
    AC_SRC_ALPHA, AC_SRC_OVER, BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BLENDFUNCTION,
    CreateCompatibleDC, CreateDIBSection, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC,
    GetMonitorInfoW, HMONITOR, MONITOR_DEFAULTTOPRIMARY, MONITORINFO, MonitorFromWindow, ReleaseDC,
    SelectObject,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::HiDpi::{
    DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, GetDpiForMonitor, MDT_EFFECTIVE_DPI,
    SetProcessDpiAwarenessContext,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{TME_LEAVE, TRACKMOUSEEVENT, TrackMouseEvent};

const WM_MOUSELEAVE: u32 = 0x02A3;
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, GWL_EXSTYLE, GetForegroundWindow,
    GetWindowLongPtrW, HWND_TOPMOST, IDC_ARROW, LoadCursorW, MA_NOACTIVATE, RegisterClassW,
    SW_SHOWNOACTIVATE, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SetWindowLongPtrW, SetWindowPos,
    ShowWindow, ULW_ALPHA, UpdateLayeredWindow, WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEACTIVATE,
    WM_MOUSEMOVE, WNDCLASSW, WS_EX_LAYERED, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_POPUP,
};
use windows::core::w;

use crate::layout::Plan;
use crate::placement::{self, Rect, Screen};
use crate::soft::{self, Raster, State};
use crate::surface::{Draw, Pointer, Surface};

fn init_dpi() {
    static ONCE: OnceLock<()> = OnceLock::new();
    ONCE.get_or_init(|| {
        // SAFETY: process-wide DPI mode; fails harmlessly when a manifest already set it.
        let _ =
            unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    });
}

/// One display: its device-pixel rectangles and device pixels per layout point.
#[derive(Clone, Copy)]
struct Monitor {
    scale: f32,
    frame: RECT,
    work: RECT,
}

/// The monitor that holds the focused window, so captions appear where the user is looking.
fn focused_monitor() -> Option<Monitor> {
    init_dpi();
    // SAFETY: plain queries on the foreground window's monitor into locals.
    unsafe {
        let hmon: HMONITOR = MonitorFromWindow(GetForegroundWindow(), MONITOR_DEFAULTTOPRIMARY);
        let mut info = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if !GetMonitorInfoW(hmon, &mut info).as_bool() {
            return None;
        }
        let (mut dx, mut dy) = (96u32, 96u32);
        let _ = GetDpiForMonitor(hmon, MDT_EFFECTIVE_DPI, &mut dx, &mut dy);
        Some(Monitor {
            scale: if dx > 0 { dx as f32 / 96.0 } else { 1.0 },
            frame: info.rcMonitor,
            work: info.rcWork,
        })
    }
}

fn points(r: RECT, scale: f32) -> Rect {
    Rect {
        x: r.left as f32 / scale,
        y: r.top as f32 / scale,
        w: (r.right - r.left) as f32 / scale,
        h: (r.bottom - r.top) as f32 / scale,
    }
}

impl Monitor {
    fn screen(self) -> Screen {
        Screen {
            frame: points(self.frame, self.scale),
            visible: points(self.work, self.scale),
        }
    }
}

/// The screen with the focused window, and its work area, in layout points.
pub fn screen() -> Option<Screen> {
    focused_monitor().map(Monitor::screen)
}

thread_local! {
    static POINTS_PER_PIXEL: Cell<f32> = const { Cell::new(1.0) };
}

fn lparam_point(lp: LPARAM) -> (f32, f32) {
    let k = POINTS_PER_PIXEL.with(Cell::get);
    let x = (lp.0 & 0xFFFF) as u16 as i16;
    let y = ((lp.0 >> 16) & 0xFFFF) as u16 as i16;
    (f32::from(x) * k, f32::from(y) * k)
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_MOUSEACTIVATE => return LRESULT(MA_NOACTIVATE as isize),
        WM_MOUSEMOVE => {
            let mut track = TRACKMOUSEEVENT {
                cbSize: size_of::<TRACKMOUSEEVENT>() as u32,
                dwFlags: TME_LEAVE,
                hwndTrack: hwnd,
                dwHoverTime: 0,
            };
            // SAFETY: asks for one WM_MOUSELEAVE for our own window.
            let _ = unsafe { TrackMouseEvent(&mut track) };
            let (x, y) = lparam_point(lp);
            crate::overlay::pointer(Pointer::Move, x, y);
            return LRESULT(0);
        }
        WM_MOUSELEAVE => {
            crate::overlay::pointer(Pointer::Exit, -1.0, -1.0);
            return LRESULT(0);
        }
        WM_LBUTTONDOWN => {
            let (x, y) = lparam_point(lp);
            crate::overlay::pointer(Pointer::Down, x, y);
            return LRESULT(0);
        }
        WM_LBUTTONUP => {
            let (x, y) = lparam_point(lp);
            crate::overlay::pointer(Pointer::Up, x, y);
            return LRESULT(0);
        }
        _ => {}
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
                hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(),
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
    let Some(raster) = soft::render(
        plan,
        &State {
            opacity: 1.0,
            ..*state
        },
    ) else {
        return false;
    };
    layer.set_click_through(!plan.interactive());
    let (x, y) = (
        (pos.0 * state.scale).round() as i32,
        (pos.1 * state.scale).round() as i32,
    );
    layer.present(&raster, x, y, (state.opacity.clamp(0.0, 1.0) * 255.0) as u8)
}

const FADE_OUT: Duration = Duration::from_millis(300);

/// The overlay's [`Surface`] on Windows.
#[derive(Default)]
pub struct WinSurface {
    layer: Option<Layer>,
    started: Option<Instant>,
    monitor: Option<Monitor>,
    plan: Plan,
    pos: (f32, f32),
    hovered: Option<usize>,
    down: Option<usize>,
    fade_from: Option<Instant>,
}

impl WinSurface {
    fn opacity(&self) -> f32 {
        self.fade_from.map_or(1.0, |t| {
            1.0 - (t.elapsed().as_secs_f32() / FADE_OUT.as_secs_f32()).clamp(0.0, 1.0)
        })
    }

    fn paint(&mut self, alpha: &dyn Fn(usize) -> f32) -> bool {
        let Some(monitor) = self.monitor else {
            return false;
        };
        let opacity = self.opacity();
        let Some(layer) = self.layer.as_mut() else {
            return false;
        };
        let state = State {
            scale: monitor.scale,
            time: self.started.map_or(0.0, |t| t.elapsed().as_secs_f32()),
            word_alpha: alpha,
            hovered: self.hovered,
            opacity,
        };
        draw(layer, &self.plan, self.pos, &state)
    }
}

impl Surface for WinSurface {
    fn present(&mut self, d: &Draw<'_>) -> bool {
        if self.layer.is_none() {
            let Some(monitor) = focused_monitor() else {
                return false;
            };
            self.layer = Layer::new();
            self.started = Some(Instant::now());
            self.monitor = Some(monitor);
            self.hovered = None;
            self.down = None;
        }
        let Some(monitor) = self.monitor else {
            return false;
        };
        POINTS_PER_PIXEL.with(|k| k.set(1.0 / monitor.scale));
        let size = (d.plan.width, d.plan.height);
        self.pos = placement::position(monitor.screen(), size, d.cfg);
        self.plan = d.plan.clone();
        if self.hovered.is_some_and(|h| h >= self.plan.hits.len()) {
            self.hovered = None;
        }
        self.paint(d.alpha)
    }

    fn set_fading(&mut self, fading: bool) {
        match (fading, self.fade_from) {
            (true, None) => self.fade_from = Some(Instant::now()),
            (false, Some(_)) => self.fade_from = None,
            _ => {}
        }
    }

    fn is_fading(&self) -> bool {
        self.fade_from.is_some_and(|t| t.elapsed() < FADE_OUT)
    }

    fn animates_pulses(&self) -> bool {
        true
    }

    fn pointer(&mut self, event: Pointer, x: f32, y: f32) -> Option<usize> {
        self.layer.as_ref()?;
        let over = self.plan.hit_at(x, y);
        let hover = match event {
            Pointer::Move => over,
            Pointer::Exit => None,
            Pointer::Down => {
                self.down = over;
                self.hovered
            }
            Pointer::Up => {
                let pressed = self.down.take();
                if pressed.is_some() && pressed == over {
                    return pressed;
                }
                self.hovered
            }
        };
        if hover != self.hovered {
            self.hovered = hover;
            self.paint(&|_| 1.0);
        }
        None
    }

    fn dismiss(&mut self) -> Option<Box<dyn FnOnce()>> {
        self.fade_from = None;
        self.hovered = None;
        self.down = None;
        self.monitor = None;
        crate::fallback::release();
        let layer = self.layer.take()?;
        Some(Box::new(move || drop(layer)))
    }
}
