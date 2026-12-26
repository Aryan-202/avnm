use std::{fs::{self, DirEntry}, io};

#[derive(Debug)]
pub enum OperationalState {
    Up,
    Down,
    Dormant,
    Unknown,
}

#[derive(Debug)]
pub enum InterfaceKind {
    Wifi,
    Ethernet,
    Loopback,
    Other,
}
#[derive(Debug)]
pub struct Interface {
    pub name: String,
    pub state: OperationalState,
    pub kind: InterfaceKind,
}

pub fn list_interfaces() -> Result<Vec<Interface>, io::Error> {
    let mut interface_array: Vec<Interface> = Vec::new();
    let interfaces = match fs::read_dir("/sys/class/net") {
        Ok(interfaces) => interfaces,
        Err(error) => {
            eprintln!("Failed to read network interfaces: {error}");
            std::process::exit(1);
        }
    };

    for interface in interfaces {
        let interface = interface?;
        let name = interface.file_name().to_string_lossy().into_owned();
        let kind = find_interface_kind(&interface);
        match find_operational_state(&interface) {
            Ok(state) =>  {
                interface_array.push(Interface { name, state, kind });
            }
            Err(error) => {
                eprintln!("Failed to read state: {error}");
            }
        };
    }
    Ok(interface_array)
}

fn find_operational_state(interface: &DirEntry) -> Result<OperationalState, io::Error> {
    let state_path = interface.path().join("operstate");
    let state = fs::read_to_string(state_path)?;
    
    let state = match state.trim() {
        "up" => OperationalState::Up,
        "down" => OperationalState::Down,
        "dormant" => OperationalState::Dormant,
        _ => OperationalState::Unknown
    };

    Ok(state)
}

fn find_interface_kind(interface: &DirEntry) -> InterfaceKind  {
    if interface.path().join("wireless").exists() {
        return InterfaceKind::Wifi;
    } 

    match fs::read_to_string(interface.path().join("type")) {
        Ok(kind) => match kind.trim() {
            "772" => InterfaceKind::Loopback,
            "1" => InterfaceKind::Ethernet,
            _ => InterfaceKind::Other
        },
        Err(_) => InterfaceKind::Other
    }
}