//! Wrapper around NetworkManager's `nmcli` utility for Wi-Fi and hotspot management.
//!
//! Exports [`crate::backend::linux::nm::ScannedNetwork`],
//! [`crate::backend::linux::nm::connect_wifi`], [`crate::backend::linux::nm::disconnect`],
//! [`crate::backend::linux::nm::live_wifi_scan`], [`crate::backend::linux::nm::list_saved_wifi`],
//! [`crate::backend::linux::nm::forget_wifi`], [`crate::backend::linux::nm::connect_saved_wifi`],
//! [`crate::backend::linux::nm::start_hotspot`], [`crate::backend::linux::nm::stop_hotspot`], and
//! [`crate::backend::linux::nm::hotspot_status`].

use std::io;

use crate::backend::command::run_command;

/// Wi-Fi network entry returned by `nmcli dev wifi list`.
pub struct ScannedNetwork {
    /// Network SSID reported by `nmcli`.
    pub ssid: String,
    /// Signal strength value reported by `nmcli`, or `"?"` if missing.
    pub signal: String,
    /// Security mode reported by `nmcli`, or `"Open"` if empty or missing.
    pub security: String,
}

/// Connects a wireless interface to a Wi-Fi network using `nmcli`.
///
/// # Arguments
///
/// * `interface` - Wireless interface name passed to `ifname`.
/// * `ssid` - Target Wi-Fi network SSID.
/// * `password` - Password supplied for the network connection.
///
/// # Returns
///
/// `Ok(())` when `nmcli` output contains `"successfully activated"`.
///
/// # Errors
///
/// Returns an [`io::Error`] if `nmcli` fails to run or exits non-zero, or an [`io::Error`] with
/// [`io::ErrorKind::Other`] if the output does not contain `"successfully activated"`.
///
/// # Side Effects
///
/// Spawns `nmcli dev wifi connect` and modifies active NetworkManager connections.
pub fn connect_wifi(interface: &str, ssid: &str, password: &str) -> Result<(), io::Error> {
    let output = run_command(
        "nmcli",
        &[
            "dev",
            "wifi",
            "connect",
            ssid,
            "password",
            password,
            "ifname",
            interface,
        ],
    )?;

    if output.contains("successfully activated") {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Other,
            format!("Unexpected nmcli output: {output}"),
        ))
    }
}

/// Disconnects the specified network interface using `nmcli`.
///
/// # Arguments
///
/// * `interface` - Name of the network interface to disconnect.
///
/// # Returns
///
/// `Ok(())` when `nmcli` output contains `"successfully disconnected"`.
///
/// # Errors
///
/// Returns an [`io::Error`] if `nmcli` fails to run or exits non-zero, or an [`io::Error`] with
/// [`io::ErrorKind::Other`] if the output does not contain `"successfully disconnected"`.
///
/// # Side Effects
///
/// Spawns `nmcli dev disconnect` and disconnects the interface in NetworkManager.
pub fn disconnect(interface: &str) -> Result<(), io::Error> {
    let output = run_command("nmcli", &["dev", "disconnect", interface])?;

    if output.contains("successfully disconnected") {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Other,
            format!("Unexpected nmcli output: {output}"),
        ))
    }
}

/// Performs a fresh Wi-Fi scan on the given interface using `nmcli`.
///
/// Invokes `nmcli -t -f SSID,SIGNAL,SECURITY dev wifi list ifname <interface> --rescan yes`.
/// Lines with an empty SSID are skipped. Missing signal values default to `"?"`, and empty or
/// missing security fields default to `"Open"`.
///
/// # Arguments
///
/// * `interface` - Wireless interface name passed to `ifname`.
///
/// # Returns
///
/// A vector of [`ScannedNetwork`] entries parsed from `nmcli` output.
///
/// # Errors
///
/// Returns an [`io::Error`] if executing `nmcli` fails or exits with a non-zero status code.
///
/// # Side Effects
///
/// Spawns `nmcli` with `--rescan yes`, triggering a radio scan via NetworkManager.
pub fn live_wifi_scan(interface: &str) -> Result<Vec<ScannedNetwork>, io::Error> {
    // --rescan yes forces NetworkManager to do a fresh radio scan instead of returning cached results
    let output = run_command(
        "nmcli",
        &[
            "-t",
            "-f",
            "SSID,SIGNAL,SECURITY",
            "dev",
            "wifi",
            "list",
            "ifname",
            interface,
            "--rescan",
            "yes",
        ],
    )?;

    let mut networks = Vec::new();

    for line in output.lines() {
        let mut parts = line.splitn(3, ':');
        let ssid = parts.next().unwrap_or("").trim();
        if ssid.is_empty() {
            continue; // skip hidden networks
        }

        let signal = parts.next().unwrap_or("?").trim().to_string();
        let security = parts.next().unwrap_or("Open").trim().to_string();

        networks.push(ScannedNetwork {
            ssid: ssid.to_string(),
            signal,
            security: if security.is_empty() {
                "Open".to_string()
            } else {
                security
            },
        });
    }

    Ok(networks)
}

