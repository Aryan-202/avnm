use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "avnm", version, about, long_about = None)]
pub struct Cli {
    #[command(subcommand)]
    pub command: Option<Commands>,

    #[arg(short, long, global = true)]
    pub verbose: bool,
}

#[derive(Subcommand, Debug)]
pub enum DeviceCommands {
    List,
}

#[derive(Subcommand, Debug)]
pub enum WifiCommands {
    Scan,
    Connect {
        ssid: Option<String>,
    },
    #[command(alias = "scan-connect")]
    Interactive,
    Disconnect,

    Saved,

    Forget {
        ssid: String,
    },
}

#[derive(Subcommand, Debug)]
pub enum HotspotCommands {
    /// Start a Wi-Fi hotspot
    Start {
        #[arg(long, default_value = "Linux-Hotspot")]
        ssid: String,
        #[arg(long)]
        password: Option<String>,
    },
    /// Stop the active hotspot
    Stop,
    /// Check hotspot status
    Status,
}

#[derive(Subcommand, Debug)]
pub enum Commands {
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

    Hotspot {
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

        #[arg(long)]
        uninstall_service: bool,
    },

    /// Run health checks
    Doctor {},
}
