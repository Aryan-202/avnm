use clap::{Parser, Subcommand};

pub mod network;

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
enum Commands {
    /// Show current network and connection status
    Status {

    },

    Device {
        #[command(subcommand)]
        command: DeviceCommands,
    },

    Wifi {

    },

    Hotspot {

    },

    Usage {

    },

    // Run health checks 
    Doctor {

    }
}

fn main() {
    let cli = Cli::parse();

    match cli.command {
        Commands::Device { 
            command: DeviceCommands::List,
         } => {
            match network::list_interfaces() {
    Ok(interfaces) => {
        for interface in interfaces {
            let mac = interface.mac_address.as_deref().unwrap_or("N/A");
            let mtu = interface.mtu.map_or("N/A".to_string(), |v| v.to_string());
            println!("{}: {:?}: {:?} {} {}", interface.name, interface.kind, interface.state, mac, mtu);
        }
    }
    Err(error) => {
        eprintln!("Failed to list interfaces: {error}");
    }
}
         }

         _ => {
            println!("the command is not implemented yet")
         }
    }
}