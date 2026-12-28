//! Formatting helpers for human-readable CLI and TUI output.
//!
//! Exports [`crate::cli::output::format_bytes`] and [`crate::cli::output::format_ips`].

/// Formats a byte count using binary IEC units (`B`, `KiB`, `MiB`, `GiB`).
///
/// Values below `1024` bytes are formatted as exact integers; larger values are formatted with two
/// decimal places.
///
/// # Arguments
///
/// * `bytes` - Raw byte count to format.
///
/// # Returns
///
/// A human-readable size string.
pub fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;

    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.2} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.2} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

/// Joins a slice of IP address strings with `", "`, or returns `"N/A"` when empty.
///
/// # Arguments
///
/// * `ips` - Slice of formatted IP address strings.
///
/// # Returns
///
/// A comma-separated address list, or `"N/A"` if `ips` is empty.
pub fn format_ips(ips: &[String]) -> String {
    if ips.is_empty() {
        "N/A".to_string()
    } else {
        ips.join(", ")
    }
}
