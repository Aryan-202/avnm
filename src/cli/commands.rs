//! Command dispatch and handler implementations for the `avnm` CLI.
//!
//! Exports [`crate::cli::commands::run`] for executing parsed [`crate::cli::args::Commands`]
//! variants and [`crate::cli::commands::handle_dashboard`] for launching the default tabbed TUI
//! dashboard.

use crate::{
    backend,
    cli::{
        args::{Commands, DeviceCommands, HotspotCommands, WifiCommands},
        interactive, output,
    },
    network::{self, InterfaceKind, OperationalState},
    storage,
};

/// Dispatches a parsed [`Commands`] variant to its corresponding handler function.
///
/// # Arguments
///
/// * `command` - Parsed CLI subcommand to execute.
///
/// # Side Effects
///
/// Delegates to handlers that may inspect sysfs, spawn external commands, read or write
/// configuration and usage files, prompt on stdin/stdout, or open a TUI.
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

/// Lists all network interfaces and prompts the user to save a default Wi-Fi interface.
///
/// # Side Effects
///
/// Reads `/sys/class/net` via [`network::list_interfaces`], prints interface details to stdout,
/// prompts interactively if multiple Wi-Fi interfaces exist, and writes the selected interface to
/// `settings.toml`.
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

/// Scans for Wi-Fi networks on the resolved wireless interface and prints results.
///
/// # Side Effects
///
/// Resolves the Wi-Fi interface (potentially prompting and saving settings), runs
/// [`backend::linux::nm::live_wifi_scan`], and prints scan results or errors to stdout/stderr.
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

/// Prints active non-loopback network interfaces with their IPv4 addresses and byte counters.
///
/// Displays `"You are offline"` when no non-loopback interface reports [`OperationalState::Up`].
///
/// # Side Effects
///
/// Reads interface state via [`network::list_interfaces`] and writes status output to stdout or
/// errors to stderr.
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

/// Runs environment health checks for AP+STA capability, external tools, and the usage service.
///
/// Checks `iw` AP+STA support, tests availability of `nethogs`, `nmcli`, `iw`, `wpa_supplicant`,
/// `hostapd`, and `dnsmasq` via [`backend::command::command_exists`], and reports whether
/// `avnm-usage.service` is active via [`crate::usage::daemon::is_service_active`].
///
/// # Side Effects
///
/// Spawns external commands (`iw`, `which`, `systemctl`) and prints results to stdout.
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

/// Resolves the Wi-Fi interface to use, loading the saved preference or prompting the user.
///
/// Lists wireless interfaces via [`network::list_interfaces`]. If a saved preference exists in
/// `settings.toml` and is currently present, it is returned directly. Otherwise, prompts the user
/// via [`interactive::prompt_user_to_select_default_wifi_interface`] and persists the selection.
///
/// # Returns
///
/// `Some(interface_name)` when a valid Wi-Fi interface is resolved, or `None` if listing fails,
/// no Wi-Fi interfaces exist, or selection is empty/fails.
///
/// # Side Effects
///
/// Reads `/sys/class/net`, loads and potentially updates `settings.toml`, may prompt the user on
/// the terminal, and prints warnings or errors to stderr.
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

/// Connects to a Wi-Fi network by SSID, trying any matching saved profile before prompting.
///
/// # Arguments
///
/// * `ssid` - Target Wi-Fi SSID or saved NetworkManager profile name.
///
/// # Side Effects
///
/// Resolves the Wi-Fi interface, queries saved profiles, may prompt for a password, invokes
/// `nmcli` to connect, and prints status or error messages to stdout/stderr.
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

/// Disconnects the resolved Wi-Fi interface via NetworkManager.
///
/// # Side Effects
///
/// Resolves the Wi-Fi interface, invokes [`backend::linux::nm::disconnect`], and writes status
/// output to stdout or errors to stderr.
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

