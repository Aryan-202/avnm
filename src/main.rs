use std::{
    fs::{self, DirEntry, FileType, ReadDir},
    io,
};

#[derive(Debug)]
struct Interface {
    name: String,
    wireless: bool,
    operational_state: String,
}

fn main() {
    let interfaces = match fs::read_dir("/sys/class/net") {
        Ok(interfaces) => interfaces,
        Err(error) => {
            eprintln!("Failed to read network interfaces: {error}");
            std::process::exit(1);
        }
    };

    match check_wireless_interface(interfaces) {
        Ok(interfaces) if interfaces.is_empty() => println!("No network interfaces found."),
        Ok(interfaces) => {
            for interface in interfaces {
                let kind = if interface.wireless {
                    "wireless"
                } else {
                    "unknown"
                };
                println!(
                    "{} ({kind}) — {}",
                    interface.name, interface.operational_state
                );
            }
        }
        Err(error) => {
            eprintln!("Failed to inspect network interfaces: {error}");
            std::process::exit(1);
        }
    }
}

fn check_wireless_interface(interfaces: ReadDir) -> Result<Vec<Interface>, io::Error> {
    interfaces
        .map(|entry| {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            let wireless = check_interface_type(&entry)?.is_dir()
                && (entry.path().join("wireless").try_exists()?
                    || entry.path().join("phy80211").try_exists()?);
            let operational_state = check_interface_operational_state(&entry)?;

            Ok(Interface {
                name,
                wireless,
                operational_state,
            })
        })
        .collect()
}

fn check_interface_type(interface: &DirEntry) -> Result<FileType, io::Error> {
    // DirEntry::file_type() reports the symlink itself for /sys/class/net entries.
    // metadata() follows the link and gives the type of the actual sysfs directory.
    Ok(fs::metadata(interface.path())?.file_type())
}

fn check_interface_operational_state(interface: &DirEntry) -> Result<String, io::Error> {
    let state_path = interface.path().join("operstate");
    let state = fs::read_to_string(state_path)?;
    Ok(state.trim().to_owned())
}
