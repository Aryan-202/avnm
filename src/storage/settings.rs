use std::{env, fs, io, path::PathBuf};
use serde::{Serialize, Deserialize};

fn settings_path() -> io::Result<PathBuf> {
    let config_dir = match env::var_os("XDG_CONFIG_HOME") {
        Some(path) => PathBuf::from(path),
        None => PathBuf::from(env::var_os("HOME").ok_or_else(|| {
            io::Error::new(io::ErrorKind::NotFound, "HOME is not set")
        })?)
        .join(".config"),
    };

    Ok(config_dir.join("avnm").join("settings.toml"))
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct Settings {
    pub wifi_interface: Option<String>
}

pub fn load_settings() -> Settings {
    let Ok(path) = settings_path() else {
        return Settings::default();
    };

    let Ok(content) = fs::read_to_string(path) else {
        return Settings::default();
    };

    toml::from_str(&content).unwrap_or_default()
}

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