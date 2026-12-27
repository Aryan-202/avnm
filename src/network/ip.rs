use std::net::IpAddr;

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