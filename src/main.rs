use clap::{Parser, Subcommand};

use crate::network::{InterfaceKind, OperationalState};

pub mod backend;
pub mod cli;
pub mod network;
pub mod storage;
pub mod wifi;

#[derive(Parser, Debug)]
#[command(name = "avnm", version, about, long_about = None)]
struct Cli {
    #[arg(short, long, global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand, Debug)]
enum DeviceCommands {
    List,
}

#[derive(Subcommand, Debug)]
enum WifiCommands {
    Scan,
}

#[derive(Subcommand, Debug)]
enum Commands {
    /// Show current network and connection status
    Status {},

    Device {
        #[command(subcommand)]
        command: DeviceCommands,
    },

    Wifi {
        #[command(subcommand)]
        command: WifiCommands,
    },

    Hotspot {},

    Usage {},

    // Run health checks
    Doctor {},
}

fn format_bytes(bytes: u64) -> String {
    const KIB: f64 = 1024.0;
    const MIB: f64 = KIB * 1024.0;
    const GIB: f64 = MIB * 1024.0;

    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GiB", b / GIB)
    } else if b >= MIB {
        format!("{:.2} MiB", b / MIB)
    } else if b >= KIB {
        format!("{:.2} KiB", b / KIB)
    } else {
        format!("{bytes} B")
    }
}

fn resolve_wifi_interface() -> Option<String> {
    let interfaces = match network::list_interfaces() {
        Ok(list) => list,
        Err(error) => {
            eprintln!("Failed to list interfaces: {error}");
            return None;
        }
    };

    let wifi_ifaces: Vec<String> = interfaces
        .into_iter()
        .filter(|iface| iface.kind == InterfaceKind::Wifi)
        .map(|iface| iface.name)
        .collect();

    if wifi_ifaces.is_empty() {
        eprintln!("No wifi interface found");
        return None;
    }

    let settings = storage::settings::load_settings();
    if let Some(saved) = settings.wifi_interface {
        if wifi_ifaces.contains(&saved) {
            return Some(saved);
        }
        eprintln!("Saved interface '{saved}' not found. Please pick another one.");
    }

    let chosen = match cli::interactive::prompt_user_to_select_default_wifi_interface(&wifi_ifaces)
    {
        Ok(Some(name)) => name,
        Ok(None) => return None,
        Err(e) => {
            eprintln!("Failed to select interface: {e}");
            return None;
        }
    };

    if let Err(error) = storage::settings::save_wifi_interface_preference(&chosen) {
        eprintln!("Warning: could not save default Wi-Fi interface: {error}");
    }

    Some(chosen)
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Device {
            command: DeviceCommands::List,
        } => match network::list_interfaces() {
            Ok(interfaces) => {
                for interface in &interfaces {
                    let mac = interface.mac_address.as_deref().unwrap_or("N/A");
                    let mtu = interface.mtu.map_or("N/A".to_string(), |v| v.to_string());
                    let rx_b = interface.rx_bytes.map_or("N/A".to_string(), format_bytes);
                    let tx_b = interface.tx_bytes.map_or("N/A".to_string(), format_bytes);

                    let ipv4 = if interface.ipv4.is_empty() {
                        "N/A".to_string()
                    } else {
                        interface.ipv4.join(", ")
                    };

                    let ipv6 = if interface.ipv6.is_empty() {
                        "N/A".to_string()
                    } else {
                        interface.ipv6.join(", ")
                    };
                    println!(
                        "{} ({:?}) - {:?} | MAC: {} | MTU: {} | received: {} | transferred: {} | ipv4: {}, ipv6: {}",
                        interface.name,
                        interface.kind,
                        interface.state,
                        mac,
                        mtu,
                        rx_b,
                        tx_b,
                        ipv4,
                        ipv6
                    );
                }
                let wifi_ifaces: Vec<String> = interfaces
                    .iter()
                    .filter(|iface| iface.kind == InterfaceKind::Wifi)
                    .map(|iface| iface.name.clone())
                    .collect();

                match cli::interactive::prompt_user_to_select_default_wifi_interface(&wifi_ifaces) {
                    Ok(Some(selected)) => {
                        if let Err(error) =
                            storage::settings::save_wifi_interface_preference(&selected)
                        {
                            eprintln!("Warning: could not save default Wi-Fi interface: {error}");
                        } else {
                            println!("Saved default Wi-Fi interface: {selected}");
                        }
                    }
                    Ok(None) => println!("No Wi-Fi interfaces available to set as default."),
                    Err(error) => eprintln!("Failed to select interface: {error}"),
                }
            }
            Err(error) => {
                eprintln!("Failed to list interfaces: {error}");
            }
        },
        Commands::Wifi {
            command: WifiCommands::Scan,
        } => {
            let Some(iface) = resolve_wifi_interface() else {
                return;
            };

            match backend::linux::iw::scan_wifi(&iface) {
                Ok(networks) => {
                    if networks.is_empty() {
                        println!("No Wi-Fi networks found on {iface}.");
                    } else {
                        for ap in networks {
                            let signal = ap
                                .signal_dbm
                                .map_or("N/A".to_string(), |s| format!("{s:.1} dBm"));
                            let freq = ap
                                .frequency_mhz
                                .map_or("N/A".to_string(), |f| format!("{f} MHz"));

                            println!(
                                "{} | BSSID: {} | Signal: {} | Freq: {}",
                                ap.ssid, ap.bssid, signal, freq
                            );
                        }
                    }
                }
                Err(error) => {
                    eprintln!("Failed to scan Wi-Fi on {iface}: {error}");
                }
            }
        }

        Commands::Status {} => match network::list_interfaces() {
            Ok(interfaces) => {
                let mut wifi = Vec::new();
                for interface in interfaces {
                    if interface.state == OperationalState::Up
                        && interface.kind != InterfaceKind::Loopback
                    {
                        wifi.push(interface);
                    }
                }

                if wifi.is_empty() {
                    println!("You are offline")
                } else {
                    for interface in wifi {
                        let ipv4 = if interface.ipv4.is_empty() {
                            "N/A".to_string()
                        } else {
                            interface.ipv4.join(", ")
                        };

                        let rx_b = interface.rx_bytes.map_or("N/A".to_string(), format_bytes);
                        let tx_b = interface.tx_bytes.map_or("N/A".to_string(), format_bytes);

                        println!("Connected: {} ({:?})", interface.name, interface.kind);
                        println!("  IPv4: {ipv4}");
                        println!("  Data: received: {rx_b} | transferred: {tx_b}");
                    }
                }
            }
            Err(error) => {
                eprintln!("Failed to tell current status: {error}")
            }
        },

        Commands::Doctor {} => {
            let tools = ["iw", "wpa_supplicant", "hostapd", "dnsmasq"];

            match backend::linux::iw::check_ap_sta_support() {
                Ok(true) => println!("[OK]      AP + STA (simultaneous Wi-Fi + Hotspot) supported"),
                Ok(false) => println!("[WARN]    AP + STA not supported on this adapter"),
                Err(error) => println!("[ERROR]   Failed to check AP + STA support: {error}"),
            }

            for tool in tools {
                if backend::command::command_exists(tool) {
                    println!("[OK]      {tool}");
                } else {
                    println!("[MISSING] {tool}");
                }
            }
        }

        _ => {
            println!("the command is not implemented yet")
        }
    }
}
