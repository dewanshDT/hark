//! Autostart through `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY_CURRENT_USER, REG_SZ, RRF_RT_REG_SZ, RegDeleteKeyValueW, RegGetValueW, RegSetKeyValueW,
};
use windows::core::{PCWSTR, w};

use crate::{Error, Result};

const RUN: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const NAME: PCWSTR = w!("Hark");

pub(crate) fn enabled() -> bool {
    let mut size = 0u32;
    // SAFETY: size-only query of a string value.
    unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            RUN,
            NAME,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut size),
        ) == ERROR_SUCCESS
    }
}

pub(crate) fn set(enabled: bool) -> Result<()> {
    if enabled {
        let exe = std::env::current_exe().map_err(|e| Error::System(e.to_string()))?;
        let cmd = format!("\"{}\"", exe.display());
        let units: Vec<u16> = cmd.encode_utf16().chain(std::iter::once(0)).collect();
        // SAFETY: writes a NUL-terminated UTF-16 string of `units.len() * 2` bytes.
        let rc = unsafe {
            RegSetKeyValueW(
                HKEY_CURRENT_USER,
                RUN,
                NAME,
                REG_SZ.0,
                Some(units.as_ptr().cast()),
                (units.len() * 2) as u32,
            )
        };
        if rc != ERROR_SUCCESS {
            return Err(Error::System(format!("cannot write the Run key: {}", rc.0)));
        }
    } else {
        // SAFETY: removes our value; a missing value is fine.
        let _ = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN, NAME) };
    }
    Ok(())
}
