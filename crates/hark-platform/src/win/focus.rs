//! The focused app (`GetForegroundWindow`) and the focused UI Automation element.

use std::path::Path;

use windows::Win32::Foundation::{CloseHandle, MAX_PATH};
use windows::Win32::System::Com::{
    CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
};
use windows::Win32::System::Threading::{
    OpenProcess, PROCESS_NAME_FORMAT, PROCESS_QUERY_LIMITED_INFORMATION, QueryFullProcessImageNameW,
};
use windows::Win32::UI::Accessibility::{
    CUIAutomation, IUIAutomation, IUIAutomationValuePattern, UIA_DocumentControlTypeId,
    UIA_EditControlTypeId, UIA_ValuePatternId,
};
use windows::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
use windows::core::{Interface, PWSTR};

use crate::AppInfo;
use crate::text::Field;

/// What UI Automation says has keyboard focus.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FocusInfo {
    /// The element's accessible name.
    pub name: String,
    /// Whether it takes text.
    pub editable: bool,
    /// `UIA_*ControlTypeId`.
    pub control_type: i32,
}

fn exe_of(pid: u32) -> Option<String> {
    // SAFETY: opens a query-only handle, reads the image path into a stack buffer, closes it.
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; MAX_PATH as usize];
        let mut len = buf.len() as u32;
        let ok = QueryFullProcessImageNameW(
            h,
            PROCESS_NAME_FORMAT(0),
            PWSTR(buf.as_mut_ptr()),
            &mut len,
        );
        let _ = CloseHandle(h);
        ok.ok()?;
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }
}

pub(crate) fn frontmost_app() -> Option<AppInfo> {
    // SAFETY: plain queries on the foreground window.
    unsafe {
        let hwnd = GetForegroundWindow();
        if hwnd.0.is_null() {
            return None;
        }
        let mut pid = 0u32;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        let exe = exe_of(pid)?;
        let file = Path::new(&exe)
            .file_name()?
            .to_string_lossy()
            .to_lowercase();
        let name = Path::new(&exe).file_stem()?.to_string_lossy().into_owned();
        Some(AppInfo {
            name,
            bundle_id: Some(file),
            pid: pid as i32,
        })
    }
}

/// Windows lets a background process steal focus only in narrow cases; the dictation flow never
/// changes focus, so this does nothing and the caller falls back to the clipboard if focus moved.
pub(crate) fn activate_app(_: i32) {}

thread_local! {
    static UIA: Option<IUIAutomation> = {
        // SAFETY: initialises COM for this thread (MTA); a repeat call returns S_FALSE which is fine.
        let _ = unsafe { CoInitializeEx(None, COINIT_MULTITHREADED) };
        unsafe { CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER) }.ok()
    };
}

/// The focused UI Automation element, or `None` when nothing has focus or UIA does not answer.
pub fn focus_info() -> Option<FocusInfo> {
    UIA.with(|uia| {
        let uia = uia.as_ref()?;
        // SAFETY: COM calls on interfaces we own.
        unsafe {
            let el = uia.GetFocusedElement().ok()?;
            let name = el.CurrentName().map(|b| b.to_string()).unwrap_or_default();
            let control_type = el.CurrentControlType().map_or(0, |c| c.0);
            let value_writable = el
                .GetCurrentPattern(UIA_ValuePatternId)
                .ok()
                .and_then(|p| p.cast::<IUIAutomationValuePattern>().ok())
                .and_then(|p| p.CurrentIsReadOnly().ok())
                .is_some_and(|ro| !ro.as_bool());
            let editable = value_writable
                || control_type == UIA_EditControlTypeId.0
                || control_type == UIA_DocumentControlTypeId.0;
            Some(FocusInfo {
                name,
                editable,
                control_type,
            })
        }
    })
}

pub(crate) fn focused_field() -> Field {
    match focus_info() {
        Some(f) if f.editable => Field::Editable,
        Some(_) => Field::NotEditable,
        None => Field::Unknown,
    }
}
