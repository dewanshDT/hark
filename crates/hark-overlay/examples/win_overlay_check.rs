//! Windows CI check: draws a caption over a bright test window, screenshots the desktop and checks
//! that the overlay is per-pixel transparent. Usage: `win_overlay_check <out.png>`.

#[cfg(all(windows, feature = "soft"))]
mod imp {
    use std::time::Duration;

    use hark_config::Captions;
    use hark_overlay::layout::layout;
    use hark_overlay::model;
    use hark_overlay::soft::State;
    use hark_overlay::text::InterMeasure;
    use hark_overlay::view::{Caption, View};
    use hark_overlay::winlayer::{Layer, draw};
    use windows::Win32::Foundation::{COLORREF, HWND};
    use windows::Win32::Graphics::Gdi::{
        BI_RGB, BITMAPINFO, BITMAPINFOHEADER, BitBlt, CreateCompatibleBitmap, CreateCompatibleDC,
        CreateSolidBrush, DIB_RGB_COLORS, DeleteDC, DeleteObject, GetDC, GetDIBits, ReleaseDC,
        SRCCOPY, SelectObject,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetForegroundWindow, GetSystemMetrics,
        MSG, PM_REMOVE, PeekMessageW, RegisterClassW, SM_CXSCREEN, SM_CYSCREEN, SW_SHOW,
        SetForegroundWindow, ShowWindow, TranslateMessage, WINDOW_EX_STYLE, WNDCLASSW,
        WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
    };
    use windows::core::w;

    unsafe extern "system" fn proc(
        h: HWND,
        m: u32,
        w: windows::Win32::Foundation::WPARAM,
        l: windows::Win32::Foundation::LPARAM,
    ) -> windows::Win32::Foundation::LRESULT {
        unsafe { DefWindowProcW(h, m, w, l) }
    }

    fn pump(ms: u64) {
        let end = std::time::Instant::now() + Duration::from_millis(ms);
        let mut m = MSG::default();
        while std::time::Instant::now() < end {
            // SAFETY: standard non-blocking message pump on this thread.
            unsafe {
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn capture(w: i32, h: i32) -> Vec<u8> {
        // SAFETY: screen DC to DIB copy into a buffer sized w*h*4.
        unsafe {
            let screen = GetDC(None);
            let mem = CreateCompatibleDC(Some(screen));
            let bmp = CreateCompatibleBitmap(screen, w, h);
            let old = SelectObject(mem, bmp.into());
            let _ = BitBlt(mem, 0, 0, w, h, Some(screen), 0, 0, SRCCOPY);
            let mut info = BITMAPINFO {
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
            let mut buf = vec![0u8; (w * h * 4) as usize];
            GetDIBits(
                mem,
                bmp,
                0,
                h as u32,
                Some(buf.as_mut_ptr().cast()),
                &mut info,
                DIB_RGB_COLORS,
            );
            SelectObject(mem, old);
            let _ = DeleteObject(bmp.into());
            let _ = DeleteDC(mem);
            ReleaseDC(None, screen);
            buf
        }
    }

    pub fn run() {
        let out = std::env::args()
            .nth(1)
            .unwrap_or_else(|| "win-overlay.png".into());
        // SAFETY: creates a full-screen bright orange backdrop window.
        let (sw, sh, _backdrop) = unsafe {
            let hi = GetModuleHandleW(None).unwrap();
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: hi.into(),
                lpszClassName: w!("HarkBackdrop"),
                hbrBackground: CreateSolidBrush(COLORREF(0x0000_80FF)),
                ..Default::default()
            };
            RegisterClassW(&wc);
            let (sw, sh) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let b = CreateWindowExW(
                WINDOW_EX_STYLE(WS_EX_TOPMOST.0),
                w!("HarkBackdrop"),
                w!("backdrop"),
                WS_POPUP | WS_VISIBLE,
                0,
                0,
                sw,
                sh,
                None,
                None,
                Some(hi.into()),
                None,
            )
            .unwrap();
            let _ = ShowWindow(b, SW_SHOW);
            let _ = SetForegroundWindow(b);
            (sw, sh, b)
        };
        pump(500);
        let fg_before: HWND = unsafe { GetForegroundWindow() };

        let cfg = Captions {
            position: hark_config::CaptionPosition::Bottom,
            corner: hark_config::CaptionCorner::Right,
            align: hark_config::CaptionAlign::Center,
            size: 28,
            lines: 2,
            background: 0.8,
            line_gap: 0,
            text_color: "#FFFFFF".into(),
            background_color: "#080808".into(),
        };
        let view = View::Listening {
            elapsed: Duration::from_secs(3),
            warming: false,
            toggle: false,
            levels: [12, 35, 70, 100, 55],
            shortcut: "right ctrl".into(),
            app: Some("Notepad".into()),
            caption: Caption {
                text: "Hark on Windows: layered window, per-pixel alpha".into(),
                stable_words: 5,
            },
        };
        let vm = model::build(&view, &cfg, false, &InterMeasure);
        let plan = layout(&vm, &cfg, &InterMeasure);
        let (ox, oy) = (200, 300);
        let mut layer = Layer::new().expect("overlay window");
        let state = State {
            scale: 1.0,
            ..State::default()
        };
        assert!(
            draw(&mut layer, &plan, (ox as f32, oy as f32), &state),
            "UpdateLayeredWindow"
        );
        pump(700);
        let fg_after = unsafe { GetForegroundWindow() };

        let px = capture(sw, sh);
        let at = |x: i32, y: i32| {
            let i = ((y * sw + x) * 4) as usize;
            [px[i + 2], px[i + 1], px[i]]
        };
        let (pw, ph) = (plan.width as i32, plan.height as i32);
        let outside = at(ox - 10, oy - 10);
        let corner = at(ox, oy);
        let inside = at(ox + 6, oy + ph / 2);
        println!("screen {sw}x{sh}, overlay {pw}x{ph}");
        println!("outside {outside:?} corner {corner:?} band {inside:?}");
        println!("foreground unchanged: {}", fg_before == fg_after);

        let mut rgba = Vec::with_capacity(px.len());
        for c in px.chunks(4) {
            rgba.extend_from_slice(&[c[2], c[1], c[0], 255]);
        }
        let file = std::fs::File::create(&out).unwrap();
        let mut enc = png::Encoder::new(std::io::BufWriter::new(file), sw as u32, sh as u32);
        enc.set_color(png::ColorType::Rgba);
        enc.set_depth(png::BitDepth::Eight);
        enc.write_header().unwrap().write_image_data(&rgba).unwrap();

        let orange = |p: [u8; 3]| p[0] > 200 && p[1] > 90 && p[1] < 170 && p[2] < 40;
        assert!(orange(outside), "backdrop not orange: {outside:?}");
        assert!(
            orange(corner),
            "rounded corner is not transparent: {corner:?}"
        );
        assert!(
            !orange(inside) && inside[0] < 120,
            "band not drawn dark: {inside:?}"
        );
        assert!(
            inside[0] > 0 || inside[1] > 0,
            "band is fully opaque black, alpha lost: {inside:?}"
        );
        assert_eq!(fg_before, fg_after, "overlay stole focus");
        drop(layer);
        println!("overlay check OK");
    }
}

fn main() {
    #[cfg(all(windows, feature = "soft"))]
    imp::run();
    #[cfg(not(all(windows, feature = "soft")))]
    eprintln!("Windows only; build with --features soft");
}
