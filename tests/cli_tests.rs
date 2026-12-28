use avnm::cli::args::{Cli, Commands, DeviceCommands, WifiCommands};

use clap::Parser;

#[test]
fn test_bare_command_is_none() {
    let cli = Cli::try_parse_from(["avnm"]).expect("bare avnm should parse");

    assert!(cli.command.is_none());
}

#[test]
fn test_rejects_unknown_subcommands() {
    let res = Cli::try_parse_from(["avnm", "foo"]);

    assert!(res.is_err());
}

#[test]
fn test_usage_flags() {
    let today = Cli::try_parse_from(["avnm", "usage", "--today"]).expect("should parse --today");
    let month = Cli::try_parse_from(["avnm", "usage", "--month"]).expect("should parse --month");

    assert!(matches!(
        month.command,
        Some(Commands::Usage {
            today: false,
            month: true,
            ..
        })
    ));

    assert!(matches!(
        today.command,
        Some(Commands::Usage {
            today: true,
            month: false,
            ..
        })
    ));
}

#[test]
fn test_wifi_commands() {
    let scan = Cli::try_parse_from(["avnm", "wifi", "scan"]).expect("should parse");
    let connect = Cli::try_parse_from(["avnm", "wifi", "connect"]).expect("should parse");
    let connect_with_ssid =
        Cli::try_parse_from(["avnm", "wifi", "connect", "someone's-wifi"]).expect("should parse");
    let interactive = Cli::try_parse_from(["avnm", "wifi", "interactive"]).expect("should parse");
    let disconnect = Cli::try_parse_from(["avnm", "wifi", "disconnect"]).expect("should parse");
    let saved = Cli::try_parse_from(["avnm", "wifi", "saved"]).expect("should parse");
    let forget_with_ssid = Cli::try_parse_from(["avnm", "wifi", "forget", "someone's-wifi"]).expect("should parse");

    assert!(matches!(
        forget_with_ssid.command,
        Some(Commands::Wifi {  
            command: WifiCommands::Forget { ssid: s }
        })
        if s == "someone's-wifi"
    ));

    assert!(matches!(
        saved.command,
        Some(Commands::Wifi {  
            command: WifiCommands::Saved
        })
    ));

    assert!(matches!(
        disconnect.command,
        Some(Commands::Wifi {  
            command: WifiCommands::Disconnect
        })
    ));

    assert!(matches!(
        interactive.command,
        Some(Commands::Wifi { 
            command: WifiCommands::Interactive
        })
    ));

    assert!(matches!(
        connect_with_ssid.command,
        Some(Commands::Wifi {
            command: WifiCommands::Connect {
                ssid: Some(s)
            }
        })
        if s == "someone's-wifi"
    ));

    assert!(matches!(
        connect.command,
        Some(Commands::Wifi {
            command: WifiCommands::Connect { ssid: None }
        })
    ));

    assert!(matches!(
        scan.command,
        Some(Commands::Wifi {
            command: WifiCommands::Scan { .. }
        })
    ));
}

#[test]
fn test_device_commands() {
    let cli = Cli::try_parse_from(["avnm", "device", "list"]).expect("should parse");

    assert!(matches!(
        cli.command,
        Some(Commands::Device {
            command: DeviceCommands::List
        })
    ));
}
