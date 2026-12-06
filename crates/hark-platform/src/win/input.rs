//! Text insertion: `SendInput` with `KEYEVENTF_UNICODE`, a clipboard + Ctrl+V fallback, undo.

use std::time::Duration;

use windows::Win32::Foundation::{HANDLE, HGLOBAL};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, EnumClipboardFormats, GetClipboardData, OpenClipboard,
    RegisterClipboardFormatW, SetClipboardData,
};
use windows::Win32::System::Memory::{
    GMEM_MOVEABLE, GlobalAlloc, GlobalLock, GlobalSize, GlobalUnlock,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{
    INPUT, INPUT_0, INPUT_KEYBOARD, KEYBD_EVENT_FLAGS, KEYBDINPUT, KEYEVENTF_KEYUP,
    KEYEVENTF_UNICODE, SendInput, VIRTUAL_KEY, VK_CONTROL, VK_RETURN, VK_V, VK_Z,
};

use windows::core::w;

use crate::text::utf16_chunks;
use crate::{Error, Result};

/// Stamped on every event Hark injects so its own key hook lets them through.
pub(crate) const SYNTHETIC_MARK: usize = 0x4841_524B;
const CF_UNICODETEXT: u32 = 13;
const BIG_CLIPBOARD: usize = 64 << 20;
/// Formats that clipboard history, cloud sync and monitors skip when present.
const PRIVATE_FORMATS: [windows::core::PCWSTR; 3] = [
    w!("ExcludeClipboardContentFromMonitorProcessing"),
    w!("CanIncludeInClipboardHistory"),
    w!("CanUploadToCloudClipboard"),
];
const CHUNK_UNITS: usize = 100;

fn key(vk: VIRTUAL_KEY, scan: u16, flags: KEYBD_EVENT_FLAGS) -> INPUT {
    INPUT {
        r#type: INPUT_KEYBOARD,
        Anonymous: INPUT_0 {
            ki: KEYBDINPUT {
                wVk: vk,
                wScan: scan,
                dwFlags: flags,
                time: 0,
                dwExtraInfo: SYNTHETIC_MARK,
            },
        },
    }
}

fn send(inputs: &[INPUT]) -> Result<()> {
    // SAFETY: `inputs` is a valid slice of fully initialised INPUT structs.
    let sent = unsafe { SendInput(inputs, std::mem::size_of::<INPUT>() as i32) };
    if sent as usize == inputs.len() {
        Ok(())
    } else {
        Err(Error::System(format!(
            "SendInput injected {sent} of {} events (a higher-privilege window has focus?)",
            inputs.len()
        )))
    }
}

/// Types `text` as Unicode key events. Newlines become Enter; surrogate pairs stay in one chunk.
pub(crate) fn type_text(text: &str) -> Result<()> {
    let mut lines = text.split('\n').peekable();
    while let Some(line) = lines.next() {
        let line = line.trim_end_matches('\r');
        for chunk in utf16_chunks(line, CHUNK_UNITS) {
            let mut inputs = Vec::with_capacity(chunk.len() * 2);
            for unit in chunk {
                inputs.push(key(VIRTUAL_KEY(0), unit, KEYEVENTF_UNICODE));
                inputs.push(key(
                    VIRTUAL_KEY(0),
                    unit,
                    KEYEVENTF_UNICODE | KEYEVENTF_KEYUP,
                ));
            }
            send(&inputs)?;
            std::thread::sleep(Duration::from_millis(2));
        }
        if lines.peek().is_some() {
            send(&[
                key(VK_RETURN, 0, KEYBD_EVENT_FLAGS(0)),
                key(VK_RETURN, 0, KEYEVENTF_KEYUP),
            ])?;
        }
    }
    Ok(())
}

fn ctrl_chord(vk: VIRTUAL_KEY) -> Result<()> {
    send(&[
        key(VK_CONTROL, 0, KEYBD_EVENT_FLAGS(0)),
        key(vk, 0, KEYBD_EVENT_FLAGS(0)),
        key(vk, 0, KEYEVENTF_KEYUP),
        key(VK_CONTROL, 0, KEYEVENTF_KEYUP),
    ])
}

pub(crate) fn send_undo() -> Result<()> {
    ctrl_chord(VK_Z)
}

fn open_clipboard() -> Result<()> {
    for _ in 0..100 {
        // SAFETY: no window owner is needed for a short synchronous transaction.
        if unsafe { OpenClipboard(None) }.is_ok() {
            return Ok(());
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    Err(Error::System("the clipboard is busy".into()))
}

fn read_text() -> Option<String> {
    // SAFETY: the clipboard is open; the global handle is locked for the duration of the copy.
    unsafe {
        let h = GetClipboardData(CF_UNICODETEXT).ok()?;
        let g = HGLOBAL(h.0);
        let p = GlobalLock(g) as *const u16;
        if p.is_null() {
            return None;
        }
        let max = GlobalSize(g) / 2;
        let mut n = 0;
        while n < max && *p.add(n) != 0 {
            n += 1;
        }
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, n));
        let _ = GlobalUnlock(g);
        Some(s)
    }
}

fn set_bytes(format: u32, bytes: &[u8]) -> Result<()> {
    // SAFETY: allocates a movable block, fills it, and hands ownership to the clipboard.
    unsafe {
        let g = GlobalAlloc(GMEM_MOVEABLE, bytes.len().max(1))
            .map_err(|e| Error::System(e.to_string()))?;
        let p = GlobalLock(g) as *mut u8;
        if p.is_null() {
            return Err(Error::System("cannot lock clipboard memory".into()));
        }
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), p, bytes.len());
        let _ = GlobalUnlock(g);
        SetClipboardData(format, Some(HANDLE(g.0))).map_err(|e| Error::System(e.to_string()))?;
    }
    Ok(())
}

