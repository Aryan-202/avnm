//! Standalone TUI displaying proportional horizontal bars of monthly per-application data usage.
//!
//! Exports [`crate::tui::monthly_usage::show_monthly_apps_tui`].

use std::{io, time::Duration};

use chrono::Local;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::layout::{Constraint, Direction, Layout};

use crate::tui::widgets::{self, TerminalSession, render_keybind_bar, render_monthly_apps_panel};

/// Opens a full-screen TUI showing up to 12 top applications for the current month.
///
/// Loads `/var/lib/avnm/usage.toml` at startup (and reloads on `r`), extracts entries for the
/// current local month (`YYYY-MM`), sorts them descending by `rx_bytes + tx_bytes`, and renders
/// a summary strip with proportional horizontal bars and percentage shares (or an informational
/// empty-state notice). Exits when `q` or `Esc` is pressed.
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
    let mut monthly = widgets::load_monthly_snapshot(&month_key);

    let mut session = TerminalSession::enter()?;

    loop {
        session.terminal.draw(|frame| {
            let area = frame.area();
            widgets::fill_background(frame, area);

            let chunks = Layout::default()
                .direction(Direction::Vertical)
                .constraints([Constraint::Min(10), Constraint::Length(1)])
                .split(area);

            render_monthly_apps_panel(
                frame,
                chunks[0],
                &month_key,
                &monthly.top_apps,
                monthly.total_bytes,
                monthly.total_app_count,
            );

            render_keybind_bar(
                frame,
                chunks[1],
                &[
                    ("r", "Refresh"),
                    ("q/Esc", "Quit"),
                    ("Grouped", "Top 12 apps this month"),
                ],
            );
        })?;

        if event::poll(Duration::from_millis(150))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }
                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Char('r') => {
                        monthly = widgets::load_monthly_snapshot(&month_key);
                    }
                    _ => {}
                }
            }
        }
    }

    session.restore()?;
    Ok(())
}
