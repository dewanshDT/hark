//! The Windows microphone privacy switches, read from the consent store.

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_SZ, RegGetValueW};
use windows::core::{PCWSTR, w};

const STORE: PCWSTR = w!(
    "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone"
);
const DESKTOP: PCWSTR = w!(
    "Software\\Microsoft\\Windows\\CurrentVersion\\CapabilityAccessManager\\ConsentStore\\microphone\\NonPackaged"
);

fn denied(key: PCWSTR) -> bool {
    let mut buf = [0u16; 16];
    let mut size = (buf.len() * 2) as u32;
    // SAFETY: reads a short string value into a stack buffer of `size` bytes.
    let rc = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            key,
            w!("Value"),
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut size),
        )
    };
    rc == ERROR_SUCCESS && String::from_utf16_lossy(&buf).trim_end_matches('\0') == "Deny"
}

/// Whether "Microphone access" or "Let desktop apps access your microphone" is switched off.
pub(crate) fn microphone_blocked() -> bool {
    denied(STORE) || denied(DESKTOP)
}
