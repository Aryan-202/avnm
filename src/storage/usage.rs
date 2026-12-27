use std::{collections::BTreeMap, fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Clone, Serialize, Deserialize)]
pub struct ByteCounters {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct UsageHistory {
    /// Last raw kernel counters per interface
    pub last_snapshot: BTreeMap<String, ByteCounters>,
    /// Daily interface totals keyed by "YYYY-MM-DD"
    pub daily: BTreeMap<String, ByteCounters>,
    /// Monthly per-app totals: "YYYY-MM" -> (app_name -> ByteCounters)
    pub monthly_apps: BTreeMap<String, BTreeMap<String, ByteCounters>>,
}

fn usage_path() -> PathBuf {
    // Shared path so both the root daemon and your normal user CLI read the same file
    PathBuf::from("/var/lib/avnm/usage.toml")
}

pub fn load_usage() -> UsageHistory {
    let Ok(content) = fs::read_to_string(usage_path()) else {
        return UsageHistory::default();
    };
    toml::from_str(&content).unwrap_or_default()
}

pub fn save_usage(history: &UsageHistory) -> io::Result<()> {
    let path = usage_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let toml_string = toml::to_string_pretty(history)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(path, toml_string)
}