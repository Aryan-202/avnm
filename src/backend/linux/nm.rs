use std::io;

use crate::backend::command::run_command;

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