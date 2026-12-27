//! Wireless access point data types.
//!
//! Exports [`crate::wifi::AccessPoint`].

/// Wireless access point metadata parsed from `iw` scan output.
#[derive(Debug)]
pub struct AccessPoint {
    /// Advertised network SSID, or `"<hidden>"` when omitted or empty.
    pub ssid: String,
    /// Access point hardware BSSID string.
    pub bssid: String,
    /// Signal strength in dBm, if present and parseable.
    pub signal_dbm: Option<f32>,
    /// Operating channel frequency in MHz, if present and parseable.
    pub frequency_mhz: Option<u32>,
}

