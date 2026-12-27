//! Command-line argument and subcommand definitions parsed by `clap`.
//!
//! Exports [`crate::cli::args::Cli`], [`crate::cli::args::Commands`],
//! [`crate::cli::args::DeviceCommands`], [`crate::cli::args::WifiCommands`], and
//! [`crate::cli::args::HotspotCommands`].

use clap::{Parser, Subcommand};

/// Top-level command-line arguments for `avnm`.
#[derive(Parser, Debug)]
#[command(name = "avnm", version, about, long_about = None)]
pub struct Cli {
    /// Subcommand to execute; when omitted, the interactive dashboard is launched.
    #[command(subcommand)]
    pub command: Option<Commands>,

    /// Enable verbose output flag globally across subcommands.
    #[arg(short, long, global = true)]
    pub verbose: bool,
}

/// Subcommands for inspecting network devices.
#[derive(Subcommand, Debug)]
pub enum DeviceCommands {
    /// List detected network interfaces and prompt to save a default Wi-Fi interface.
    List,
}

/// Subcommands for managing Wi-Fi networks.
#[derive(Subcommand, Debug)]
pub enum WifiCommands {
    /// Scan for nearby Wi-Fi networks on the resolved wireless interface.
    Scan,
    /// Connect to a specified SSID, or open the live picker if omitted.
    Connect {
        /// Optional SSID to connect to directly.
        ssid: Option<String>,
    },
    /// Open the interactive live Wi-Fi scanner and connector TUI.
    #[command(alias = "scan-connect")]
    Interactive,
    /// Disconnect the active Wi-Fi interface.
    Disconnect,

    /// List saved NetworkManager Wi-Fi connection profiles.
    Saved,

    /// Delete a saved NetworkManager Wi-Fi connection profile.
    Forget {
        /// Name of the saved connection profile to remove.
        ssid: String,
    },
}

/// Subcommands for managing a Wi-Fi hotspot.
#[derive(Subcommand, Debug)]
pub enum HotspotCommands {
    /// Start a Wi-Fi hotspot
    Start {
        /// SSID broadcast by the hotspot.
        #[arg(long, default_value = "Linux-Hotspot")]
        ssid: String,
        /// Password for the hotspot; prompted interactively if omitted.
        #[arg(long)]
        password: Option<String>,
    },
    /// Stop the active hotspot
    Stop,
    /// Check hotspot status
    Status,
}

/// Top-level subcommands supported by `avnm`.
#[derive(Subcommand, Debug)]
pub enum Commands {
    /// Show current network and connection status
    Status {},

    /// Inspect network interfaces.
    Device {
        /// Device subcommand to execute.
        #[command(subcommand)]
        command: DeviceCommands,
    },

    /// Scan, connect, disconnect, and manage Wi-Fi networks.
    Wifi {
        /// Wi-Fi subcommand to execute.
        #[command(subcommand)]
        command: WifiCommands,
    },

    /// Start, stop, or inspect a Wi-Fi hotspot.
    Hotspot {
        /// Hotspot subcommand to execute.
        #[command(subcommand)]
        command: HotspotCommands,
    },

    /// Show data usage summary
    Usage {
        /// Show today's total data usage
        #[arg(long)]
        today: bool,
        /// Show this month's per-app usage chart
        #[arg(long)]
        month: bool,
        /// Run the background per-app usage collector (used by systemd)
        #[arg(long, hide = true)]
        daemon: bool,
        /// Install and enable the background systemd tracking service (requires sudo)
        #[arg(long)]
        install_service: bool,

        /// Stop, disable, and remove the background systemd tracking service.
        #[arg(long)]
        uninstall_service: bool,
    },

    /// Run health checks
    Doctor {},
}