/// Lists saved NetworkManager Wi-Fi connection profile names.
///
/// Queries `nmcli -t -f NAME,TYPE connection show` and retains entries whose type (after the
/// last `:`) equals `"802-11-wireless"`.
///
/// # Returns
///
/// A vector of saved Wi-Fi connection profile names.
///
/// # Errors
///
/// Returns an [`io::Error`] if executing `nmcli` fails or exits with a non-zero status code.
///
/// # Side Effects
///
/// Spawns the external `nmcli` command.
pub fn list_saved_wifi() -> Result<Vec<String>, io::Error> {
    let output = run_command("nmcli", &["-t", "-f", "NAME,TYPE", "connection", "show"])?;
    let mut saved = Vec::new();

    for line in output.lines() {
        if let Some((name, conn_type)) = line.rsplit_once(':') {
            if conn_type.trim() == "802-11-wireless" {
                saved.push(name.to_string());
            }
        }
    }

    Ok(saved)
}

/// Deletes a saved NetworkManager connection profile by name.
///
/// # Arguments
///
/// * `ssid` - Connection profile name passed to `nmcli connection delete`.
///
/// # Returns
///
/// `Ok(())` if `nmcli` exits with a zero status code.
///
/// # Errors
///
/// Returns an [`io::Error`] if executing `nmcli` fails or exits with a non-zero status code.
///
/// # Side Effects
///
/// Spawns `nmcli connection delete` and removes the stored NetworkManager profile.
pub fn forget_wifi(ssid: &str) -> Result<(), io::Error> {
    run_command("nmcli", &["connection", "delete", ssid])?;
    Ok(())
}

/// Activates an existing saved NetworkManager Wi-Fi profile on an interface.
///
/// # Arguments
///
/// * `interface` - Wireless interface name passed to `ifname`.
/// * `ssid` - Saved connection profile name passed to `nmcli connection up`.
///
/// # Returns
///
/// `Ok(())` when `nmcli` output contains `"successfully activated"`.
///
/// # Errors
///
/// Returns an [`io::Error`] if `nmcli` fails to run or exits non-zero, or an [`io::Error`] with
/// [`io::ErrorKind::Other`] if the output does not contain `"successfully activated"`.
///
/// # Side Effects
///
/// Spawns `nmcli connection up` and modifies active NetworkManager connections.
pub fn connect_saved_wifi(interface: &str, ssid: &str) ->Result<(), io::Error> {
    let output = run_command("nmcli", &["connection", "up", ssid, "ifname", interface])?;

    if output.contains("successfully activated") {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::Other, format!("Unexpected output: {output}")))
    }
}

/// Starts a Wi-Fi hotspot on the specified interface using `nmcli`.
///
/// # Arguments
///
/// * `interface` - Wireless interface name passed to `ifname`.
/// * `ssid` - SSID broadcast by the hotspot.
/// * `password` - Password configured for the hotspot.
///
/// # Returns
///
/// `Ok(())` when `nmcli` output contains `"successfully activated"`.
///
/// # Errors
///
/// Returns an [`io::Error`] if `nmcli` fails to run or exits non-zero, or an [`io::Error`] with
/// [`io::ErrorKind::Other`] if the output does not contain `"successfully activated"`.
///
/// # Side Effects
///
/// Spawns `nmcli dev wifi hotspot` and activates a hotspot connection in NetworkManager.
pub fn start_hotspot(interface: &str, ssid: &str, password: &str) -> Result<(), io::Error> {
    let output = run_command(
        "nmcli",
        &[
            "dev",
            "wifi",
            "hotspot",
            "ifname",
            interface,
            "ssid",
            ssid,
            "password",
            password,
        ],
    )?;

    if output.contains("successfully activated") {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Other,
            format!("Unexpected nmcli output: {output}"),
        ))
    }
}

/// Stops the NetworkManager connection named `"Hotspot"`.
///
/// # Returns
///
/// `Ok(())` if `nmcli` exits with a zero status code.
///
/// # Errors
///
/// Returns an [`io::Error`] if executing `nmcli connection down Hotspot` fails or exits with a
/// non-zero status code.
///
/// # Side Effects
///
/// Spawns `nmcli connection down Hotspot` and deactivates the hotspot connection.
pub fn stop_hotspot() -> Result<(), io::Error> {
    run_command("nmcli", &["connection", "down", "Hotspot"])?;
    Ok(())
}

/// Checks whether the `"Hotspot"` NetworkManager connection is currently active.
///
/// Queries `nmcli -t -f NAME,DEVICE connection show --active` and splits each line at the last
/// `:` to locate an entry whose name equals `"Hotspot"`.
///
/// # Returns
///
/// `Ok(Some(device))` with the active device name if `"Hotspot"` is active, or `Ok(None)`
/// otherwise.
///
/// # Errors
///
/// Returns an [`io::Error`] if executing `nmcli` fails or exits with a non-zero status code.
///
/// # Side Effects
///
/// Spawns the external `nmcli` command.
pub fn hotspot_status() -> Result<Option<String>, io::Error> {
    let output = run_command(
        "nmcli",
        &["-t", "-f", "NAME,DEVICE", "connection", "show", "--active"],
    )?;

    for line in output.lines() {
        if let Some((name, device)) = line.rsplit_once(':') {
            if name == "Hotspot" {
                return Ok(Some(device.to_string()));
            }
        }
    }

    Ok(None)
}