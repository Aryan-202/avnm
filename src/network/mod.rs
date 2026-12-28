//! Network interface discovery and IP address extraction utilities.
//!
//! Exports [`crate::network::interface`] and [`crate::network::ip`], and re-exports
//! [`crate::network::Interface`], [`crate::network::InterfaceKind`],
//! [`crate::network::OperationalState`], and [`crate::network::list_interfaces`].

/// Linux sysfs network interface inspection types and listing helpers.
pub mod interface;
/// Helpers for grouping IPv4 and IPv6 addresses by interface name.
pub mod ip;

pub use interface::{Interface, InterfaceKind, OperationalState, list_interfaces};
