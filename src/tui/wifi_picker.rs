//! Standalone TUI for live Wi-Fi scanning and network selection.
//!
//! Exports [`crate::tui::wifi_picker::pick_wifi_live`].

use std::{io, sync::mpsc, thread, time::Duration};

use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{
    layout::{Constraint, Direction, Layout},
    widgets::TableState,
};

use crate::{
    backend::linux::nm::{self, ScannedNetwork},
    tui::widgets::{
        self, TerminalSession, render_keybind_bar, render_spinner_status_bar, render_wifi_table,
    },
};

/// Launches a live-refreshing Wi-Fi network picker TUI and returns the chosen SSID.
///
/// Spawns a background thread that calls [`nm::live_wifi_scan`] every 3 seconds (or immediately
/// when `r` is pressed) until the receiver is dropped. Preserves the highlighted selection on the
/// same SSID across refreshes when it remains visible. Key bindings: `Up`/`k` and `Down`/`j` move
/// selection; `Enter` confirms the highlighted SSID; `r` rescans immediately; `q`/`Esc` cancels.
///
/// # Arguments
///
/// * `interface` - Wireless interface name passed to [`nm::live_wifi_scan`].
///
/// # Returns
///
/// `Ok(Some(ssid))` when the user presses `Enter` on a network, or `Ok(None)` when the user
/// cancels with `q` or `Esc`.
///
/// # Errors
///
/// Returns an [`io::Error`] if entering/leaving raw mode, manipulating the alternate screen,
/// drawing frames, polling/reading terminal events, or showing the cursor fails.
///
/// # Side Effects
///
/// Spawns a background thread invoking `nmcli` and switches the terminal into raw mode and
/// alternate screen until exit.
pub fn pick_wifi_live(interface: &str) -> io::Result<Option<String>> {
    // Channels for background scan results and manual rescan triggers
    let (tx, rx) = mpsc::channel::<Result<Vec<ScannedNetwork>, String>>();
    let (rescan_tx, rescan_rx) = mpsc::channel::<()>();
    let iface = interface.to_string();

    thread::spawn(move || {
        loop {
            let result = nm::live_wifi_scan(&iface).map_err(|e| e.to_string());
            if tx.send(result).is_err() {
                break;
            }
            match rescan_rx.recv_timeout(Duration::from_secs(3)) {
                Ok(()) | Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    let mut session = TerminalSession::enter()?;

    let mut networks: Vec<ScannedNetwork> = Vec::new();
    let mut state = TableState::default();
    let mut status_msg = format!("Scanning on {interface}... (auto-refreshes every 3s)");
    let mut is_error = false;
    let mut spinner_tick = 0usize;
    let mut selected_ssid: Option<String> = None;

    loop {
        while let Ok(scan_result) = rx.try_recv() {
            match scan_result {
                Ok(list) => {
                    let prev_ssid = state
                        .selected()
                        .and_then(|i| networks.get(i))
                        .map(|n| n.ssid.clone());

                    networks = list;
                    is_error = false;

                    if networks.is_empty() {
                        state.select(None);
                        status_msg = format!("No networks found on {interface}. Still scanning...");
                    } else {
                        let new_idx = prev_ssid
                            .and_then(|s| networks.iter().position(|n| n.ssid == s))
                            .unwrap_or(0);
                        state.select(Some(new_idx));
                        status_msg = format!("Found {} networks on {interface}", networks.len());
                    }
                }
                Err(err) => {
                    is_error = true;
                    status_msg = format!("Scan error: {err}");
                }
            }
        }

        session.terminal.draw(|frame| {
            let area = frame.area();
            widgets::fill_background(frame, area);

            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Min(4),
                    Constraint::Length(3),
                    Constraint::Length(1),
                ])
                .split(area);

            let title = format!("avnm v{} — Live Wi-Fi Scanner", env!("CARGO_PKG_VERSION"));
            render_wifi_table(frame, chunks[0], &title, &networks, &mut state, true);

            render_spinner_status_bar(
                frame,
                chunks[1],
                "Scanner Status",
                spinner_tick,
                is_error,
                &status_msg,
                Some("auto-refresh 3s"),
            );

            render_keybind_bar(
                frame,
                chunks[2],
                &[
                    ("↑/↓", "Select"),
                    ("Enter", "Connect"),
                    ("r", "Rescan"),
                    ("q", "Cancel"),
                ],
            );
        })?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Down | KeyCode::Char('j') => {
                        if !networks.is_empty() {
                            let i = state.selected().map_or(0, |i| (i + 1) % networks.len());
                            state.select(Some(i));
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') => {
                        if !networks.is_empty() {
                            let i = state
                                .selected()
                                .map_or(0, |i| if i == 0 { networks.len() - 1 } else { i - 1 });
                            state.select(Some(i));
                        }
                    }
                    KeyCode::Char('r') => {
                        is_error = false;
                        status_msg = format!("Rescanning on {interface}...");
                        let _ = rescan_tx.send(());
                    }
                    KeyCode::Enter => {
                        if let Some(i) = state.selected() {
                            selected_ssid = networks.get(i).map(|n| n.ssid.clone());
                            break;
                        }
                    }
                    _ => {}
                }
            }
        }

        spinner_tick = spinner_tick.wrapping_add(1);
    }

    session.restore()?;
    Ok(selected_ssid)
}
