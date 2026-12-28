//! Interactive terminal prompts built with `dialoguer`.
//!
//! Exports [`crate::cli::interactive::prompt_user_to_select_default_wifi_interface`],
//! [`crate::cli::interactive::prompt_wifi_password`], and
//! [`crate::cli::interactive::select_wifi_network`].

use std::io;

use dialoguer::{Password, Select, theme::ColorfulTheme};

use crate::backend::linux::nm::ScannedNetwork;

/// Prompts the user to choose a default Wi-Fi interface when multiple interfaces exist.
///
/// Returns `Ok(None)` when `interfaces` is empty and `Ok(Some(interfaces[0]))` immediately without
/// prompting when exactly one interface is supplied.
///
/// # Arguments
///
/// * `interfaces` - Slice of candidate Wi-Fi interface names.
///
/// # Returns
///
/// `Ok(Some(name))` with the chosen interface name, or `Ok(None)` if no interfaces are provided.
///
/// # Errors
///
/// Returns an [`io::Error`] with [`io::ErrorKind::Other`] if the `dialoguer` prompt fails.
///
/// # Side Effects
///
/// Displays an interactive selection menu on the terminal when more than one interface is given.
pub fn prompt_user_to_select_default_wifi_interface(
    interfaces: &[String],
) -> io::Result<Option<String>> {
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

/// Prompts the user for a Wi-Fi or hotspot password without echoing input.
///
/// # Arguments
///
/// * `ssid` - Network SSID displayed in the prompt message.
///
/// # Returns
///
/// The password string entered by the user.
///
/// # Errors
///
/// Returns an [`io::Error`] with [`io::ErrorKind::Other`] if reading from the terminal fails.
///
/// # Side Effects
///
/// Displays an interactive password prompt on the terminal.
pub fn prompt_wifi_password(ssid: &str) -> io::Result<String> {
    Password::with_theme(&ColorfulTheme::default())
        .with_prompt(format!("Enter password for '{ssid}'"))
        .interact()
        .map_err(|e| io::Error::new(io::ErrorKind::Other, e))
}

/// Prompts the user to select a Wi-Fi network from a list of scan results.
///
/// Formats each entry as `<ssid>  (<signal>% | <security>)`.
///
/// # Arguments
///
/// * `networks` - Slice of [`ScannedNetwork`] entries to present.
///
/// # Returns
///
/// The SSID of the selected network.
///
/// # Errors
///
/// Returns an [`io::Error`] with [`io::ErrorKind::Other`] if the `dialoguer` prompt fails.
///
/// # Panics
///
/// Indexes `networks` using the index returned by `Select::interact`; panics if `networks` is
/// empty and `interact` returns an index.
///
/// # Side Effects
///
/// Displays an interactive selection menu on the terminal.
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
