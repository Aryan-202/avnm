use std::{collections::BTreeMap, env, fs, io, path::PathBuf};

use serde::{Deserialize, Serialize};

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct ByteCounters {
    pub rx_bytes: u64,
    pub tx_bytes: u64,
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct UsageHistory {
    /// Last raw kernel counters per interface (used to compute deltas)
    pub last_snapshot: BTreeMap<String, ByteCounters>,
    /// Daily totals keyed by "YYYY-MM-DD"
    pub daily: BTreeMap<String, ByteCounters>,
}

fn usage_path() -> io::Result<PathBuf> {
    let config_dir = match env::var_os("XDG_CONFIG_HOME") {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(
            env::var_os("HOME")
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?,
        )
        .join(".config"),
    };

    Ok(config_dir.join("avnm").join("usage.toml"))
}

pub fn load_usage() -> UsageHistory {
    let Ok(path) = usage_path() else {
        return UsageHistory::default();
    };
    let Ok(content) = fs::read_to_string(path) else {
        return UsageHistory::default();
    };
    toml::from_str(&content).unwrap_or_default()
}

pub fn save_usage(history: &UsageHistory) -> io::Result<()> {
    let path = usage_path()?;
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let toml_string = toml::to_string_pretty(history)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;
    fs::write(path, toml_string)
}