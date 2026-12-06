//! Real-window tests: need an interactive desktop session (GitHub's windows runners have one).

use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::sync::mpsc::{RecvTimeoutError, channel};
use std::time::Duration;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::AttachThreadInput;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_EXTENDEDKEY,
    KEYEVENTF_KEYUP, SendInput, SetFocus, VIRTUAL_KEY, VK_ESCAPE, VK_MENU, VK_RCONTROL,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, ES_AUTOHSCROLL,
    ES_AUTOVSCROLL, ES_MULTILINE, GetForegroundWindow, GetMessageW, GetWindowTextLengthW,
    GetWindowTextW, GetWindowThreadProcessId, MSG, PostMessageW, RegisterClassW, SW_SHOW,
    SetForegroundWindow, ShowWindow, TranslateMessage, WM_CLOSE, WM_QUIT, WNDCLASSW, WS_CHILD,
    WS_EX_TOPMOST, WS_OVERLAPPEDWINDOW, WS_VISIBLE, WS_VSCROLL,
};
use windows::core::w;

use crate::{InsertMethod, InsertOutcome, KeyEvent, Shortcut};

/// Runs on the window's own thread: focus is per input queue, so SetFocus must come from it.
fn take_focus(top: HWND, edit: HWND) {
    let tap = |vk: VIRTUAL_KEY| {
        let ev = |up: bool| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: if up {
                        KEYEVENTF_KEYUP
                    } else {
                        KEYBD_EVENT_FLAGS(0)
                    },
                    dwExtraInfo: super::input::SYNTHETIC_MARK,
                    ..Default::default()
                },
            },
        };
        unsafe { SendInput(&[ev(false), ev(true)], size_of::<INPUT>() as i32) };
    };
    unsafe {
        for attempt in 0..10 {
            let me = windows::Win32::System::Threading::GetCurrentThreadId();
            let fg_thread = GetWindowThreadProcessId(GetForegroundWindow(), None);
            let _ = AttachThreadInput(fg_thread, me, true);
            let _ = SetForegroundWindow(top);
            let _ = SetFocus(Some(edit));
            let _ = AttachThreadInput(fg_thread, me, false);
            if GetForegroundWindow() == top {
                break;
            }
            if attempt >= 2 {
                tap(VK_MENU);
                tap(VK_ESCAPE);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }
    std::thread::sleep(Duration::from_millis(200));
}

unsafe extern "system" fn proc(
    h: HWND,
    m: u32,
    w: WPARAM,
    l: LPARAM,
) -> windows::Win32::Foundation::LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

struct Window {
    edit: HWND,
    top: HWND,
    thread: u32,
    pump: Option<std::thread::JoinHandle<()>>,
}

fn serial() -> std::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    LOCK.lock().unwrap_or_else(|e| e.into_inner())
}

fn raw(hwnd: HWND) -> isize {
    hwnd.0 as isize
}

fn hwnd(v: isize) -> HWND {
    HWND(v as *mut _)
}

