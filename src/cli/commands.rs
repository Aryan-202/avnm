use crate::{
    backend,
    cli::{
        args::{Commands, DeviceCommands, HotspotCommands, WifiCommands},
        interactive, output,
    },
    network::{self, InterfaceKind, OperationalState},
    storage,
};

pub fn run(command: Commands) {
    match command {
        Commands::Device {
            command: DeviceCommands::List,
        } => handle_device_list(),

        Commands::Wifi {
            command: WifiCommands::Scan,
        } => handle_wifi_scan(),

        Commands::Wifi {
            command: WifiCommands::Connect { ssid: Some(ssid) },
        } => handle_wifi_connect(&ssid),

        Commands::Wifi {
            command: WifiCommands::Connect { ssid: None },
        }
        | Commands::Wifi {
            command: WifiCommands::Interactive,
        } => handle_wifi_scan_and_connect(),

        Commands::Wifi {
            command: WifiCommands::Disconnect,
        } => handle_wifi_disconnect(),

        Commands::Wifi {
            command: WifiCommands::Saved,
        } => handle_wifi_saved(),

        Commands::Wifi {
            command: WifiCommands::Forget { ssid },
        } => handle_wifi_forget(&ssid),

        Commands::Hotspot {
            command: HotspotCommands::Start { ssid, password },
        } => handle_hotspot_start(&ssid, password),

        Commands::Hotspot {
            command: HotspotCommands::Stop,
        } => handle_hotspot_stop(),

        Commands::Hotspot {
            command: HotspotCommands::Status,
        } => handle_hotspot_status(),

        Commands::Status {} => handle_status(),

        Commands::Doctor {} => handle_doctor(),

        Commands::Usage {
            today,
            month,
            daemon,
            install_service,
            uninstall_service,
        } => handle_usage(today, month, daemon, install_service, uninstall_service),
    }
}

fn handle_device_list() {
    let interfaces = match network::list_interfaces() {
        Ok(list) => list,
        Err(error) => {
            eprintln!("Failed to list interfaces: {error}");
            return;
        }
    };

    for interface in &interfaces {
        let mac = interface.mac_address.as_deref().unwrap_or("N/A");
        let mtu = interface.mtu.map_or("N/A".to_string(), |v| v.to_string());
        let rx_b = interface
            .rx_bytes
            .map_or("N/A".to_string(), output::format_bytes);
        let tx_b = interface
            .tx_bytes
            .map_or("N/A".to_string(), output::format_bytes);
        let ipv4 = output::format_ips(&interface.ipv4);
        let ipv6 = output::format_ips(&interface.ipv6);

        println!(
            "{} ({:?}) - {:?} | MAC: {} | MTU: {} | received: {} | transferred: {} | ipv4: {}, ipv6: {}",
            interface.name, interface.kind, interface.state, mac, mtu, rx_b, tx_b, ipv4, ipv6
        );
    }

    let wifi_ifaces: Vec<String> = interfaces
        .iter()
        .filter(|iface| iface.kind == InterfaceKind::Wifi)
        .map(|iface| iface.name.clone())
        .collect();

    match interactive::prompt_user_to_select_default_wifi_interface(&wifi_ifaces) {
        Ok(Some(selected)) => {
            if let Err(error) = storage::settings::save_wifi_interface_preference(&selected) {
                eprintln!("Warning: could not save default Wi-Fi interface: {error}");
            } else {
                println!("Saved default Wi-Fi interface: {selected}");
            }
        }
        Ok(None) => println!("No Wi-Fi interfaces available to set as default."),
        Err(error) => eprintln!("Failed to select interface: {error}"),
    }
}

fn handle_wifi_scan() {
    let Some(iface) = resolve_wifi_interface() else {
        return;
    };

    match backend::linux::nm::live_wifi_scan(&iface) {
        Ok(networks) if networks.is_empty() => {
            println!("No Wi-Fi networks found on {iface}.");
        }
        Ok(networks) => {
            for net in networks {
                println!(
                    "{} | Signal: {}% | Security: {}",
                    net.ssid, net.signal, net.security
                );
            }
        }
        Err(error) => eprintln!("Failed to scan Wi-Fi on {iface}: {error}"),
    }
}

