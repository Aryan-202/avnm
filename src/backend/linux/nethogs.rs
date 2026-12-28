//! Streaming wrapper around `nethogs` for collecting per-process network usage.
//!
//! Exports [`crate::backend::linux::nethogs::AppUsage`] and
//! [`crate::backend::linux::nethogs::stream_per_app_usage`].

use std::{
    io::{BufRead, BufReader},
    process::{Command, Stdio},
    sync::mpsc::Sender,
};

/// Per-process transmit and receive bandwidth sample reported by `nethogs`.
#[derive(Debug, Clone)]
pub struct AppUsage {
    /// Process or executable name extracted from the `nethogs` process column.
    pub name: String,
    /// Process ID string extracted from the `nethogs` process column, or `"-"` if unavailable.
    pub pid: String,
    /// Transmit rate parsed from the second whitespace-separated column of `nethogs -t` output.
    pub tx_kbps: f64,
    /// Receive rate parsed from the third whitespace-separated column of `nethogs -t` output.
    pub rx_kbps: f64,
}

/// Continuously streams per-process bandwidth usage batches from `nethogs`.
///
/// Spawns `nethogs -t -d 1 <interface>` with piped stdout and discarded stderr. Each line with
/// at least three whitespace-separated columns is parsed unless both `tx_kbps` and `rx_kbps` are
/// `0.0`. When the process column contains at least three `/`-separated segments, the
/// third-to-last segment is used as [`AppUsage::name`] and the second-to-last as
/// [`AppUsage::pid`]; otherwise the raw column is kept as the name and `"-"` as the PID.
///
/// Whenever a `Refreshing:` marker line is read and the accumulated batch is non-empty, the
/// batch is sorted in descending order by `rx_kbps + tx_kbps` and sent through `tx`. Returns
/// silently if spawning `nethogs` fails or stdout cannot be captured. Stops and kills the child
/// process when `tx.send` returns an error or when stdout reaches EOF.
///
/// # Arguments
///
/// * `interface` - Name of the network interface passed to `nethogs`.
/// * `tx` - Channel sender receiving sorted batches of [`AppUsage`] samples.
///
/// # Side Effects
///
/// Spawns and later kills the external `nethogs` process.
pub fn stream_per_app_usage(interface: &str, tx: Sender<Vec<AppUsage>>) {
    let Ok(mut child) = Command::new("nethogs")
        .args(["-t", "-d", "1", interface])
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
    else {
        return;
    };

    let Some(stdout) = child.stdout.take() else {
        return;
    };

    let reader = BufReader::new(stdout);
    let mut batch: Vec<AppUsage> = Vec::new();

    for line in reader.lines().map_while(Result::ok) {
        let trimmed = line.trim();

        if trimmed.starts_with("Refreshing:") {
            if !batch.is_empty() {
                // Sort highest total bandwidth first
                batch.sort_by(|a, b| {
                    (b.rx_kbps + b.tx_kbps)
                        .partial_cmp(&(a.rx_kbps + a.tx_kbps))
                        .unwrap_or(std::cmp::Ordering::Equal)
                });
                if tx.send(std::mem::take(&mut batch)).is_err() {
                    let _ = child.kill();
                    return;
                }
            }
            continue;
        }

        // Typical nethogs -t line: "/usr/bin/firefox/1234/1000\t12.34\t56.78"
        let parts: Vec<&str> = trimmed.split_whitespace().collect();
        if parts.len() >= 3 {
            let proc_col = parts[0];
            let tx_kbps = parts[1].parse::<f64>().unwrap_or(0.0);
            let rx_kbps = parts[2].parse::<f64>().unwrap_or(0.0);

            if rx_kbps == 0.0 && tx_kbps == 0.0 {
                continue;
            }

            let segs: Vec<&str> = proc_col.split('/').collect();
            let (name, pid) = if segs.len() >= 3 {
                let p = segs[segs.len() - 2].to_string();
                let n = segs[segs.len() - 3].to_string();
                (n, p)
            } else {
                (proc_col.to_string(), "-".to_string())
            };

            batch.push(AppUsage {
                name,
                pid,
                tx_kbps,
                rx_kbps,
            });
        }
    }

    let _ = child.kill();
}
