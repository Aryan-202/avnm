//! Daily, monthly, and total network data usage aggregation and background daemon management.
//!
//! Exports [`crate::usage::daemon`], [`crate::usage::UsageSummary`], and
//! [`crate::usage::record_and_summarize`].

/// Background `nethogs` usage collector and systemd service installation helpers.
pub mod daemon;

use chrono::Local;

use crate::{
    network::{Interface, InterfaceKind},
    storage::usage::{self, ByteCounters, UsageHistory},
};

/// Aggregated received and transmitted byte totals across three time windows.
pub struct UsageSummary {
    /// Totals recorded for the current local date (`YYYY-MM-DD`).
    pub today: ByteCounters,
    /// Totals summed across all dates matching the current local month (`YYYY-MM`).
    pub month: ByteCounters,
    /// Totals summed across all dates stored in [`UsageHistory::daily`].
    pub total: ByteCounters,
}

/// Updates persisted daily interface byte usage from current interface counters and summarizes it.
///
/// Loads [`UsageHistory`], skips loopback interfaces ([`InterfaceKind::Loopback`]), computes byte
/// deltas against [`UsageHistory::last_snapshot`] (treating the current counter as the delta when
/// no previous snapshot exists or when a counter has reset below its previous value), accumulates
/// deltas into today's entry in [`UsageHistory::daily`], updates `last_snapshot`, and writes the
/// updated history back to disk. Save errors are logged to stderr rather than returned.
///
/// # Arguments
///
/// * `interfaces` - Current interface snapshots to incorporate into usage history.
///
/// # Returns
///
/// A [`UsageSummary`] covering today, the current month, and all recorded history.
///
/// # Side Effects
///
/// Reads and writes `/var/lib/avnm/usage.toml` via [`usage::load_usage`] and [`usage::save_usage`],
/// and logs save failures to stderr.
pub fn record_and_summarize(interfaces: &[Interface]) -> UsageSummary {
    let mut history = usage::load_usage();
    let today_key = Local::now().format("%Y-%m-%d").to_string();
    let month_prefix = Local::now().format("%Y-%m").to_string();

    for iface in interfaces {
        if iface.kind == InterfaceKind::Loopback {
            continue;
        }

        let current_rx = iface.rx_bytes.unwrap_or(0);
        let current_tx = iface.tx_bytes.unwrap_or(0);

        let (delta_rx, delta_tx) = match history.last_snapshot.get(&iface.name) {
            Some(prev) => {
                // If kernel counter reset (reboot), treat current as the new delta
                let d_rx = if current_rx >= prev.rx_bytes {
                    current_rx - prev.rx_bytes
                } else {
                    current_rx
                };
                let d_tx = if current_tx >= prev.tx_bytes {
                    current_tx - prev.tx_bytes
                } else {
                    current_tx
                };
                (d_rx, d_tx)
            }
            None => (current_rx, current_tx),
        };

        let entry = history.daily.entry(today_key.clone()).or_default();
        entry.rx_bytes += delta_rx;
        entry.tx_bytes += delta_tx;

        history.last_snapshot.insert(
            iface.name.clone(),
            ByteCounters {
                rx_bytes: current_rx,
                tx_bytes: current_tx,
            },
        );
    }

    if let Err(error) = usage::save_usage(&history) {
        eprintln!("Warning: could not save usage history: {error}");
    }

    summarize(&history, &today_key, &month_prefix)
}

/// Sums daily usage counters into today, current month, and all-time totals.
///
/// # Arguments
///
/// * `history` - Loaded usage history whose [`UsageHistory::daily`] map is summed.
/// * `today_key` - Date string formatted as `YYYY-MM-DD`.
/// * `month_prefix` - Month prefix formatted as `YYYY-MM`.
///
/// # Returns
///
/// A [`UsageSummary`] containing the summed counters for each period.
fn summarize(history: &UsageHistory, today_key: &str, month_prefix: &str) -> UsageSummary {
    let mut today = ByteCounters::default();
    let mut month = ByteCounters::default();
    let mut total = ByteCounters::default();

    for (date, counters) in &history.daily {
        total.rx_bytes += counters.rx_bytes;
        total.tx_bytes += counters.tx_bytes;

        if date.starts_with(month_prefix) {
            month.rx_bytes += counters.rx_bytes;
            month.tx_bytes += counters.tx_bytes;
        }

        if date == today_key {
            today.rx_bytes += counters.rx_bytes;
            today.tx_bytes += counters.tx_bytes;
        }
    }

    UsageSummary {
        today,
        month,
        total,
    }
}
