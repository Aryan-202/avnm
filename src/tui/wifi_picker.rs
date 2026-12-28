//! Standalone TUI for live Wi-Fi scanning and network selection.
//!
//! Exports [`crate::tui::wifi_picker::pick_wifi_live`].

use std::{io, sync::mpsc, thread, time::Duration};

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph},
};

use crate::backend::linux::nm::{self, ScannedNetwork};

/// Launches a live-refreshing Wi-Fi network picker TUI and returns the chosen SSID.
///
/// Spawns a background thread that calls [`nm::live_wifi_scan`] every 3 seconds until the receiver
/// is dropped. Preserves the highlighted selection on the same SSID across refreshes when it
/// remains visible. Key bindings: `Up`/`k` and `Down`/`j` move selection; `Enter` confirms the
/// highlighted SSID; `q`/`Esc` cancels.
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
    // Channel for background scan results
    let (tx, rx) = mpsc::channel::<Result<Vec<ScannedNetwork>, String>>();
    let iface = interface.to_string();

    // Spawn background thread that rescans every 3 seconds
    thread::spawn(move || {
        loop {
            let result = nm::live_wifi_scan(&iface).map_err(|e| e.to_string());
            // Stop the thread automatically if the receiver (UI) is dropped
            if tx.send(result).is_err() {
                break;
            }
            thread::sleep(Duration::from_secs(3));
        }
    });

    // Setup terminal raw mode + alternate screen
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut networks: Vec<ScannedNetwork> = Vec::new();
    let mut state = ListState::default();
    let mut status_msg = format!("Scanning on {interface}... (auto-refreshes every 3s)");
    let mut selected_ssid: Option<String> = None;

    //  Main event loop
    loop {
        // Non-blocking check for fresh scan results
        while let Ok(scan_result) = rx.try_recv() {
            match scan_result {
                Ok(list) => {
                    let prev_ssid = state
                        .selected()
                        .and_then(|i| networks.get(i))
                        .map(|n| n.ssid.clone());

                    networks = list;

                    // Keep the user's highlight on the same SSID if it's still around
                    if networks.is_empty() {
                        state.select(None);
                        status_msg = "No networks found. Still scanning...".to_string();
                    } else {
                        let new_idx = prev_ssid
                            .and_then(|s| networks.iter().position(|n| n.ssid == s))
                            .unwrap_or(0);
                        state.select(Some(new_idx));
                        status_msg = format!(
                            "Found {} networks on {interface} | ↑/↓ Move  Enter Connect  q Quit",
                            networks.len()
                        );
                    }
                }
                Err(err) => {
                    status_msg = format!("Scan error: {err}");
                }
            }
        }

        // Draw UI
        terminal.draw(|frame| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(3), Constraint::Length(3)])
                .split(frame.area());

            let items: Vec<ListItem> = networks
                .iter()
                .map(|net| {
                    let line = format!("{}  ({}% | {})", net.ssid, net.signal, net.security);
                    ListItem::new(line)
                })
                .collect();

            let list = List::new(items)
                .block(
                    Block::default()
                        .title(" avnm — Live Wi-Fi Scanner ")
                        .borders(Borders::ALL),
                )
                .highlight_style(
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                )
                .highlight_symbol("▸ ");

            frame.render_stateful_widget(list, chunks[0], &mut state);

            let status = Paragraph::new(status_msg.as_str())
                .block(Block::default().borders(Borders::ALL).title(" Status "));
            frame.render_widget(status, chunks[1]);
        })?;

        // Poll keyboard input (100ms timeout keeps the loop responsive to background scans)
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
    }

    // Always restore the terminal before returning
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(selected_ssid)
}
