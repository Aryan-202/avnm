use avnm::{
    network::interface::{InterfaceKind, OperationalState},
    tui::{theme, widgets},
};

#[test]
fn test_parse_signal_clamps_and_handles_invalid() {
    assert_eq!(widgets::parse_signal("85"), 85);
    assert_eq!(widgets::parse_signal("42%"), 42);
    assert_eq!(widgets::parse_signal(" 100 "), 100);
    assert_eq!(widgets::parse_signal("150"), 100);
    assert_eq!(widgets::parse_signal("?"), 0);
    assert_eq!(widgets::parse_signal(""), 0);
    assert_eq!(widgets::parse_signal("-5"), 0);
}

#[test]
fn test_signal_color_thresholds() {
    assert_eq!(widgets::signal_color(100), theme::RX);
    assert_eq!(widgets::signal_color(70), theme::RX);
    assert_eq!(widgets::signal_color(69), theme::TX);
    assert_eq!(widgets::signal_color(40), theme::TX);
    assert_eq!(widgets::signal_color(39), theme::DANGER);
    assert_eq!(widgets::signal_color(0), theme::DANGER);
}

#[test]
fn test_render_bar_string_and_segments() {
    assert_eq!(widgets::render_bar_string(0.0, 10), "░░░░░░░░░░");
    assert_eq!(widgets::render_bar_string(50.0, 10), "█████░░░░░");
    assert_eq!(widgets::render_bar_string(100.0, 10), "██████████");
    assert_eq!(widgets::render_bar_string(120.0, 6), "██████");
    assert_eq!(widgets::render_bar_string(-10.0, 6), "░░░░░░");
    assert_eq!(widgets::render_bar_string(f64::NAN, 6), "░░░░░░");
    assert_eq!(widgets::render_bar_string(75.0, 0), "");

    let (filled, empty) = widgets::bar_segments(60.0, 5);
    assert_eq!(filled, "███");
    assert_eq!(empty, "░░");
}

#[test]
fn test_security_badge_parts() {
    assert_eq!(
        widgets::security_badge_parts("WPA2 WPA3"),
        ("WPA3", theme::RX)
    );
    assert_eq!(widgets::security_badge_parts("WPA2"), ("WPA2", theme::TX));
    assert_eq!(
        widgets::security_badge_parts("WPA1"),
        ("WPA", theme::ACCENT)
    );
    assert_eq!(widgets::security_badge_parts("WEP"), ("WEP", theme::ACCENT));
    assert_eq!(
        widgets::security_badge_parts("Open"),
        ("Open", theme::DANGER)
    );
    assert_eq!(widgets::security_badge_parts(""), ("Open", theme::DANGER));
    assert_eq!(widgets::security_badge_parts("--"), ("Open", theme::DANGER));
    assert_eq!(
        widgets::security_badge_parts("802.1X"),
        ("Other", theme::TEXT_MUTED)
    );
}

#[test]
fn test_percentage_share_math() {
    assert_eq!(widgets::percentage_share(0, 0), 0.0);
    assert_eq!(widgets::percentage_share(50, 0), 0.0);
    assert!((widgets::percentage_share(25, 100) - 25.0).abs() < 1e-6);
    assert!((widgets::percentage_share(1, 4) - 25.0).abs() < 1e-6);

    assert_eq!(widgets::f64_percentage_share(0.0, 0.0), 0.0);
    assert_eq!(widgets::f64_percentage_share(f64::NAN, 10.0), 0.0);
    assert_eq!(widgets::f64_percentage_share(-5.0, 10.0), 0.0);
    assert!((widgets::f64_percentage_share(30.0, 120.0) - 25.0).abs() < 1e-6);
    assert_eq!(widgets::f64_percentage_share(200.0, 100.0), 100.0);
}

