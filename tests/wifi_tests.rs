use avnm::backend::linux::iw::parse_iw_scan;

#[test]
fn test_parse_iw_scan() {
    let sample = r#"
BSS aa:bb:cc:dd:ee:01(on wlan0)
	freq: 2437
	signal: -48.00 dBm
	SSID: HomeWiFi
	RSN:	 * Version: 1

BSS aa:bb:cc:dd:ee:02(on wlan0)
	freq: 5180
	signal: -72.00 dBm
	SSID: 
	WPA:	 * Version: 1

BSS aa:bb:cc:dd:ee:03(on wlan0)
	freq: 2462
	signal: -60.00 dBm
	SSID: CoffeeShop
"#;

    let networks = parse_iw_scan(sample);

    assert_eq!(networks.len(), 3);

    assert_eq!(networks[0].ssid, "HomeWiFi");
    assert_eq!(networks[0].bssid, "aa:bb:cc:dd:ee:01");
    assert_eq!(networks[0].signal_dbm, Some(-48.0));
    assert_eq!(networks[0].frequency_mhz, Some(2437));

    assert_eq!(networks[1].ssid, "<hidden>");
    assert_eq!(networks[1].bssid, "aa:bb:cc:dd:ee:02");
    assert_eq!(networks[1].signal_dbm, Some(-72.0));
    assert_eq!(networks[1].frequency_mhz, Some(5180));

    assert_eq!(networks[2].ssid, "CoffeeShop");
    assert_eq!(networks[2].bssid, "aa:bb:cc:dd:ee:03");
    assert_eq!(networks[2].signal_dbm, Some(-60.0));
    assert_eq!(networks[2].frequency_mhz, Some(2462));
}

#[test]
fn test_parse_iw_scan_empty_input() {
    let networks = parse_iw_scan("");
    assert!(networks.is_empty());
}

#[test]
fn test_parse_iw_scan_missing_and_invalid_fields() {
    let sample = r#"
BSS 11:22:33:44:55:66(on wlan0)
	freq: not_a_number
	signal: invalid dBm
"#;

    let networks = parse_iw_scan(sample);

    assert_eq!(networks.len(), 1);
    assert_eq!(networks[0].ssid, "<hidden>");
    assert_eq!(networks[0].bssid, "11:22:33:44:55:66");
    assert_eq!(networks[0].signal_dbm, None);
    assert_eq!(networks[0].frequency_mhz, None);
}
