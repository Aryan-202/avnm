use std::{
    fs::{self, DirEntry},
    io,
    net::IpAddr,
};

#[derive(Debug, PartialEq)]
pub enum OperationalState {
    Up,
    Down,
    Dormant,
    Unknown,
}

#[derive(Debug, PartialEq)]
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

    pub mac_address: Option<String>,
    pub mtu: Option<u32>,

    pub rx_bytes: Option<u64>,
    pub tx_bytes: Option<u64>,

    pub ipv4: Vec<String>,
    pub ipv6: Vec<String>,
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

    let all_addrs = if_addrs::get_if_addrs().unwrap_or_default();

    for interface in interfaces {
        let interface = interface?;
        let name = interface.file_name().to_string_lossy().into_owned();
        let kind = find_interface_kind(&interface);
        let mac_address = find_mac_address(&interface);
        let mtu = find_mtu(&interface);
        let rx_bytes = read_stats(&interface, "rx_bytes");
        let tx_bytes = read_stats(&interface, "tx_bytes");
        let (ipv4, ipv6) = get_ips(&name, &all_addrs);

        match find_operational_state(&interface) {
            Ok(state) => {
                interface_array.push(Interface {
                    name,
                    state,
                    kind,
                    mac_address,
                    mtu,
                    rx_bytes,
                    tx_bytes,
                    ipv4,
                    ipv6,
                });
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
        _ => OperationalState::Unknown,
    };

    Ok(state)
}

fn find_interface_kind(interface: &DirEntry) -> InterfaceKind {
    if interface.path().join("wireless").exists() {
        return InterfaceKind::Wifi;
    }

    match fs::read_to_string(interface.path().join("type")) {
        Ok(kind) => match kind.trim() {
            "772" => InterfaceKind::Loopback,
            "1" => InterfaceKind::Ethernet,
            _ => InterfaceKind::Other,
        },
        Err(_) => InterfaceKind::Other,
    }
}

fn find_mac_address(interface: &DirEntry) -> Option<String> {
    let mac_addr_path = interface.path().join("address");
    let mac_addr = fs::read_to_string(mac_addr_path);
    mac_addr.ok().map(|s| s.trim().to_string())
}

fn find_mtu(interface: &DirEntry) -> Option<u32> {
    let mtu_path = interface.path().join("mtu");
    let mtu = fs::read_to_string(mtu_path);
    mtu.ok().and_then(|s| s.trim().parse::<u32>().ok())
}

fn read_stats(interface: &DirEntry, stat_name: &str) -> Option<u64> {
    let path = interface.path().join("statistics").join(stat_name);

    fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
}

fn get_ips(name: &str, all_addrs: &[if_addrs::Interface]) -> (Vec<String>, Vec<String>) {
    let mut ipv4 = Vec::new();
    let mut ipv6 = Vec::new();

    for addr in all_addrs {
        if addr.name == name {
            match addr.ip() {
                IpAddr::V4(ip) => ipv4.push(ip.to_string()),
                IpAddr::V6(ip) => ipv6.push(ip.to_string()),
            }
        }
    }
    (ipv4, ipv6)
}
