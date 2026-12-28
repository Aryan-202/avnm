//! Persistent storage for interface and per-application byte usage history.
//!
//! Exports [`crate::storage::usage::ByteCounters`], [`crate::storage::usage::UsageHistory`],
//! [`crate::storage::usage::load_usage`], and [`crate::storage::usage::save_usage`].

use std::{collections::BTreeMap, fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};

/// Cumulative received and transmitted byte counters.
#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ByteCounters {
    /// Total received bytes.
    pub rx_bytes: u64,
    /// Total transmitted bytes.
    pub tx_bytes: u64,
}

/// Persisted usage history stored in `/var/lib/avnm/usage.toml`.
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct UsageHistory {
    /// Last raw kernel counters per interface
    pub last_snapshot: BTreeMap<String, ByteCounters>,
    /// Daily interface totals keyed by "YYYY-MM-DD"
    pub daily: BTreeMap<String, ByteCounters>,
    /// Monthly per-app totals: "YYYY-MM" -> (app_name -> ByteCounters)
    pub monthly_apps: BTreeMap<String, BTreeMap<String, ByteCounters>>,
}

/// Returns the shared filesystem path `/var/lib/avnm/usage.toml`.
fn usage_path() -> PathBuf {
    // Shared path so both the root daemon and your normal user CLI read the same file
    PathBuf::from("/var/lib/avnm/usage.toml")
}

/// Loads [`UsageHistory`] from `/var/lib/avnm/usage.toml`.
///
/// # Returns
///
/// The deserialized [`UsageHistory`], or [`UsageHistory::default`] if the file cannot be read or
/// fails to parse as TOML.
///
/// # Side Effects
///
/// Reads `/var/lib/avnm/usage.toml` from disk.
pub fn load_usage() -> UsageHistory {
    let Ok(content) = fs::read_to_string(usage_path()) else {
        return UsageHistory::default();
    };
    toml::from_str(&content).unwrap_or_default()
}

/// Writes [`UsageHistory`] as pretty-printed TOML to `/var/lib/avnm/usage.toml`.
///
/// Creates parent directories if they do not exist.
///
/// # Arguments
///
/// * `history` - Usage history record to persist.
///
/// # Returns
///
/// `Ok(())` when the file is written successfully.
///
/// # Errors
///
/// Returns an [`io::Error`] if creating parent directories fails, TOML serialization fails
/// ([`io::ErrorKind::InvalidData`]), or writing the file fails.
///
/// # Side Effects
///
/// Creates `/var/lib/avnm` if missing and overwrites `/var/lib/avnm/usage.toml`.
pub fn save_usage(history: &UsageHistory) -> io::Result<()> {
    let path = usage_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let toml_string = toml::to_string_pretty(history)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(path, toml_string)
}
