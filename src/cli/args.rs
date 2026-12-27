use clap::{Parser, Subcommand};

#[derive(Parser, Debug)]
#[command(name = "avnm", version, about, long_about = None)]
pub struct Cli {
    #[arg(short, long, global = true)]
    pub verbose: bool,

    #[command(subcommand)]
    pub command: Commands,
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
    }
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

    Hotspot {},

    Usage {},

    /// Run health checks
    Doctor {},
}