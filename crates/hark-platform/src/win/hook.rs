//! `WH_KEYBOARD_LL`: press and release of the dictation key, system wide, with no permission.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Sender, channel};
use std::sync::{Arc, Mutex, OnceLock};
use std::thread::JoinHandle;

use windows::Win32::Foundation::{LPARAM, LRESULT, WPARAM};
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::{
    CallNextHookEx, GetMessageW, HHOOK, KBDLLHOOKSTRUCT, MSG, PostThreadMessageW,
    SetWindowsHookExW, UnhookWindowsHookEx, WH_KEYBOARD_LL, WM_KEYDOWN, WM_KEYUP, WM_QUIT,
    WM_SYSKEYDOWN, WM_SYSKEYUP,
};

use super::machine::{Machine, msg, target_vk};
use crate::{Error, KeyMsg, Result, Shortcut};

struct Live {
    machine: Machine,
    sender: Sender<KeyMsg>,
    capture_esc: Arc<AtomicBool>,
}

fn live() -> &'static Mutex<Option<Live>> {
    static LIVE: OnceLock<Mutex<Option<Live>>> = OnceLock::new();
    LIVE.get_or_init(|| Mutex::new(None))
}

unsafe extern "system" fn proc(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code >= 0 {
        // SAFETY: for WH_KEYBOARD_LL with code >= 0, lparam points at a KBDLLHOOKSTRUCT.
        let kb = unsafe { &*(lparam.0 as *const KBDLLHOOKSTRUCT) };
        let down = matches!(wparam.0 as u32, WM_KEYDOWN | WM_SYSKEYDOWN);
        let up = matches!(wparam.0 as u32, WM_KEYUP | WM_SYSKEYUP);
        let injected = kb.dwExtraInfo == super::input::SYNTHETIC_MARK;
        if (down || up) && !injected {
            if let Ok(mut guard) = live().try_lock() {
                if let Some(l) = guard.as_mut() {
                    let v =
                        l.machine
                            .on_key(kb.vkCode, down, l.capture_esc.load(Ordering::Relaxed));
                    if let Some(e) = v.event {
                        let _ = l.sender.send(msg(e));
                    }
                    if v.suppress {
                        return LRESULT(1);
                    }
                }
            }
        }
    }
    // SAFETY: forwards the hook arguments unchanged.
    unsafe { CallNextHookEx(None, code, wparam, lparam) }
}

pub(crate) struct HotkeyInner {
    thread: Option<JoinHandle<()>>,
    thread_id: u32,
}

impl HotkeyInner {
    pub(crate) fn start(
        sender: Sender<KeyMsg>,
        capture_esc: Arc<AtomicBool>,
        shortcut: Shortcut,
    ) -> Result<Self> {
        let vk = target_vk(&shortcut).ok_or(Error::Unsupported)?;
        *live().lock().unwrap() = Some(Live {
            machine: Machine::new(vk),
            sender,
            capture_esc,
        });
        let (ready_tx, ready_rx) = channel();
        let thread = std::thread::Builder::new()
            .name("hark-keyhook".into())
            .spawn(move || {
                // SAFETY: the hook procedure is a plain extern fn and the hook is removed below on this thread.
                let hook: HHOOK =
                    match unsafe { SetWindowsHookExW(WH_KEYBOARD_LL, Some(proc), None, 0) } {
                        Ok(h) => h,
                        Err(e) => {
                            let _ = ready_tx.send(Err(e.to_string()));
                            return;
                        }
                    };
                let _ = ready_tx.send(Ok(unsafe { GetCurrentThreadId() }));
                let mut m = MSG::default();
                // SAFETY: standard message loop; the hook only runs while this thread pumps messages.
                while unsafe { GetMessageW(&mut m, None, 0, 0) }.as_bool() {}
                let _ = unsafe { UnhookWindowsHookEx(hook) };
            })
            .map_err(|e| Error::System(e.to_string()))?;
        match ready_rx.recv() {
            Ok(Ok(thread_id)) => Ok(Self {
                thread: Some(thread),
                thread_id,
            }),
            Ok(Err(e)) => Err(Error::System(format!("cannot install the key hook: {e}"))),
            Err(_) => Err(Error::System("the key hook thread died".into())),
        }
    }

    pub(crate) fn set_shortcut(&self, shortcut: Shortcut) {
        if let (Some(vk), Some(l)) = (target_vk(&shortcut), live().lock().unwrap().as_mut()) {
            l.machine.set_target(vk);
        }
    }

    pub(crate) fn set_paste_shortcut(&self, shortcut: Option<Shortcut>) {
        if let Some(l) = live().lock().unwrap().as_mut() {
            l.machine.set_paste_shortcut(shortcut.as_ref());
        }
    }

    pub(crate) fn set_can_paste(&self, can: bool) {
        if let Some(l) = live().lock().unwrap().as_mut() {
            l.machine.set_can_paste(can);
        }
    }

    pub(crate) fn set_recording(&self, on: bool) {
        if let Some(l) = live().lock().unwrap().as_mut() {
            l.machine.set_recording(on);
        }
    }
}

impl Drop for HotkeyInner {
    fn drop(&mut self) {
        // SAFETY: posts WM_QUIT to the hook thread so its message loop ends.
        let _ = unsafe { PostThreadMessageW(self.thread_id, WM_QUIT, WPARAM(0), LPARAM(0)) };
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
        *live().lock().unwrap() = None;
    }
}
