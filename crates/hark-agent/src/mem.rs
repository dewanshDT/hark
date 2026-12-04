//! Resident memory of a process, for the menu and the budget log.

/// Resident set size in bytes of `pid` (`None` means this process).
pub fn rss_bytes(pid: Option<u32>) -> Option<u64> {
    imp::rss_bytes(pid.unwrap_or_else(std::process::id))
}

#[cfg(target_os = "macos")]
mod imp {
    pub fn rss_bytes(pid: u32) -> Option<u64> {
        let mut info: libc::proc_taskinfo = unsafe { std::mem::zeroed() };
        let size = std::mem::size_of::<libc::proc_taskinfo>() as libc::c_int;
        // SAFETY: proc_pidinfo writes at most `size` bytes into the zeroed struct we pass.
        let got = unsafe {
            libc::proc_pidinfo(
                pid as libc::c_int,
                libc::PROC_PIDTASKINFO,
                0,
                (&raw mut info).cast(),
                size,
            )
        };
        (got == size).then_some(info.pti_resident_size)
    }
}

#[cfg(not(target_os = "macos"))]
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
