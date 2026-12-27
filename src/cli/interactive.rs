use std::io;

use dialoguer::{Password, Select, theme::ColorfulTheme};

pub fn prompt_user_to_select_default_wifi_interface(interfaces: &[String]) -> io::Result<Option<String>> {
    match interfaces.len() {
        0 => Ok(None),
        1 => Ok(Some(interfaces[0].clone())),
        _ => {
            let selection = Select::with_theme(&ColorfulTheme::default())
            .with_prompt("Select default wifi interface")
            .items(interfaces)
            .default(0)
            .interact()
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;

        Ok(Some(interfaces[selection].clone()))
        }
    }
}

pub fn prompt_wifi_password(ssid: &str) -> io::Result<String> {
    Password::with_theme(&ColorfulTheme::default())
        .with_prompt(format!("Enter password for '{ssid}'"))
        .interact()
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))
}