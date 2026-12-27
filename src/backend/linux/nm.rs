use std::io;

use crate::backend::command::run_command;

pub struct ScannedNetwork {
    pub ssid: String,
    pub signal: String,
    pub security: String,
}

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

pub fn forget_wifi(ssid: &str) -> Result<(), io::Error> {
    run_command("nmcli", &["connection", "delete", ssid])?;
    Ok(())
}

pub fn connect_saved_wifi(interface: &str, ssid: &str) ->Result<(), io::Error> {
    let output = run_command("nmcli", &["connection", "up", ssid, "ifname", interface])?;

    if output.contains("successfully activated") {
        Ok(())
    } else {
        Err(io::Error::new(io::ErrorKind::Other, format!("Unexpected output: {output}")))
    }
}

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

pub fn stop_hotspot() -> Result<(), io::Error> {
    run_command("nmcli", &["connection", "down", "Hotspot"])?;
    Ok(())
}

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