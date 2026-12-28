//! Wrapper around the Linux `iw` utility for wireless capability checks and scanning.
//!
//! Exports [`crate::backend::linux::iw::check_ap_sta_support`],
//! [`crate::backend::linux::iw::parse_iw_scan`], and
//! [`crate::backend::linux::iw::scan_wifi`].

use std::io;

use crate::{backend::command::run_command, wifi::AccessPoint};

/// Checks whether the wireless hardware supports simultaneous AP and managed (station) modes.
///
/// Inspects the `valid interface combinations:` section of `iw phy` output and stops scanning
/// when the next unindented section header is encountered.
///
/// # Returns
///
/// `Ok(true)` if a line inside `valid interface combinations:` contains both `managed` and `AP`,
/// or `Ok(false)` otherwise.
///
/// # Errors
///
/// Returns an [`io::Error`] if executing `iw phy` fails or exits with a non-zero status code.
///
/// # Side Effects
///
/// Spawns the external `iw phy` command via [`run_command`].
pub fn check_ap_sta_support() -> Result<bool, io::Error> {
    let output = run_command("iw", &["phy"])?;
    let mut in_combinations = false;

    for line in output.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("valid interface combinations:") {
            in_combinations = true;
            continue;
        }

        if in_combinations {
            // Stops when we reach the next section
            if !line.starts_with('\t') && !line.starts_with(' ') && !trimmed.is_empty() {
                in_combinations = false;
                continue;
            }

            if trimmed.contains("managed") && trimmed.contains("AP") {
                return Ok(true);
            }
        }
    }
    Ok(false)
}

/// Parses raw stdout from `iw dev <interface> scan` into a list of [`AccessPoint`] entries.
///
/// Recognizes `BSS `, `freq:`, `signal:`, and `SSID:` lines. Missing or empty SSIDs are stored
/// as `"<hidden>"`. Unparseable or absent frequency and signal values remain `None`. Any
/// parenthesized suffix after the BSSID on `BSS ` lines is stripped.
///
/// # Arguments
///
/// * `output` - Raw text output produced by `iw dev <interface> scan`.
///
/// # Returns
///
/// A vector of discovered [`AccessPoint`] entries in scan output order.
pub fn parse_iw_scan(output: &str) -> Vec<AccessPoint> {
    let mut networks: Vec<AccessPoint> = Vec::new();
    let mut current: Option<AccessPoint> = None;

    for line in output.lines() {
        let trimmed = line.trim();

        if let Some(rest) = line.strip_prefix("BSS ") {
            // Save the previous network before starting a new one
            if let Some(ap) = current.take() {
                networks.push(ap);
            }

            let bssid = rest.split('(').next().unwrap_or(rest).trim().to_string();
            current = Some(AccessPoint {
                ssid: "<hidden>".to_string(),
                bssid,
                signal_dbm: None,
                frequency_mhz: None,
            });
        } else if let Some(ap) = current.as_mut() {
            if let Some(freq_str) = trimmed.strip_prefix("freq:") {
                ap.frequency_mhz = freq_str.trim().parse::<u32>().ok();
            } else if let Some(sig_str) = trimmed.strip_prefix("signal:") {
                ap.signal_dbm = sig_str.replace("dBm", "").trim().parse::<f32>().ok();
            } else if let Some(ssid_str) = trimmed.strip_prefix("SSID:") {
                let ssid = ssid_str.trim();
                if !ssid.is_empty() {
                    ap.ssid = ssid.to_string();
                }
            }
        }
    }

    // Push the last network in the output
    if let Some(ap) = current {
        networks.push(ap);
    }

    networks
}

/// Scans for nearby Wi-Fi access points on the given wireless interface using `iw`.
///
/// Executes `iw dev <interface> scan` and delegates parsing of the resulting stdout to
/// [`parse_iw_scan`].
///
/// # Arguments
///
/// * `interface` - Name of the wireless network interface to scan.
///
/// # Returns
///
/// A vector of discovered [`AccessPoint`] entries in scan output order.
///
/// # Errors
///
/// Returns an [`io::Error`] if executing `iw dev <interface> scan` fails or exits with a
/// non-zero status code.
///
/// # Side Effects
///
/// Spawns the external `iw dev <interface> scan` command via [`run_command`].
pub fn scan_wifi(interface: &str) -> Result<Vec<AccessPoint>, io::Error> {
    let output = run_command("iw", &["dev", interface, "scan"])?;
    Ok(parse_iw_scan(&output))
}