fn mark_private() {
    for name in PRIVATE_FORMATS {
        // SAFETY: registering a named format has no preconditions.
        let id = unsafe { RegisterClipboardFormatW(name) };
        if id != 0 {
            let _ = set_bytes(id, &0u32.to_le_bytes());
        }
    }
}

/// Formats backed by plain global memory; GDI handles and synthesized text are left to Windows.
fn restorable(format: u32) -> bool {
    !matches!(format, 1 | 2 | 3 | 7 | 9 | 14 | 0x80..=0x83 | 0x200..=0x3FF)
}

fn save_all() -> Vec<(u32, Vec<u8>)> {
    let mut saved = Vec::new();
    let mut total = 0;
    let mut format = 0;
    loop {
        // SAFETY: the clipboard is open.
        format = unsafe { EnumClipboardFormats(format) };
        if format == 0 {
            break;
        }
        if !restorable(format) {
            continue;
        }
        // SAFETY: the clipboard is open; the global handle is locked for the duration of the copy.
        let bytes = unsafe {
            let Ok(h) = GetClipboardData(format) else {
                continue;
            };
            let g = HGLOBAL(h.0);
            let size = GlobalSize(g);
            let p = GlobalLock(g) as *const u8;
            if p.is_null() {
                continue;
            }
            let v = std::slice::from_raw_parts(p, size).to_vec();
            let _ = GlobalUnlock(g);
            v
        };
        total += bytes.len();
        if total > BIG_CLIPBOARD {
            break;
        }
        saved.push((format, bytes));
    }
    saved
}

fn restore_all(saved: &[(u32, Vec<u8>)]) -> Result<()> {
    open_clipboard()?;
    // SAFETY: the clipboard is open.
    let r = unsafe { EmptyClipboard() }.map_err(|e| Error::System(e.to_string()));
    if r.is_ok() {
        for (format, bytes) in saved {
            let _ = set_bytes(*format, bytes);
        }
        mark_private();
    }
    let _ = unsafe { CloseClipboard() };
    r
}

fn write_text(text: &str, private: bool) -> Result<()> {
    let units: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    // SAFETY: allocates a movable block, fills it, and hands ownership to the clipboard.
    unsafe {
        EmptyClipboard().map_err(|e| Error::System(e.to_string()))?;
        let g = GlobalAlloc(GMEM_MOVEABLE, units.len() * 2)
            .map_err(|e| Error::System(e.to_string()))?;
        let p = GlobalLock(g) as *mut u16;
        if p.is_null() {
            return Err(Error::System("cannot lock clipboard memory".into()));
        }
        std::ptr::copy_nonoverlapping(units.as_ptr(), p, units.len());
        let _ = GlobalUnlock(g);
        SetClipboardData(CF_UNICODETEXT, Some(HANDLE(g.0)))
            .map_err(|e| Error::System(e.to_string()))?;
    }
    if private {
        mark_private();
    }
    Ok(())
}

pub(crate) fn copy_to_clipboard(text: &str) -> Result<()> {
    open_clipboard()?;
    let r = write_text(text, false);
    // SAFETY: closes the clipboard opened above.
    let _ = unsafe { CloseClipboard() };
    r
}

/// Writes `text`, sends Ctrl+V, then puts the previous text back.
pub(crate) fn paste(text: &str) -> Result<()> {
    open_clipboard()?;
    let previous = save_all();
    let r = write_text(text, true);
    let _ = unsafe { CloseClipboard() };
    r?;
    ctrl_chord(VK_V)?;
    std::thread::sleep(Duration::from_millis(150));
    restore_all(&previous)
}

/// Reads the clipboard text; for tests.
pub fn clipboard_text() -> Option<String> {
    open_clipboard().ok()?;
    let t = read_text();
    let _ = unsafe { CloseClipboard() };
    t
}
