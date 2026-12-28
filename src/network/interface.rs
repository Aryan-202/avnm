//! Linux network interface discovery via `/sys/class/net` and `if-addrs`.
//!
//! Exports [`crate::network::interface::OperationalState`],
//! [`crate::network::interface::InterfaceKind`], [`crate::network::interface::Interface`], and
//! [`crate::network::interface::list_interfaces`].

use std::{
    fs::{self, DirEntry},
    io,
};

use crate::network::ip;

/// Operational state parsed from `/sys/class/net/<iface>/operstate`.
#[derive(Debug, PartialEq)]
pub enum OperationalState {
    /// Interface reports `"up"`.
    Up,
    /// Interface reports `"down"`.
    Down,
    /// Interface reports `"dormant"`.
    Dormant,
    /// Interface reports any other state value.
    Unknown,
}

/// Classification of a network interface derived from sysfs metadata.
#[derive(Debug, PartialEq)]
pub enum InterfaceKind {
    /// Interface has a `wireless` subdirectory in sysfs.
    Wifi,
    /// Interface sysfs `type` equals `"1"`.
    Ethernet,
    /// Interface sysfs `type` equals `"772"`.
    Loopback,
    /// Interface does not match Wi-Fi, Ethernet, or loopback, or its `type` could not be read.
    Other,
}

/// Snapshot of a Linux network interface's metadata, counters, and IP addresses.
#[derive(Debug)]
pub struct Interface {
    /// Interface name as it appears under `/sys/class/net`.
    pub name: String,
    /// Current operational state read from `operstate`.
    pub state: OperationalState,
    /// Detected interface category.
    pub kind: InterfaceKind,

    /// Trimmed MAC address read from `address`, if readable.
    pub mac_address: Option<String>,
    /// Maximum transmission unit parsed from `mtu`, if readable and valid.
    pub mtu: Option<u32>,

    /// Total received bytes parsed from `statistics/rx_bytes`, if readable and valid.
    pub rx_bytes: Option<u64>,
    /// Total transmitted bytes parsed from `statistics/tx_bytes`, if readable and valid.
    pub tx_bytes: Option<u64>,

    /// Assigned IPv4 address strings for this interface.
    pub ipv4: Vec<String>,
    /// Assigned IPv6 address strings for this interface.
    pub ipv6: Vec<String>,
}

/// Enumerates network interfaces from `/sys/class/net` along with their IP addresses.
///
/// Retrieves interface addresses once via `if_addrs::get_if_addrs` (falling back to an empty list
/// on error). For each entry under `/sys/class/net`, reads its kind, MAC address, MTU, byte
/// counters, IP addresses, and operational state. Interfaces whose `operstate` file cannot be read
/// are logged to stderr and omitted from the result.
///
/// # Returns
///
/// A vector of discovered [`Interface`] records.
///
/// # Errors
///
/// Returns an [`io::Error`] if `/sys/class/net` cannot be read or if reading a directory entry
/// fails.
///
/// # Side Effects
///
/// Reads files under `/sys/class/net`, queries OS interface addresses, and writes errors for
/// unreadable `operstate` files to stderr.
pub fn list_interfaces() -> Result<Vec<Interface>, io::Error> {
    let mut interface_array: Vec<Interface> = Vec::new();
    let interfaces = fs::read_dir("/sys/class/net")?;
    let all_addrs = if_addrs::get_if_addrs().unwrap_or_default();

    for interface in interfaces {
        let interface = interface?;
        let name = interface.file_name().to_string_lossy().into_owned();
        let kind = find_interface_kind(&interface);
        let mac_address = find_mac_address(&interface);
        let mtu = find_mtu(&interface);
        let rx_bytes = read_stats(&interface, "rx_bytes");
        let tx_bytes = read_stats(&interface, "tx_bytes");
        let (ipv4, ipv6) = ip::get_ips(&name, &all_addrs);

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
        }
    }

    Ok(interface_array)
}

/// Reads and parses an interface's `operstate` sysfs file.
///
/// # Arguments
///
/// * `interface` - Directory entry pointing to `/sys/class/net/<iface>`.
///
/// # Returns
///
/// The mapped [`OperationalState`] value.
///
/// # Errors
///
/// Returns an [`io::Error`] if `operstate` cannot be read.
///
/// # Side Effects
///
/// Reads `<interface>/operstate` from the filesystem.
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

/// Determines the [`InterfaceKind`] of a sysfs network interface directory.
///
/// Checks for a `wireless` child path first, then inspects the numeric value in `type`.
///
/// # Arguments
///
/// * `interface` - Directory entry pointing to `/sys/class/net/<iface>`.
///
/// # Returns
///
/// [`InterfaceKind::Wifi`] if `wireless` exists, [`InterfaceKind::Loopback`] for type `"772"`,
/// [`InterfaceKind::Ethernet`] for type `"1"`, or [`InterfaceKind::Other`] otherwise.
///
/// # Side Effects
///
/// Checks path existence and reads `<interface>/type` from the filesystem.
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

/// Reads the trimmed hardware MAC address from `<interface>/address`.
///
/// # Arguments
///
/// * `interface` - Directory entry pointing to `/sys/class/net/<iface>`.
///
/// # Returns
///
/// `Some(address)` if the file is readable, or `None` otherwise.
///
/// # Side Effects
///
/// Reads `<interface>/address` from the filesystem.
fn find_mac_address(interface: &DirEntry) -> Option<String> {
    let mac_addr_path = interface.path().join("address");
    fs::read_to_string(mac_addr_path)
        .ok()
        .map(|s| s.trim().to_string())
}

/// Reads and parses the MTU value from `<interface>/mtu`.
///
/// # Arguments
///
/// * `interface` - Directory entry pointing to `/sys/class/net/<iface>`.
///
/// # Returns
///
/// `Some(mtu)` if the file is readable and parses as a `u32`, or `None` otherwise.
///
/// # Side Effects
///
/// Reads `<interface>/mtu` from the filesystem.
fn find_mtu(interface: &DirEntry) -> Option<u32> {
    let mtu_path = interface.path().join("mtu");
    fs::read_to_string(mtu_path)
        .ok()
        .and_then(|s| s.trim().parse::<u32>().ok())
}

/// Reads and parses a numeric counter from `<interface>/statistics/<stat_name>`.
///
/// # Arguments
///
/// * `interface` - Directory entry pointing to `/sys/class/net/<iface>`.
/// * `stat_name` - File name under the interface's `statistics` directory.
///
/// # Returns
///
/// `Some(value)` if the file is readable and parses as a `u64`, or `None` otherwise.
///
/// # Side Effects
///
/// Reads `<interface>/statistics/<stat_name>` from the filesystem.
fn read_stats(interface: &DirEntry, stat_name: &str) -> Option<u64> {
    let path = interface.path().join("statistics").join(stat_name);
    fs::read_to_string(path)
        .ok()
        .and_then(|s| s.trim().parse::<u64>().ok())
}