fn handle_status() {
    let interfaces = match network::list_interfaces() {
        Ok(list) => list,
        Err(error) => {
            eprintln!("Failed to tell current status: {error}");
            return;
        }
    };

    let active: Vec<_> = interfaces
        .into_iter()
        .filter(|i| i.state == OperationalState::Up && i.kind != InterfaceKind::Loopback)
        .collect();

    if active.is_empty() {
        println!("You are offline");
        return;
    }

    for interface in active {
        let ipv4 = output::format_ips(&interface.ipv4);
        let rx_b = interface
            .rx_bytes
            .map_or("N/A".to_string(), output::format_bytes);
        let tx_b = interface
            .tx_bytes
            .map_or("N/A".to_string(), output::format_bytes);

        println!("Connected: {} ({:?})", interface.name, interface.kind);
        println!("  IPv4: {ipv4}");
        println!("  Data: received: {rx_b} | transferred: {tx_b}");
    }
}

fn handle_doctor() {
    let tools = [
        "nethogs",
        "nmcli",
        "iw",
        "wpa_supplicant",
        "hostapd",
        "dnsmasq",
    ];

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

    if crate::usage::daemon::is_service_active() {
        println!("[OK]      avnm-usage.service is active");
    } else {
        println!(
            "[INFO]    avnm-usage.service is not active (run: sudo avnm usage --install-service)"
        );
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

    let chosen = match interactive::prompt_user_to_select_default_wifi_interface(&wifi_ifaces) {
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

fn handle_wifi_connect(ssid: &str) {
    let Some(iface) = resolve_wifi_interface() else {
        return;
    };

    let saved_profiles = backend::linux::nm::list_saved_wifi().unwrap_or_default();
    let is_saved = saved_profiles.iter().any(|name| name == ssid);

    if is_saved {
        println!("'{ssid}' is saved — connecting directly on {iface}...");
        match backend::linux::nm::connect_saved_wifi(&iface, ssid) {
            Ok(()) => {
                println!("Connected to '{ssid}' on {iface}!");
                return;
            }
            Err(error) => {
                eprintln!("Saved profile failed ({error}). Asking for password instead...");
            }
        }
    }

    let password = match interactive::prompt_wifi_password(ssid) {
        Ok(pw) => pw,
        Err(error) => {
            eprintln!("Failed to read password: {error}");
            return;
        }
    };

    println!("Connecting to '{ssid}' on {iface}...");
    match backend::linux::nm::connect_wifi(&iface, ssid, &password) {
        Ok(()) => println!("Connected to '{ssid}' on {iface}!"),
        Err(error) => eprintln!("Failed to connect: {error}"),
    }
}

fn handle_wifi_disconnect() {
    let Some(iface) = resolve_wifi_interface() else {
        return;
    };

    println!("Disconnecting {iface}...");
    match backend::linux::nm::disconnect(&iface) {
        Ok(()) => println!("Disconnected from {iface}!"),
        Err(error) => eprintln!("Failed to disconnect {iface}: {error}"),
    }
}

fn handle_wifi_scan_and_connect() {
    let Some(iface) = resolve_wifi_interface() else {
        return;
    };

    match crate::tui::wifi_picker::pick_wifi_live(&iface) {
        Ok(Some(ssid)) => handle_wifi_connect(&ssid),
        Ok(None) => println!("Cancelled."),
        Err(error) => eprintln!("TUI error: {error}"),
    }
}

fn handle_wifi_saved() {
    match backend::linux::nm::list_saved_wifi() {
        Ok(profiles) if profiles.is_empty() => {
            println!("No saved Wi-Fi profiles found.");
        }
        Ok(profiles) => {
            println!("Saved Wi-Fi profiles:");
            for name in profiles {
                println!("  - {name}");
            }
        }
        Err(error) => eprintln!("Failed to list saved Wi-Fi profiles: {error}"),
    }
}

fn handle_wifi_forget(ssid: &str) {
    match backend::linux::nm::forget_wifi(ssid) {
        Ok(()) => println!("Forgot saved Wi-Fi profile '{ssid}'."),
        Err(error) => eprintln!("Failed to forget '{ssid}': {error}"),
    }
}

fn handle_hotspot_start(ssid: &str, password: Option<String>) {
    let Some(iface) = resolve_wifi_interface() else {
        return;
    };

    let pw = match password {
        Some(p) => p,
        None => match interactive::prompt_wifi_password(ssid) {
            Ok(p) => p,
            Err(error) => {
                eprintln!("Failed to read password: {error}");
                return;
            }
        },
    };

    if pw.len() < 8 {
        eprintln!("Hotspot password must be at least 8 characters.");
        return;
    }

    println!("Starting hotspot '{ssid}' on {iface}...");
    match backend::linux::nm::start_hotspot(&iface, ssid, &pw) {
        Ok(()) => println!("Hotspot '{ssid}' is live on {iface}!"),
        Err(error) => eprintln!("Failed to start hotspot: {error}"),
    }
}

fn handle_hotspot_stop() {
    match backend::linux::nm::stop_hotspot() {
        Ok(()) => println!("Hotspot stopped."),
        Err(error) => eprintln!("Failed to stop hotspot (is it running?): {error}"),
    }
}

fn handle_hotspot_status() {
    match backend::linux::nm::hotspot_status() {
        Ok(Some(device)) => {
            println!("Hotspot is ACTIVE on {device}.");
        }
        Ok(None) => println!("Hotspot is not running."),
        Err(error) => eprintln!("Failed to check hotspot status: {error}"),
    }
}

fn handle_usage(
    today: bool,
    month: bool,
    daemon: bool,
    install_service: bool,
    uninstall_service: bool,
) {
    if uninstall_service {
        match crate::usage::daemon::uninstall_systemd_service() {
            Ok(()) => println!("Stopped and removed avnm-usage.service."),
            Err(error) => {
                eprintln!("Failed to uninstall service (try running with sudo): {error}");
            }
        }
        return;
    }

    if daemon {
        let iface = std::env::var("AVNM_INTERFACE")
            .ok()
            .or_else(resolve_wifi_interface);
        let Some(iface) = iface else {
            eprintln!("No Wi-Fi interface found for usage daemon.");
            return;
        };
        crate::usage::daemon::run_collector(&iface);
        return;
    }

    if install_service {
        let Some(iface) = resolve_wifi_interface() else {
            return;
        };
        match crate::usage::daemon::install_systemd_service(&iface) {
            Ok(()) => println!("Installed and started avnm-usage.service for {iface}!"),
            Err(error) => {
                eprintln!("Failed to install service (try running with sudo): {error}");
            }
        }
        return;
    }

    if month {
        if let Err(error) = crate::tui::monthly_usage::show_monthly_apps_tui() {
            eprintln!("Monthly usage TUI error: {error}");
        }
        return;
    }

    if today {
        let interfaces = match network::list_interfaces() {
            Ok(list) => list,
            Err(error) => {
                eprintln!("Failed to read network interfaces: {error}");
                return;
            }
        };
        let summary = crate::usage::record_and_summarize(&interfaces);
        let total = output::format_bytes(summary.today.rx_bytes + summary.today.tx_bytes);
        let rx = output::format_bytes(summary.today.rx_bytes);
        let tx = output::format_bytes(summary.today.tx_bytes);
        println!("Today      Total: {total:<10} (↓ {rx} | ↑ {tx})");
        return;
    }

    // Default: live real-time sparkline & per-app dashboard
    let Some(iface) = resolve_wifi_interface() else {
        return;
    };
    if let Err(error) = crate::tui::usage_dashboard::run_usage_dashboard(&iface) {
        eprintln!("Usage dashboard error: {error}");
    }
}

pub fn handle_dashboard() {
    let Some(iface) = resolve_wifi_interface() else {
        return;
    };

    match crate::tui::dashboard::run_dashboard(&iface) {
        Ok(crate::tui::dashboard::DashboardAction::ConnectWifi(ssid)) => {
            handle_wifi_connect(&ssid);
        }
        Ok(crate::tui::dashboard::DashboardAction::Quit) => {}
        Err(error) => eprintln!("Dashboard error: {error}"),
    }
}
