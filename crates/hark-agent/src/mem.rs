//! Memory of a process, for the menu and the budget log.

/// Memory in bytes of `pid` (`None` means this process). On macOS this is the physical
/// footprint, the number Activity Monitor shows; resident size also counts shared system
/// libraries and reads two to three times higher. Elsewhere it is the resident set size.
pub fn rss_bytes(pid: Option<u32>) -> Option<u64> {
    imp::rss_bytes(pid.unwrap_or_else(std::process::id))
}

#[cfg(target_os = "macos")]
mod imp {
    pub fn rss_bytes(pid: u32) -> Option<u64> {
        let mut info: libc::rusage_info_v2 = unsafe { std::mem::zeroed() };
        // SAFETY: proc_pid_rusage fills the V2 struct we pass for the V2 flavor.
        let got = unsafe {
            libc::proc_pid_rusage(
                pid as libc::c_int,
                libc::RUSAGE_INFO_V2,
                (&raw mut info).cast(),
            )
        };
        (got == 0).then_some(info.ri_phys_footprint)
    }

    /// Hands freed malloc pages back to the OS.
    pub fn trim() {
        // SAFETY: a null zone means every zone; the call only releases free pages.
        unsafe { malloc_zone_pressure_relief(std::ptr::null_mut(), 0) };
    }

    unsafe extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut libc::c_void, goal: libc::size_t)
        -> libc::size_t;
    }
}

/// Returns freed heap pages to the OS (macOS only).
pub fn trim() {
    #[cfg(target_os = "macos")]
    imp::trim();
}

#[cfg(windows)]
mod imp {
    use windows::Win32::Foundation::CloseHandle;
    use windows::Win32::System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS};
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};

    /// Working set, the figure Task Manager shows as Memory.
    pub fn rss_bytes(pid: u32) -> Option<u64> {
        // SAFETY: query-only handle, counters struct sized as the API requires, handle closed after.
        unsafe {
            let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let cb = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
            let mut c = PROCESS_MEMORY_COUNTERS {
                cb,
                ..Default::default()
            };
            let ok = GetProcessMemoryInfo(h, &mut c, cb);
            let _ = CloseHandle(h);
            ok.ok()?;
            Some(c.WorkingSetSize as u64)
        }
    }
}

#[cfg(not(any(target_os = "macos", windows)))]
mod imp {
    pub fn rss_bytes(pid: u32) -> Option<u64> {
        let text = std::fs::read_to_string(format!("/proc/{pid}/status")).ok()?;
        let kb: u64 = text
            .lines()
            .find_map(|l| l.strip_prefix("VmRSS:"))?
            .split_whitespace()
            .next()?
            .parse()
            .ok()?;
        Some(kb * 1024)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_rss_is_plausible() {
        let bytes = rss_bytes(None).expect("rss");
        assert!(bytes > 1024 * 1024, "{bytes}");
    }
}
