//! Standalone TUI displaying live download/upload sparklines and per-application traffic.
//!
//! Exports [`crate::tui::usage_dashboard::run_usage_dashboard`].

use std::{collections::VecDeque, io, sync::mpsc, thread, time::Duration};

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
    widgets::{Block, Borders, Cell, Paragraph, Row, Sparkline, Table},
};

use crate::{
    backend::linux::nethogs::{self, AppUsage},
    cli::output,
    network,
};

/// Number of speed samples retained for download and upload sparklines.
const HISTORY_LEN: usize = 60;

/// Runs a full-screen live bandwidth dashboard for the specified network interface.
///
/// When `nethogs` is available on `PATH`, spawns a background thread calling
/// [`nethogs::stream_per_app_usage`] to populate the per-application table. On each loop iteration
/// (polling for keyboard input for up to 1 second), reads interface counters to update download
/// and upload speed sparklines. Exits when `q` or `Esc` is pressed.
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

    if has_nethogs {
        thread::spawn(move || {
            nethogs::stream_per_app_usage(&iface, tx);
        });
    }

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut rx_history: VecDeque<u64> = VecDeque::from(vec![0; HISTORY_LEN]);
    let mut tx_history: VecDeque<u64> = VecDeque::from(vec![0; HISTORY_LEN]);
    let mut apps: Vec<AppUsage> = Vec::new();

    let (mut prev_rx, mut prev_tx) = read_iface_bytes(interface);

    loop {
        // Pull latest per-app data (non-blocking)
        while let Ok(latest_apps) = rx.try_recv() {
            apps = latest_apps;
        }

        // Update interface speed every loop tick (~1s)
        let (curr_rx, curr_tx) = read_iface_bytes(interface);
        let rx_speed = curr_rx.saturating_sub(prev_rx);
        let tx_speed = curr_tx.saturating_sub(prev_tx);
        prev_rx = curr_rx;
        prev_tx = curr_tx;

        rx_history.pop_front();
        rx_history.push_back(rx_speed);
        tx_history.pop_front();
        tx_history.push_back(tx_speed);

        let rx_vec: Vec<u64> = rx_history.iter().copied().collect();
        let tx_vec: Vec<u64> = tx_history.iter().copied().collect();

        terminal.draw(|frame| {
            let main_chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(7),
                    Constraint::Min(8),
                    Constraint::Length(3),
                ])
                .split(frame.area());

            let graph_chunks = Layout::default()
                .direction(Direction::Horizontal)
                .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
                .split(main_chunks[0]);

            let rx_spark = Sparkline::default()
                .block(
                    Block::default()
                        .title(format!(
                            " ↓ Download ({}/s) ",
                            output::format_bytes(rx_speed)
                        ))
                        .borders(Borders::ALL),
                )
                .data(&rx_vec)
                .style(Style::default().fg(Color::Green));
            frame.render_widget(rx_spark, graph_chunks[0]);

            let tx_spark = Sparkline::default()
                .block(
                    Block::default()
                        .title(format!(" ↑ Upload ({}/s) ", output::format_bytes(tx_speed)))
                        .borders(Borders::ALL),
                )
                .data(&tx_vec)
                .style(Style::default().fg(Color::Cyan));
            frame.render_widget(tx_spark, graph_chunks[1]);

            let rows: Vec<Row> = if apps.is_empty() {
                vec![Row::new(vec![
                    Cell::from("-"),
                    Cell::from(if has_nethogs {
                        "No active per-app traffic yet (tip: run with sudo for per-app data)"
                    } else {
                        "nethogs not installed (sudo apt install nethogs)"
                    }),
                    Cell::from("0.0"),
                    Cell::from("0.0"),
                ])]
            } else {
                apps.iter()
                    .map(|app| {
                        Row::new(vec![
                            Cell::from(app.pid.clone()),
                            Cell::from(app.name.clone()),
                            Cell::from(format!("{:.1} KB/s", app.rx_kbps))
                                .style(Style::default().fg(Color::Green)),
                            Cell::from(format!("{:.1} KB/s", app.tx_kbps))
                                .style(Style::default().fg(Color::Cyan)),
                        ])
                    })
                    .collect()
            };

            let table = Table::new(
                rows,
                [
                    Constraint::Length(8),
                    Constraint::Min(24),
                    Constraint::Length(14),
                    Constraint::Length(14),
                ],
            )
            .header(
                Row::new(vec!["PID", "Application", "↓ Down", "↑ Up"]).style(
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
            )
            .block(
                Block::default()
                    .title(format!(" avnm — Live App Usage ({interface}) "))
                    .borders(Borders::ALL),
            );
            frame.render_widget(table, main_chunks[1]);

            let footer = Paragraph::new("q / Esc: Quit  |  Sorted by highest bandwidth")
                .block(Block::default().borders(Borders::ALL));
            frame.render_widget(footer, main_chunks[2]);
        })?;

        if event::poll(Duration::from_secs(1))? {
            if let Event::Key(key) = event::read()? {
                if key.kind == KeyEventKind::Press
                    && matches!(key.code, KeyCode::Char('q') | KeyCode::Esc)
                {
                    break;
                }
            }
        }
    }

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(())
}

/// Reads cumulative `(rx_bytes, tx_bytes)` counters for a named interface.
///
/// # Arguments
///
/// * `interface` - Interface name to look up.
///
/// # Returns
///
/// `(rx_bytes, tx_bytes)` defaulting missing counters, absent interfaces, or listing failures to
/// `0`.
///
/// # Side Effects
///
/// Queries `/sys/class/net` via [`network::list_interfaces`].
fn read_iface_bytes(interface: &str) -> (u64, u64) {
    network::list_interfaces()
        .ok()
        .and_then(|list| list.into_iter().find(|i| i.name == interface))
        .map(|i| (i.rx_bytes.unwrap_or(0), i.tx_bytes.unwrap_or(0)))
        .unwrap_or((0, 0))
}
