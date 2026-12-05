//! Reads platform hardware facts unavailable from the graphics adapter.

#[cfg(target_os = "linux")]
pub(super) fn physical_cores() -> Option<usize> {
    let topology = std::fs::read_to_string("/proc/cpuinfo").ok()?;
    let cores: std::collections::BTreeSet<_> = topology
        .split("\n\n")
        .filter_map(|processor| {
            let mut package_id = None;
            let mut core_id = None;
            for (field, value) in processor.lines().filter_map(|line| line.split_once(':')) {
                match field.trim() {
                    "physical id" => package_id = Some(value.trim()),
                    "core id" => core_id = Some(value.trim()),
                    _ => (),
                }
            }
            Some((package_id?, core_id?))
        })
        .collect();
    (!cores.is_empty()).then_some(cores.len())
}

#[cfg(not(target_os = "linux"))]
pub(super) fn physical_cores() -> Option<usize> {
    None
}

#[cfg(target_os = "linux")]
pub(super) fn system_memory_bytes() -> Option<u64> {
    let meminfo = std::fs::read_to_string("/proc/meminfo").ok()?;
    let kib: u64 = meminfo
        .lines()
        .find_map(|line| line.strip_prefix("MemTotal:"))?
        .split_whitespace()
        .next()?
        .parse()
        .ok()?;
    kib.checked_mul(1024)
}

#[cfg(target_os = "windows")]
pub(super) fn system_memory_bytes() -> Option<u64> {
    #[repr(C)]
    #[derive(Default)]
    struct MemoryStatus {
        length: u32,
        load_percent: u32,
        total_physical: u64,
        available_physical: u64,
        total_page_file: u64,
        available_page_file: u64,
        total_virtual: u64,
        available_virtual: u64,
        available_extended_virtual: u64,
    }
    #[link(name = "kernel32")]
    unsafe extern "system" {
        fn GlobalMemoryStatusEx(status: *mut MemoryStatus) -> i32;
    }
    let mut status = MemoryStatus {
        length: size_of::<MemoryStatus>() as u32,
        ..Default::default()
    };
    // SAFETY: The initialized writable record matches MEMORYSTATUSEX and carries its size.
    let reported = unsafe { GlobalMemoryStatusEx(&mut status) };
    (reported != 0 && status.total_physical > 0).then_some(status.total_physical)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub(super) fn system_memory_bytes() -> Option<u64> {
    None
}
