use std::io;

use dialoguer::{Password, Select, theme::ColorfulTheme};

use crate::backend::linux::nm::ScannedNetwork;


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

pub fn select_wifi_network(networks: &[ScannedNetwork]) -> io::Result<String> {
    let items: Vec<String> = networks
        .iter()
        .map(|net| format!("{}  ({}% | {})", net.ssid, net.signal, net.security))
        .collect();

    let choice = Select::with_theme(&ColorfulTheme::default())
        .with_prompt("Select a Wi-Fi network")
        .items(&items)
        .default(0)
        .interact()
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;

    Ok(networks[choice].ssid.clone())
}