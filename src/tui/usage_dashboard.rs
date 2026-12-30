//! Standalone TUI displaying live download/upload Braille graphs and per-application traffic.
//!
//! Exports [`crate::tui::usage_dashboard::run_usage_dashboard`].

use std::{
    io,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use chrono::Local;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Paragraph},
};

use crate::{
    backend::linux::nethogs::{self, AppUsage},
    network,
    tui::{
        theme,
        widgets::{
            self, TerminalSession, ThroughputHistory, render_active_apps_table,
            render_braille_graph, render_keybind_bar,
        },
    },
};

/// Runs a full-screen live bandwidth dashboard for the specified network interface.
///
/// When `nethogs` is available on `PATH`, spawns a background thread calling
/// [`nethogs::stream_per_app_usage`] to populate the per-application table. Reads interface
/// counters once per second to update high-resolution Braille download/upload graphs, peak rates,
/// and session totals while polling keyboard input every 100 milliseconds. Exits when `q` or
/// `Esc` is pressed.
///
/// # Arguments
///
/// * `interface` - Name of the network interface to monitor.
///
/// # Returns
///
/// `Ok(())` after restoring the terminal on exit.
///
/// # Errors
///
/// Returns an [`io::Error`] if entering/leaving raw mode, manipulating the alternate screen,
/// drawing frames, polling/reading terminal events, or showing the cursor fails.
///
/// # Side Effects
///
/// May spawn a background thread running `nethogs`, reads `/sys/class/net` via
/// `read_iface_bytes`, and switches the terminal into raw mode and alternate screen until exit.
pub fn run_usage_dashboard(interface: &str) -> io::Result<()> {
    let (tx, rx) = mpsc::channel::<Vec<AppUsage>>();
    let iface = interface.to_string();
    let has_nethogs = crate::backend::command::command_exists("nethogs");
    let root = widgets::is_root();

    if has_nethogs {
        thread::spawn(move || {
            nethogs::stream_per_app_usage(&iface, tx);
        });
    }

    let mut session = TerminalSession::enter()?;

    let mut history = ThroughputHistory::new();
    let mut apps: Vec<AppUsage> = Vec::new();
    let (mut prev_rx, mut prev_tx) = read_iface_bytes(interface);
    let mut last_tick = Instant::now();

    loop {
        while let Ok(latest_apps) = rx.try_recv() {
            apps = latest_apps;
        }

        if last_tick.elapsed() >= Duration::from_secs(1) {
            last_tick = Instant::now();
            let (curr_rx, curr_tx) = read_iface_bytes(interface);
            let rx_delta = curr_rx.saturating_sub(prev_rx);
            let tx_delta = curr_tx.saturating_sub(prev_tx);
            prev_rx = curr_rx;
            prev_tx = curr_tx;
            history.push(rx_delta, tx_delta);
        }

        let rx_vec = history.rx_samples();
        let tx_vec = history.tx_samples();
        let clock = Local::now().format("%H:%M:%S").to_string();
        let (nh_label, nh_color) = widgets::nethogs_badge(has_nethogs, root, !apps.is_empty());

        session.terminal.draw(|frame| {
            let area = frame.area();
            widgets::fill_background(frame, area);

            let main_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3),
                    Constraint::Percentage(44),
                    Constraint::Min(8),
                    Constraint::Length(1),
                ])
                .split(area);

            let header_block = Block::default()
                .borders(Borders::ALL)
                .border_type(BorderType::Rounded)
                .border_style(Style::default().fg(theme::BORDER))
                .style(theme::surface_style());
            let header_inner = header_block.inner(main_chunks[0]);
            frame.render_widget(header_block, main_chunks[0]);

            let h_cols = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Min(28), Constraint::Min(24)])
                .split(header_inner);
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::raw(" "),
                    Span::styled(
                        format!("avnm v{}", env!("CARGO_PKG_VERSION")),
                        Style::default()
                            .fg(theme::BORDER_FOCUSED)
                            .add_modifier(Modifier::BOLD),
                    ),
                    Span::styled(" │ ", Style::default().fg(theme::BORDER)),
                    Span::styled("Live Usage", theme::accent_bold_style()),
                    Span::styled(" │ ", Style::default().fg(theme::BORDER)),
                    Span::styled(interface.to_string(), theme::text_bold_style()),
                ])),
                h_cols[0],
            );
            frame.render_widget(
                Paragraph::new(Line::from(vec![
                    Span::styled(clock.clone(), theme::muted_style()),
                    Span::raw("  "),
                    Span::styled(
                        format!("[{nh_label}]"),
                        Style::default().fg(nh_color).add_modifier(Modifier::BOLD),
                    ),
                    Span::raw(" "),
                ]))
                .alignment(Alignment::Right),
                h_cols[1],
            );

            if main_chunks[1].width >= 78 {
                let graph_chunks = Layout::default()
                    .direction(Direction::Horizontal)
                    .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                    .split(main_chunks[1]);

                render_braille_graph(
                    frame,
                    graph_chunks[0],
                    "↓ Download",
                    &rx_vec,
                    history.rx_speed,
                    history.peak_rx,
                    history.session_rx,
                    theme::RX,
                    true,
                );
                render_braille_graph(
                    frame,
                    graph_chunks[1],
                    "↑ Upload",
                    &tx_vec,
                    history.tx_speed,
                    history.peak_tx,
                    history.session_tx,
                    theme::TX,
                    false,
                );
            } else {
                let graph_chunks = Layout::default()
                    .direction(Direction::Vertical)
                    .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                    .split(main_chunks[1]);

                render_braille_graph(
                    frame,
                    graph_chunks[0],
                    "↓ Download",
                    &rx_vec,
                    history.rx_speed,
                    history.peak_rx,
                    history.session_rx,
                    theme::RX,
                    true,
                );
                render_braille_graph(
                    frame,
                    graph_chunks[1],
                    "↑ Upload",
                    &tx_vec,
                    history.tx_speed,
                    history.peak_tx,
                    history.session_tx,
                    theme::TX,
                    false,
                );
            }

            let table_title = format!("Active Apps ({interface})");
            render_active_apps_table(
                frame,
                main_chunks[2],
                &table_title,
                &apps,
                has_nethogs,
                false,
            );

            render_keybind_bar(
                frame,
                main_chunks[3],
                &[("q/Esc", "Quit"), ("Sorted", "Highest bandwidth")],
            );
        })?;

        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press
                    && matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
                {
                    break;
                }
            }
        }
    }

    session.restore()?;
    Ok(())
}

/// Reads cumulative `(rx_bytes, tx_bytes)` counters for a named interface.
fn read_iface_bytes(interface: &str) -> (u64, u64) {
    network::list_interfaces()
        .ok()
        .and_then(|list| list.into_iter().find(|i| i.name == interface))
        .map(|i| (i.rx_bytes.unwrap_or(0), i.tx_bytes.unwrap_or(0)))
        .unwrap_or((0, 0))
}