#[test]
fn test_throughput_history_tracks_peak_and_totals() {
    let mut hist = widgets::ThroughputHistory::with_capacity(4);
    assert_eq!(hist.rx_samples(), vec![0, 0, 0, 0]);
    assert_eq!(hist.tx_samples(), vec![0, 0, 0, 0]);

    hist.push(100, 50);
    hist.push(500, 200);
    hist.push(250, 400);

    assert_eq!(hist.rx_speed, 250);
    assert_eq!(hist.tx_speed, 400);
    assert_eq!(hist.peak_rx, 500);
    assert_eq!(hist.peak_tx, 400);
    assert_eq!(hist.session_rx, 850);
    assert_eq!(hist.session_tx, 650);
    assert_eq!(hist.rx_samples(), vec![0, 100, 500, 250]);
    assert_eq!(hist.tx_samples(), vec![0, 50, 200, 400]);

    hist.push(10, 20);
    hist.push(30, 40);
    assert_eq!(hist.rx_samples(), vec![500, 250, 10, 30]);
    assert_eq!(hist.peak_rx, 500);
    assert_eq!(hist.session_rx, 890);
}

#[test]
fn test_graph_scaling_and_windowing() {
    assert_eq!(widgets::series_peak(&[]), 0);
    assert_eq!(widgets::series_peak(&[10, 40, 25]), 40);

    let flat_ceil = widgets::graph_ceiling(&[0, 0, 0], 1024);
    assert!((flat_ceil - 1024.0 * 1.12).abs() < 1e-6);

    let peak_ceil = widgets::graph_ceiling(&[100, 2000, 500], 1024);
    assert!((peak_ceil - 2000.0 * 1.12).abs() < 1e-6);

    let dual_ceil = widgets::dual_graph_ceiling(&[100, 3000], &[4000, 200], 1024);
    assert!((dual_ceil - 4000.0 * 1.12).abs() < 1e-6);

    let samples = [1u64, 2, 3, 4, 5];
    assert_eq!(widgets::window_samples(&samples, 3), &[3, 4, 5]);
    assert_eq!(widgets::window_samples(&samples, 10), &[1, 2, 3, 4, 5]);
    assert_eq!(widgets::window_samples(&samples, 0), &[]);
}

#[test]
fn test_spinner_frames_cycle() {
    assert_eq!(widgets::spinner_frame(0), widgets::SPINNER_FRAMES[0]);
    assert_eq!(
        widgets::spinner_frame(widgets::SPINNER_FRAMES.len()),
        widgets::SPINNER_FRAMES[0]
    );
    assert_eq!(widgets::spinner_frame(3), widgets::SPINNER_FRAMES[3]);
}

#[test]
fn test_state_kind_nethogs_and_truncation() {
    assert_eq!(
        widgets::state_badge(&OperationalState::Up),
        ("UP", theme::RX)
    );
    assert_eq!(
        widgets::state_badge(&OperationalState::Down),
        ("DOWN", theme::DANGER)
    );
    assert_eq!(
        widgets::state_badge(&OperationalState::Dormant),
        ("DORM", theme::TX)
    );
    assert_eq!(
        widgets::state_badge(&OperationalState::Unknown),
        ("UNK", theme::TEXT_MUTED)
    );

    assert_eq!(widgets::kind_label(&InterfaceKind::Wifi), "Wi-Fi");
    assert_eq!(widgets::kind_label(&InterfaceKind::Ethernet), "Eth");
    assert_eq!(widgets::kind_label(&InterfaceKind::Loopback), "Loop");
    assert_eq!(widgets::kind_label(&InterfaceKind::Other), "Other");

    assert_eq!(
        widgets::nethogs_badge(false, false, false),
        ("nethogs: OFF", theme::DANGER)
    );
    assert_eq!(
        widgets::nethogs_badge(true, false, false),
        ("nethogs: SUDO", theme::ACCENT)
    );
    assert_eq!(
        widgets::nethogs_badge(true, false, true),
        ("nethogs: ON", theme::RX)
    );
    assert_eq!(
        widgets::nethogs_badge(true, true, false),
        ("nethogs: ON", theme::RX)
    );

    assert_eq!(widgets::truncate_chars("firefox", 10), "firefox");
    assert_eq!(
        widgets::truncate_chars("google-chrome-stable", 10),
        "google-ch…"
    );
    assert_eq!(widgets::truncate_chars("abc", 1), "…");
    assert_eq!(widgets::truncate_chars("abc", 0), "");
}
