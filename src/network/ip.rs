//! IP address filtering helper for network interfaces.
//!
//! Exports [`crate::network::ip::get_ips`].

use std::net::IpAddr;

/// Extracts IPv4 and IPv6 addresses belonging to a named interface.
///
/// # Arguments
///
/// * `name` - Interface name to match against `addr.name`.
/// * `all_addrs` - Slice of interface addresses returned by `if_addrs::get_if_addrs`.
///
/// # Returns
///
/// A tuple `(ipv4, ipv6)` containing formatted address strings for the matching interface.
pub fn get_ips(name: &str, all_addrs: &[if_addrs::Interface]) -> (Vec<String>, Vec<String>) {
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
