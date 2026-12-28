use avnm::storage::usage::{ByteCounters, UsageHistory};

#[test]
fn test_empty_toml_parses_to_default() {
    let parsed = toml::from_str::<UsageHistory>("").expect("empty toml should parse");

    assert!(parsed.last_snapshot.is_empty());
    assert!(parsed.daily.is_empty());
    assert!(parsed.monthly_apps.is_empty());
}

#[test]
fn test_usage_history_round_trips_toml() {
    let mut history = UsageHistory::default();

    history.last_snapshot.insert(
        "wlan0".to_string(),
        ByteCounters {
            rx_bytes: 1000,
            tx_bytes: 500,
        },
    );
    history.daily.insert(
        "2026-12-28".to_string(),
        ByteCounters {
            rx_bytes: 1200,
            tx_bytes: 400,
        },
    );
    history
        .monthly_apps
        .entry("2026-12".to_string())
        .or_default()
        .insert(
            "firefox".to_string(),
            ByteCounters {
                rx_bytes: 500_000,
                tx_bytes: 50_000,
            },
        );

    let serialized = toml::to_string_pretty(&history).expect("serialization failed");
    let deserialized: UsageHistory = toml::from_str(&serialized).expect("deserialization failed");

    assert_eq!(deserialized.last_snapshot["wlan0"].rx_bytes, 1000);
    assert_eq!(deserialized.last_snapshot["wlan0"].tx_bytes, 500);

    assert_eq!(deserialized.daily["2026-12-28"].rx_bytes, 1200);
    assert_eq!(deserialized.daily["2026-12-28"].tx_bytes, 400);

    assert_eq!(
        deserialized.monthly_apps["2026-12"]["firefox"].rx_bytes,
        500_000
    );
    assert_eq!(
        deserialized.monthly_apps["2026-12"]["firefox"].tx_bytes,
        50_000
    )
}
