//! Finding out what the machine offers.

use ow_port_platform::PlatformCapabilities;
use std::thread;

/// The number of bytes in a kibibyte, the unit `/proc/meminfo` reports in.
const BYTES_PER_KIBIBYTE: u64 = 1024;

/// Describes this machine: processor threads and, where the operating system
/// says, main memory.
pub fn probe() -> PlatformCapabilities {
    let worker_threads = thread::available_parallelism()
        .ok()
        .and_then(|count| u32::try_from(count.get()).ok())
        .unwrap_or(1);
    PlatformCapabilities {
        adapter_name: format!("native {} {}", std::env::consts::OS, std::env::consts::ARCH),
        worker_threads,
        memory_bytes: memory_bytes(),
        local_files: true,
        touch: false,
        // A desktop computer stands on a desk.
        tilt: false,
        browser: false,
    }
}

/// Main memory in bytes, read from `/proc/meminfo` where that exists.
fn memory_bytes() -> Option<u64> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    parse_meminfo_total(&text)
}

/// Finds the `MemTotal` line of a `/proc/meminfo` listing.
fn parse_meminfo_total(text: &str) -> Option<u64> {
    let line = text.lines().find(|line| line.starts_with("MemTotal:"))?;
    let kibibytes: u64 = line.split_whitespace().nth(1)?.parse().ok()?;
    kibibytes.checked_mul(BYTES_PER_KIBIBYTE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_total_memory_from_a_meminfo_listing() {
        let text = "MemFree:  100 kB\nMemTotal:       16384 kB\nOther: 1 kB\n";
        assert_eq!(parse_meminfo_total(text), Some(16384 * 1024));
        assert_eq!(parse_meminfo_total("nothing here"), None);
    }

    #[test]
    fn a_probe_reports_at_least_one_thread() {
        let found = probe();
        assert!(found.worker_threads >= 1);
        assert!(found.local_files && !found.browser);
    }
}