impl Window {
    fn open() -> Window {
        let (tx, rx) = channel();
        let pump = std::thread::spawn(move || unsafe {
            let hi = GetModuleHandleW(None).unwrap();
            let class = w!("HarkTestWindow");
            let wc = WNDCLASSW {
                lpfnWndProc: Some(proc),
                hInstance: hi.into(),
                lpszClassName: class,
                ..Default::default()
            };
            RegisterClassW(&wc);
            let top = CreateWindowExW(
                WS_EX_TOPMOST,
                class,
                w!("Hark test"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                100,
                100,
                600,
                300,
                None,
                None,
                Some(hi.into()),
                None,
            )
            .unwrap();
            let edit = CreateWindowExW(
                Default::default(),
                w!("EDIT"),
                w!(""),
                WS_CHILD
                    | WS_VISIBLE
                    | WS_VSCROLL
                    | windows::Win32::UI::WindowsAndMessaging::WINDOW_STYLE(
                        (ES_MULTILINE | ES_AUTOVSCROLL | ES_AUTOHSCROLL) as u32,
                    ),
                0,
                0,
                580,
                250,
                Some(top),
                None,
                Some(hi.into()),
                None,
            )
            .unwrap();
            let _ = ShowWindow(top, SW_SHOW);
            take_focus(top, edit);
            tx.send((
                raw(top),
                raw(edit),
                windows::Win32::System::Threading::GetCurrentThreadId(),
            ))
            .unwrap();
            let mut m = MSG::default();
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        });
        let (top, edit, thread) = rx.recv().unwrap();
        let w = Window {
            top: hwnd(top),
            edit: hwnd(edit),
            thread,
            pump: Some(pump),
        };
        assert_eq!(
            unsafe { GetForegroundWindow() },
            w.top,
            "test window is not in the foreground"
        );
        w
    }

    fn text(&self) -> String {
        unsafe {
            let n = GetWindowTextLengthW(self.edit);
            let mut buf = vec![0u16; n as usize + 1];
            let got = GetWindowTextW(self.edit, &mut buf);
            String::from_utf16_lossy(&buf[..got as usize])
        }
    }

    fn wait_for(&self, want: &str) -> String {
        let end = std::time::Instant::now() + Duration::from_secs(8);
        loop {
            let t = self.text();
            if t == want || std::time::Instant::now() > end {
                return t;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    fn clear(&self) {
        unsafe {
            let _ = windows::Win32::UI::WindowsAndMessaging::SetWindowTextW(self.edit, w!(""));
        }
    }
}

impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = PostMessageW(Some(self.top), WM_CLOSE, WPARAM(0), LPARAM(0));
            let _ = DestroyWindow(self.top);
            let _ = windows::Win32::UI::WindowsAndMessaging::PostThreadMessageW(
                self.thread,
                WM_QUIT,
                WPARAM(0),
                LPARAM(0),
            );
            if let Some(p) = self.pump.take() {
                let _ = p.join();
            }
        }
    }
}

const SAMPLE: &str = "Hark: héllo wörld ✓ — 你好, привет, مرحبا 😀👍🏽 end";

#[test]
fn typing_unicode_lands_in_an_edit_control() {
    let _g = serial();
    let win = Window::open();
    let out = crate::insert_text(SAMPLE, None, InsertMethod::Type).unwrap();
    assert_eq!(out, InsertOutcome::Typed);
    assert_eq!(win.wait_for(&SAMPLE), SAMPLE);
}

#[test]
fn typing_handles_newlines_and_long_text() {
    let _g = serial();
    let win = Window::open();
    let long = "😀a".repeat(120);
    crate::insert_text(&format!("one\ntwo {long}"), None, InsertMethod::Type).unwrap();
    assert_eq!(
        win.wait_for(&format!("one\r\ntwo {long}")),
        format!("one\r\ntwo {long}")
    );
}

#[test]
fn clipboard_paste_fallback_inserts_and_restores() {
    let _g = serial();
    let win = Window::open();
    super::copy_to_clipboard("previous clipboard").unwrap();
    win.clear();
    super::paste(SAMPLE).unwrap();
    assert_eq!(win.wait_for(&SAMPLE), SAMPLE);
    assert_eq!(
        super::clipboard_text().as_deref(),
        Some("previous clipboard")
    );
}

#[test]
fn focus_reports_the_edit_control() {
    let _g = serial();
    let _win = Window::open();
    let info = super::focus_info().expect("a focused element");
    assert!(info.editable, "{info:?}");
    let app = super::frontmost_app().expect("foreground app");
    assert!(app.pid > 0);
}

#[test]
fn hook_reports_hold_of_right_ctrl() {
    let _g = serial();
    let (tx, rx) = channel();
    let hk = crate::Hotkey::start(tx, Arc::new(AtomicBool::new(false)), Shortcut::Fn).unwrap();
    let ctrl = |up: bool| INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: VK_RCONTROL,
                dwFlags: KEYEVENTF_EXTENDEDKEY
                    | if up {
                        KEYEVENTF_KEYUP
                    } else {
                        KEYBD_EVENT_FLAGS(0)
                    },
                ..Default::default()
            },
        },
    };
    let mut seen = Vec::new();
    unsafe { SendInput(&[ctrl(false)], size_of::<INPUT>() as i32) };
    let wait = |rx: &std::sync::mpsc::Receiver<crate::KeyMsg>| match rx
        .recv_timeout(Duration::from_secs(3))
    {
        Ok(m) => Some(m.event),
        Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => None,
    };
    seen.push(wait(&rx));
    unsafe { SendInput(&[ctrl(true)], size_of::<INPUT>() as i32) };
    seen.push(wait(&rx));
    hk.stop();
    assert_eq!(seen, vec![Some(KeyEvent::FnDown), Some(KeyEvent::FnUp)]);
}

#[test]
fn autostart_roundtrip() {
    let _g = serial();
    super::set_login_item(true).unwrap();
    assert!(super::login_item_enabled());
    super::set_login_item(false).unwrap();
    assert!(!super::login_item_enabled());
}
