#[derive(Debug)]
pub struct AccessPoint {
    pub ssid: String,
    pub bssid: String,
    pub signal_dbm: Option<f32>,
    pub frequency_mhz: Option<u32>,
}

