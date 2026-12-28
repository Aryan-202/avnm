//! Persistent user configuration stored in `avnm/settings.toml`.
//!
//! Exports [`crate::storage::settings::Settings`], [`crate::storage::settings::load_settings`],
//! and [`crate::storage::settings::save_wifi_interface_preference`].

use serde::{Deserialize, Serialize};
use std::{env, fs, io, path::PathBuf};

/// Resolves the path to `avnm/settings.toml` under `XDG_CONFIG_HOME` or `$HOME/.config`.
///
/// # Returns
///
/// The full [`PathBuf`] pointing to `settings.toml`.
///
/// # Errors
///
/// Returns an [`io::Error`] with [`io::ErrorKind::NotFound`] if `XDG_CONFIG_HOME` is unset and
/// `HOME` is not set.
fn settings_path() -> io::Result<PathBuf> {
    let config_dir = match env::var_os("XDG_CONFIG_HOME") {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(
            env::var_os("HOME")
                .ok_or_else(|| io::Error::new(io::ErrorKind::NotFound, "HOME is not set"))?,
        )
        .join(".config"),
    };

    Ok(config_dir.join("avnm").join("settings.toml"))
}

/// Persisted user settings for `avnm`.
#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    /// Preferred default Wi-Fi interface name, if configured.
    pub wifi_interface: Option<String>,
}

/// Loads user settings from `settings.toml`.
///
/// # Returns
///
/// The deserialized [`Settings`], or [`Settings::default`] if the path cannot be resolved, the
/// file cannot be read, or TOML parsing fails.
///
/// # Side Effects
///
/// Reads environment variables (`XDG_CONFIG_HOME` or `HOME`) and reads `settings.toml` from disk.
pub fn load_settings() -> Settings {
    let Ok(path) = settings_path() else {
        return Settings::default();
    };

    let Ok(content) = fs::read_to_string(path) else {
        return Settings::default();
    };

    toml::from_str(&content).unwrap_or_default()
}

/// Saves the preferred default Wi-Fi interface name to `settings.toml`.
///
/// Creates parent directories if they do not exist, loads existing settings first so other fields
/// are preserved, updates [`Settings::wifi_interface`], and writes pretty-printed TOML.
///
/// # Arguments
///
/// * `interface` - Name of the Wi-Fi interface to store as the default.
///
/// # Returns
///
/// `Ok(())` when the updated settings file is written successfully.
///
/// # Errors
///
/// Returns an [`io::Error`] if the settings path cannot be determined, creating parent
/// directories fails, TOML serialization fails ([`io::ErrorKind::InvalidData`]), or writing the
/// file fails.
///
/// # Side Effects
///
/// Creates directories as needed and writes `settings.toml` to disk.
pub fn save_wifi_interface_preference(interface: &str) -> Result<(), io::Error> {
    let path = settings_path()?;

    // Create ~/.config/avnm/ if it doesn't exist yet
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    // Load existing settings so it doesn't overwrite other preferences later
    let mut settings = load_settings();
    settings.wifi_interface = Some(interface.to_string());

    // Convert struct -> TOML string and write to disk
    let toml_string = toml::to_string_pretty(&settings)
        .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

    fs::write(path, toml_string)
}
