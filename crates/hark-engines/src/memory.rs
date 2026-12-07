use sysinfo::{MemoryRefreshKind, RefreshKind, System};

fn system() -> System {
    System::new_with_specifics(
        RefreshKind::nothing().with_memory(MemoryRefreshKind::nothing().with_ram()),
    )
}

/// Physical memory of this machine in MiB.
pub fn total_mb() -> u64 {
    system().total_memory() / (1024 * 1024)
}

/// Memory available without swapping, in MiB.
pub fn available_mb() -> u64 {
    system().available_memory() / (1024 * 1024)
}
