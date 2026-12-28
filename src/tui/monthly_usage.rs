//! Standalone TUI displaying a horizontal bar chart of monthly per-application data usage.
//!
//! Exports [`crate::tui::monthly_usage::show_monthly_apps_tui`].

use std::{io, time::Duration};

use chrono::Local;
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
    text::Line,
    widgets::{Bar, BarChart, BarGroup, Block, Borders, Paragraph},
};

use crate::{cli::output, storage::usage};

/// Opens a full-screen TUI chart showing up to 12 top applications for the current month.
///
/// Loads [`usage::UsageHistory`] once at startup, extracts entries for the current local month
/// (`YYYY-MM`), sorts them descending by `rx_bytes + tx_bytes`, and renders a horizontal bar
/// chart (or an informational notice when no data is recorded). Exits when `q` or `Esc` is
/// pressed.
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
/// Reads `/var/lib/avnm/usage.toml` and switches the terminal into raw mode and alternate screen
/// until exit.
pub fn show_monthly_apps_tui() -> io::Result<()> {
    let month_key = Local::now().format("%Y-%m").to_string();
    let history = usage::load_usage();

    let mut apps: Vec<(String, u64, u64)> = history
        .monthly_apps
        .get(&month_key)
        .map(|m| {
            m.iter()
                .map(|(name, c)| (name.clone(), c.rx_bytes, c.tx_bytes))
                .collect()
        })
        .unwrap_or_default();

    apps.sort_by(|a, b| (b.1 + b.2).cmp(&(a.1 + a.2)));
    let top_apps: Vec<(String, u64, u64)> = apps.into_iter().take(12).collect();

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    loop {
        terminal.draw(|frame| {
            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Min(10),
                    Constraint::Length(3),
                ])
                .split(frame.area());

            if top_apps.is_empty() {
                let empty = Paragraph::new(
                    "No monthly per-app data recorded yet.\nStart the collector with: sudo avnm usage-daemon",
                )
                .block(
                    Block::default()
                        .title(format!(" avnm — App Data Usage ({month_key}) "))
                        .borders(Borders::ALL),
                );
                frame.render_widget(empty, chunks[0]);
            } else {
                let bars: Vec<Bar> = top_apps
                    .iter()
                    .map(|(name, rx, tx)| {
                        let total = rx + tx;
                        Bar::default()
                            .value(total)
                            .label(Line::from(name.clone()))
                            .text_value(output::format_bytes(total))
                            .style(Style::default().fg(Color::Cyan))
                    })
                    .collect();

                let chart = BarChart::default()
                    .block(
                        Block::default()
                            .title(format!(" avnm — Monthly App Data Usage ({month_key}) "))
                            .borders(Borders::ALL),
                    )
                    .data(BarGroup::default().bars(&bars))
                    .bar_width(1)
                    .bar_gap(1)
                    .direction(Direction::Horizontal)
                    .value_style(
                        Style::default()
                            .fg(Color::Yellow)
                            .add_modifier(Modifier::BOLD),
                    );

                frame.render_widget(chart, chunks[0]);
            }

            let footer = Paragraph::new("q / Esc: Quit  |  Grouped by app name for the current month")
                .block(Block::default().borders(Borders::ALL));
            frame.render_widget(footer, chunks[1]);
        })?;

        if event::poll(Duration::from_millis(150))? {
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
