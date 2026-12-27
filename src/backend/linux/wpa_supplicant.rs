use std::{fs, io};

use crate::backend::command::{command_exists, run_command};


const WPA_CONF_PATH: &str = "/tmp/avnm-wpa.conf";

pub fn connect_wifi(interface: &str, ssid: &str, password: &str) -> Result<(), io::Error> {
    let config = run_command("wpa_passphrase", &[ssid, password])?;
    fs::write(WPA_CONF_PATH, config)?;

    let _ = run_command("pkill", &["-f", &format!("wpa_supplicant.*{interface}")]);

    run_command(
        "wpa_supplicant",
        &["-B", "-i", interface, "-c", WPA_CONF_PATH],
    )?;

    request_dhcp(interface)?;

    let _ = fs::remove_file(WPA_CONF_PATH);

    Ok(())
}

fn request_dhcp(interface: &str) -> Result<(), io::Error> {
    if command_exists("dhclient") {
        run_command("dhclient", &[interface])?;
        Ok(())
    } else if command_exists("dhcpcd") {
        run_command("dhcpcd", &[interface])?;
        Ok(())
    } else if command_exists("udhcpc") {
        run_command("udhcpc", &["-i", interface])?;
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            "No DHCP client found (install dhclient, dhcpcd, or udhcpc)",
        ))
    }
}