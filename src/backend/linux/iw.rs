use std::io;

use crate::{backend::command::run_command, wifi::AccessPoint};

pub fn check_ap_sta_support() -> Result<bool, io::Error> {
    let output = run_command("iw", &["phy"])?;
    let mut in_combinations  = false;

    for line in output.lines() {
        let trimmed = line.trim();

        if trimmed.starts_with("valid interface combinations:") {
            in_combinations = true;
            continue;
        }

        if in_combinations {
            // stops when we reach the next section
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

pub fn scan_wifi(interface: &str) -> Result<Vec<AccessPoint>, io::Error> {
    let output = run_command("iw", &["dev", interface, "scan"])?;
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

    // last network in the output
    if let Some(ap) = current {
        networks.push(ap);
    }

    Ok(networks)
}