/// Opens the live Wi-Fi picker TUI and connects to the selected SSID if one is chosen.
///
/// # Side Effects
///
/// Resolves the Wi-Fi interface, enters the [`crate::tui::wifi_picker::pick_wifi_live`] TUI, and
/// invokes [`handle_wifi_connect`] if the user selects a network.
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

/// Lists saved NetworkManager Wi-Fi profiles on stdout.
///
/// # Side Effects
///
/// Calls [`backend::linux::nm::list_saved_wifi`] and writes results or errors to stdout/stderr.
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

/// Deletes a saved NetworkManager Wi-Fi profile by name.
///
/// # Arguments
///
/// * `ssid` - Connection profile name to remove.
///
/// # Side Effects
///
/// Calls [`backend::linux::nm::forget_wifi`] and prints confirmation or errors to stdout/stderr.
fn handle_wifi_forget(ssid: &str) {
    match backend::linux::nm::forget_wifi(ssid) {
        Ok(()) => println!("Forgot saved Wi-Fi profile '{ssid}'."),
        Err(error) => eprintln!("Failed to forget '{ssid}': {error}"),
    }
}

/// Starts a Wi-Fi hotspot on the resolved wireless interface.
///
/// Prompts for a password if `password` is `None`, and aborts with an error message if the
/// password is shorter than 8 bytes.
///
/// # Arguments
///
/// * `ssid` - SSID broadcast by the hotspot.
/// * `password` - Optional password supplied on the command line.
///
/// # Side Effects
///
/// Resolves the Wi-Fi interface, may prompt for a password, invokes
/// [`backend::linux::nm::start_hotspot`], and prints status or error messages.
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

/// Stops the active `"Hotspot"` NetworkManager connection.
///
/// # Side Effects
///
/// Calls [`backend::linux::nm::stop_hotspot`] and writes status or errors to stdout/stderr.
fn handle_hotspot_stop() {
    match backend::linux::nm::stop_hotspot() {
        Ok(()) => println!("Hotspot stopped."),
        Err(error) => eprintln!("Failed to stop hotspot (is it running?): {error}"),
    }
}

/// Reports whether the `"Hotspot"` NetworkManager connection is active.
///
/// # Side Effects
///
/// Calls [`backend::linux::nm::hotspot_status`] and writes status or errors to stdout/stderr.
fn handle_hotspot_status() {
    match backend::linux::nm::hotspot_status() {
        Ok(Some(device)) => {
            println!("Hotspot is ACTIVE on {device}.");
        }
        Ok(None) => println!("Hotspot is not running."),
        Err(error) => eprintln!("Failed to check hotspot status: {error}"),
    }
}

/// Handles the `usage` subcommand modes for service management, daemon, summaries, and TUIs.
///
/// Flags are evaluated in order: `uninstall_service`, `daemon`, `install_service`, `month`, and
/// `today`. When none are set, launches the live usage dashboard TUI. In `daemon` mode, the
/// `AVNM_INTERFACE` environment variable is checked before falling back to
/// [`resolve_wifi_interface`].
///
/// # Arguments
///
/// * `today` - Print today's recorded total usage and return.
/// * `month` - Open the monthly per-app bar chart TUI.
/// * `daemon` - Run the background per-app usage collector loop.
/// * `install_service` - Install and start `avnm-usage.service`.
/// * `uninstall_service` - Stop, disable, and delete `avnm-usage.service`.
///
/// # Side Effects
///
/// Depending on the selected flag, reads environment variables, manages systemd units, runs the
/// `nethogs` collector daemon, updates `/var/lib/avnm/usage.toml`, writes to stdout/stderr, or
/// launches a TUI.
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

/// Launches the default tabbed TUI dashboard on the resolved Wi-Fi interface.
///
/// If the user selects a Wi-Fi network inside the dashboard, invokes `handle_wifi_connect`
/// after the dashboard exits and restores the terminal.
///
/// # Side Effects
///
/// Resolves the Wi-Fi interface, runs [`crate::tui::dashboard::run_dashboard`], and may connect
/// to a Wi-Fi network or print errors to stderr.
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
