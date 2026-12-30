//! Reusable `btop`-style widgets and pure formatting helpers shared by all `avnm` TUIs.
//!
//! Exports terminal lifecycle management ([`TerminalSession`]), Braille throughput graphs,
//! Wi-Fi signal meters, security badges, monthly usage horizontal bars, keybind footers, and
//! hardware-free pure calculation helpers.

use std::{
    collections::VecDeque,
    io::{self, Stdout},
};

use crossterm::{
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    symbols::Marker,
    text::{Line, Span},
    widgets::{
        Block, Cell, Paragraph, Row, Table, TableState,
        canvas::{Canvas, Line as CanvasLine},
    },
};

use crate::{
    backend::linux::{nethogs::AppUsage, nm::ScannedNetwork},
    cli::output,
    network::interface::{InterfaceKind, OperationalState},
    storage::usage,
    tui::theme,
};

/// Number of one-second samples retained for live download and upload throughput graphs.
pub const HISTORY_LEN: usize = 120;

/// Rotating Braille spinner frames for active background scans.
pub const SPINNER_FRAMES: [&str; 10] = ["⠋", "⠙", "⠹", "⠸", "⠼", "⠴", "⠦", "⠧", "⠇", "⠏"];

/// Minimum Y-axis ceiling (bytes/sec) used when rendering throughput graphs with flat zero data.
pub const MIN_GRAPH_CEILING: u64 = 1024;

/// RAII wrapper that initializes raw mode and alternate screen and restores the terminal on drop.
///
/// Also installs a panic hook wrapper so unexpected panics restore the terminal before printing
/// the panic report.
pub struct TerminalSession {
    /// Underlying `ratatui` terminal instance.
    pub terminal: Terminal<CrosstermBackend<Stdout>>,
}

impl TerminalSession {
    /// Switches stdout into raw mode and alternate screen, returning an active session.
    ///
    /// # Errors
    ///
    /// Returns an [`io::Error`] if enabling raw mode, entering the alternate screen, or creating
    /// the `ratatui` terminal fails.
    pub fn enter() -> io::Result<Self> {
        enable_raw_mode()?;
        let mut stdout = io::stdout();
        if let Err(err) = execute!(stdout, EnterAlternateScreen) {
            let _ = disable_raw_mode();
            return Err(err);
        }
        let backend = CrosstermBackend::new(stdout);
        let terminal = match Terminal::new(backend) {
            Ok(term) => term,
            Err(err) => {
                let mut out = io::stdout();
                let _ = execute!(out, LeaveAlternateScreen);
                let _ = disable_raw_mode();
                return Err(err);
            }
        };

        let prev_hook = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            let _ = disable_raw_mode();
            let mut out = io::stdout();
            let _ = execute!(out, LeaveAlternateScreen);
            let _ = crossterm::execute!(out, crossterm::cursor::Show);
            prev_hook(info);
        }));

        Ok(Self { terminal })
    }

    /// Explicitly restores terminal state and returns any I/O error encountered.
    ///
    /// # Errors
    ///
    /// Returns an [`io::Error`] if leaving raw mode, exiting the alternate screen, or showing
    /// the cursor fails.
    pub fn restore(&mut self) -> io::Result<()> {
        disable_raw_mode()?;
        execute!(self.terminal.backend_mut(), LeaveAlternateScreen)?;
        self.terminal.show_cursor()?;
        Ok(())
    }
}

impl Drop for TerminalSession {
    fn drop(&mut self) {
        let _ = disable_raw_mode();
        let _ = execute!(self.terminal.backend_mut(), LeaveAlternateScreen);
        let _ = self.terminal.show_cursor();
    }
}

/// Returns the Braille spinner glyph for the given tick count.
pub fn spinner_frame(tick: usize) -> &'static str {
    SPINNER_FRAMES[tick % SPINNER_FRAMES.len()]
}

/// Checks whether the current process is running with effective UID `0`.
///
/// Reads `/proc/self/status` without external dependencies. Returns `false` if unavailable.
pub fn is_root() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|content| {
            content.lines().find_map(|line| {
                line.strip_prefix("Uid:")
                    .and_then(|rest| rest.split_whitespace().nth(1))
                    .map(|euid| euid == "0")
            })
        })
        .unwrap_or(false)
}

/// Fills `area` with the dark `btop` base background color.
pub fn fill_background(frame: &mut Frame, area: Rect) {
    frame.render_widget(Block::default().style(theme::base_style()), area);
}

/// Parses a Wi-Fi signal string (e.g. `"78"`, `"78%"`, or `"?"`) into a clamped `0..=100` integer.
pub fn parse_signal(signal: &str) -> u8 {
    let trimmed = signal.trim().trim_end_matches('%').trim();
    trimmed
        .parse::<u32>()
        .ok()
        .map(|v| v.min(100) as u8)
        .unwrap_or(0)
}

/// Returns the theme color for a Wi-Fi signal percentage (`>= 70` green, `40..=69` cyan, `< 40` red).
pub fn signal_color(percent: u8) -> Color {
    if percent >= 70 {
        theme::RX
    } else if percent >= 40 {
        theme::TX
    } else {
        theme::DANGER
    }
}

/// Renders a fixed-width Unicode block bar using `█` (filled) and `░` (empty).
///
/// `percent` is clamped to `0.0..=100.0` (with non-finite values treated as `0.0`).
pub fn bar_segments(percent: f64, width: usize) -> (String, String) {
    if width == 0 {
        return (String::new(), String::new());
    }
    let clamped = if percent.is_finite() {
        percent.clamp(0.0, 100.0)
    } else {
        0.0
    };
    let filled = ((clamped / 100.0) * width as f64).round() as usize;
    let filled = filled.min(width);
    let empty = width - filled;
    ("█".repeat(filled), "░".repeat(empty))
}

/// Renders a combined filled + empty bar string (e.g. `"████░░"`).
pub fn render_bar_string(percent: f64, width: usize) -> String {
    let (filled, empty) = bar_segments(percent, width);
    format!("{filled}{empty}")
}

/// Builds a colored inline Wi-Fi signal meter [`Line`] with threshold-colored blocks.
pub fn signal_bar_line(percent: u8, width: usize) -> Line<'static> {
    let (filled, empty) = bar_segments(f64::from(percent), width);
    Line::from(vec![
        Span::styled(filled, Style::default().fg(signal_color(percent))),
        Span::styled(empty, Style::default().fg(theme::BORDER)),
    ])
}

/// Returns a compact colored security label badge (`WPA3`, `WPA2`, `WPA`, `WEP`, or `Open`).
pub fn security_badge_parts(security: &str) -> (&'static str, Color) {
    let upper = security.trim().to_ascii_uppercase();
    if upper.contains("WPA3") {
        ("WPA3", theme::RX)
    } else if upper.contains("WPA2") {
        ("WPA2", theme::TX)
    } else if upper.contains("WPA") {
        ("WPA", theme::ACCENT)
    } else if upper.contains("WEP") {
        ("WEP", theme::ACCENT)
    } else if upper.is_empty() || upper == "OPEN" || upper == "--" {
        ("Open", theme::DANGER)
    } else {
        ("Other", theme::TEXT_MUTED)
    }
}

/// Builds a styled security badge [`Line`] for a table cell.
pub fn security_badge_line(security: &str) -> Line<'static> {
    let (label, color) = security_badge_parts(security);
    Line::from(Span::styled(
        format!("[{label}]"),
        Style::default().fg(color).add_modifier(Modifier::BOLD),
    ))
}

/// Computes the percentage share of `part` within `total` (`0.0` when `total == 0`).
pub fn percentage_share(part: u64, total: u64) -> f64 {
    if total == 0 {
        0.0
    } else {
        ((part as f64) / (total as f64)) * 100.0
    }
}

/// Computes the floating-point percentage share of `part` within `total` (`0.0` when invalid).
pub fn f64_percentage_share(part: f64, total: f64) -> f64 {
    if !part.is_finite() || !total.is_finite() || total <= 0.0 || part <= 0.0 {
        0.0
    } else {
        ((part / total) * 100.0).min(100.0)
    }
}

/// Builds a compact inline share bar [`Line`] colored with `color`.
pub fn share_bar_line(percent: f64, width: usize, color: Color) -> Line<'static> {
    let (filled, empty) = bar_segments(percent, width);
    Line::from(vec![
        Span::styled(filled, Style::default().fg(color)),
        Span::styled(empty, Style::default().fg(theme::BORDER)),
    ])
}

/// Maps an [`OperationalState`] to a concise badge label and semantic theme color.
pub fn state_badge(state: &OperationalState) -> (&'static str, Color) {
    match state {
        OperationalState::Up => ("UP", theme::RX),
        OperationalState::Down => ("DOWN", theme::DANGER),
        OperationalState::Dormant => ("DORM", theme::TX),
        OperationalState::Unknown => ("UNK", theme::TEXT_MUTED),
    }
}

/// Maps an [`InterfaceKind`] to a concise display label.
pub fn kind_label(kind: &InterfaceKind) -> &'static str {
    match kind {
        InterfaceKind::Wifi => "Wi-Fi",
        InterfaceKind::Ethernet => "Eth",
        InterfaceKind::Loopback => "Loop",
        InterfaceKind::Other => "Other",
    }
}

/// Truncates a string to at most `max_chars` characters, appending `…` when truncated.
pub fn truncate_chars(text: &str, max_chars: usize) -> String {
    if max_chars == 0 {
        return String::new();
    }
    let count = text.chars().count();
    if count <= max_chars {
        return text.to_string();
    }
    if max_chars == 1 {
        return "…".to_string();
    }
    let mut out: String = text.chars().take(max_chars - 1).collect();
    out.push('…');
    out
}

/// Tracks fixed-length download/upload rate histories, peak rates, and session totals.
pub struct ThroughputHistory {
    /// Rolling history of receive rates in bytes per second.
    rx: VecDeque<u64>,
    /// Rolling history of transmit rates in bytes per second.
    tx: VecDeque<u64>,
    /// Latest measured receive speed in bytes per second.
    pub rx_speed: u64,
    /// Latest measured transmit speed in bytes per second.
    pub tx_speed: u64,
    /// Highest observed receive speed in bytes per second during the session.
    pub peak_rx: u64,
    /// Highest observed transmit speed in bytes per second during the session.
    pub peak_tx: u64,
    /// Cumulative received bytes observed since session start.
    pub session_rx: u64,
    /// Cumulative transmitted bytes observed since session start.
    pub session_tx: u64,
}

impl ThroughputHistory {
    /// Creates a new zero-initialized tracker retaining `HISTORY_LEN` samples.
    pub fn new() -> Self {
        Self::with_capacity(HISTORY_LEN)
    }

    /// Creates a new zero-initialized tracker retaining `capacity` samples.
    pub fn with_capacity(capacity: usize) -> Self {
        let cap = capacity.max(2);
        Self {
            rx: VecDeque::from(vec![0; cap]),
            tx: VecDeque::from(vec![0; cap]),
            rx_speed: 0,
            tx_speed: 0,
            peak_rx: 0,
            peak_tx: 0,
            session_rx: 0,
            session_tx: 0,
        }
    }

    /// Appends a new `(rx_delta, tx_delta)` sample and updates peaks and session totals.
    pub fn push(&mut self, rx_delta: u64, tx_delta: u64) {
        self.rx_speed = rx_delta;
        self.tx_speed = tx_delta;
        self.peak_rx = self.peak_rx.max(rx_delta);
        self.peak_tx = self.peak_tx.max(tx_delta);
        self.session_rx = self.session_rx.saturating_add(rx_delta);
        self.session_tx = self.session_tx.saturating_add(tx_delta);

        self.rx.pop_front();
        self.rx.push_back(rx_delta);
        self.tx.pop_front();
        self.tx.push_back(tx_delta);
    }

    /// Returns a contiguous snapshot of the receive history buffer.
    pub fn rx_samples(&self) -> Vec<u64> {
        self.rx.iter().copied().collect()
    }

    /// Returns a contiguous snapshot of the transmit history buffer.
    pub fn tx_samples(&self) -> Vec<u64> {
        self.tx.iter().copied().collect()
    }
}

impl Default for ThroughputHistory {
    fn default() -> Self {
        Self::new()
    }
}

/// Returns the maximum value in `samples`, or `0` if empty.
pub fn series_peak(samples: &[u64]) -> u64 {
    samples.iter().copied().max().unwrap_or(0)
}

/// Computes a smooth Y-axis ceiling for a graph series with 12% headroom and a minimum floor.
pub fn graph_ceiling(samples: &[u64], min_floor: u64) -> f64 {
    let peak = series_peak(samples).max(min_floor);
    (peak as f64) * 1.12
}

/// Computes a shared Y-axis ceiling across two graph series with 12% headroom.
pub fn dual_graph_ceiling(rx: &[u64], tx: &[u64], min_floor: u64) -> f64 {
    let peak = series_peak(rx).max(series_peak(tx)).max(min_floor);
    (peak as f64) * 1.12
}

/// Returns the trailing window of at most `max_points` samples so graphs align to the right edge.
pub fn window_samples(samples: &[u64], max_points: usize) -> &[u64] {
    if max_points == 0 {
        return &[];
    }
    if samples.len() > max_points {
        &samples[samples.len() - max_points..]
    } else {
        samples
    }
}

/// Renders a single high-resolution Braille throughput graph inside a rounded `btop` block.
///
/// The inline border title displays the label, current rate, peak rate, and session total.
#[allow(clippy::too_many_arguments)]
pub fn render_braille_graph(
    frame: &mut Frame,
    area: Rect,
    label: &str,
    samples: &[u64],
    current: u64,
    peak: u64,
    session_total: u64,
    color: Color,
    focused: bool,
) {
    let block = if area.width >= 68 {
        let title = Line::from(vec![
            Span::raw(" "),
            Span::styled(
                format!("[{label}]"),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {}/s", output::format_bytes(current)),
                theme::text_bold_style(),
            ),
            Span::styled(" ── ", theme::muted_style()),
            Span::styled(
                format!("peak {}/s", output::format_bytes(peak)),
                theme::muted_style(),
            ),
            Span::styled(" ── ", theme::muted_style()),
            Span::styled(
                format!("Σ {}", output::format_bytes(session_total)),
                theme::accent_style(),
            ),
            Span::raw(" "),
        ]);
        theme::panel_block(title, focused)
    } else {
        let title = Line::from(vec![
            Span::raw(" "),
            Span::styled(
                format!("[{label}]"),
                Style::default().fg(color).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!(" {}/s", output::format_bytes(current)),
                theme::text_bold_style(),
            ),
            Span::raw(" "),
        ]);
        let bottom = Line::from(vec![
            Span::raw(" "),
            Span::styled(
                format!("peak {}/s", output::format_bytes(peak)),
                theme::muted_style(),
            ),
            Span::styled(" │ ", Style::default().fg(theme::BORDER)),
            Span::styled(
                format!("Σ {}", output::format_bytes(session_total)),
                theme::accent_style(),
            ),
            Span::raw(" "),
        ]);
        theme::panel_block(title, focused).title_bottom(bottom)
    };
    if area.height < 3 || area.width < 6 {
        frame.render_widget(block, area);
        return;
    }

    let inner_w = area.width.saturating_sub(2) as usize;
    let max_points = (inner_w * 2).max(2);
    let data = window_samples(samples, max_points);
    let y_max = graph_ceiling(data, MIN_GRAPH_CEILING);
    let x_max = data.len().saturating_sub(1).max(1) as f64;

    let canvas = Canvas::default()
        .block(block)
        .background_color(theme::BG)
        .marker(Marker::Braille)
        .x_bounds([0.0, x_max])
        .y_bounds([0.0, y_max])
        .paint(|ctx| {
            // Subtle horizontal reference grid at 50%
            ctx.draw(&CanvasLine {
                x1: 0.0,
                y1: y_max * 0.5,
                x2: x_max,
                y2: y_max * 0.5,
                color: theme::BORDER,
            });
            for (i, pair) in data.windows(2).enumerate() {
                ctx.draw(&CanvasLine {
                    x1: i as f64,
                    y1: pair[0] as f64,
                    x2: (i + 1) as f64,
                    y2: pair[1] as f64,
                    color,
                });
            }
        });

    frame.render_widget(canvas, area);
}

/// Renders an overlaid RX (green) + TX (cyan) Braille graph inside a rounded `btop` block.
#[allow(clippy::too_many_arguments)]
pub fn render_dual_braille_graph(
    frame: &mut Frame,
    area: Rect,
    rx_samples: &[u64],
    tx_samples: &[u64],
    history: &ThroughputHistory,
    focused: bool,
) {
    let title = Line::from(vec![
        Span::raw(" "),
        Span::styled("Live Throughput", theme::accent_bold_style()),
        Span::raw(" "),
        Span::styled(
            format!("↓ {}/s", output::format_bytes(history.rx_speed)),
            theme::rx_bold_style(),
        ),
        Span::raw(" "),
        Span::styled(
            format!("↑ {}/s", output::format_bytes(history.tx_speed)),
            theme::tx_bold_style(),
        ),
        Span::raw(" "),
    ]);

    let bottom_legend = Line::from(vec![
        Span::raw(" "),
        Span::styled(
            format!(
                "peak ↓{}/s ↑{}/s",
                output::format_bytes(history.peak_rx),
                output::format_bytes(history.peak_tx)
            ),
            theme::muted_style(),
        ),
        Span::styled("  │  ", Style::default().fg(theme::BORDER)),
        Span::styled(
            format!(
                "Σ ↓{} ↑{}",
                output::format_bytes(history.session_rx),
                output::format_bytes(history.session_tx)
            ),
            theme::accent_style(),
        ),
        Span::raw(" "),
    ]);

    let block = theme::panel_block(title, focused).title_bottom(bottom_legend);
    if area.height < 3 || area.width < 6 {
        frame.render_widget(block, area);
        return;
    }

    let inner_w = area.width.saturating_sub(2) as usize;
    let max_points = (inner_w * 2).max(2);
    let rx = window_samples(rx_samples, max_points);
    let tx = window_samples(tx_samples, max_points);
    let y_max = dual_graph_ceiling(rx, tx, MIN_GRAPH_CEILING);
    let len = rx.len().max(tx.len());
    let x_max = len.saturating_sub(1).max(1) as f64;

    let canvas = Canvas::default()
        .block(block)
        .background_color(theme::BG)
        .marker(Marker::Braille)
        .x_bounds([0.0, x_max])
        .y_bounds([0.0, y_max])
        .paint(|ctx| {
            ctx.draw(&CanvasLine {
                x1: 0.0,
                y1: y_max * 0.5,
                x2: x_max,
                y2: y_max * 0.5,
                color: theme::BORDER,
            });
            for (i, pair) in tx.windows(2).enumerate() {
                ctx.draw(&CanvasLine {
                    x1: i as f64,
                    y1: pair[0] as f64,
                    x2: (i + 1) as f64,
                    y2: pair[1] as f64,
                    color: theme::TX,
                });
            }
            for (i, pair) in rx.windows(2).enumerate() {
                ctx.draw(&CanvasLine {
                    x1: i as f64,
                    y1: pair[0] as f64,
                    x2: (i + 1) as f64,
                    y2: pair[1] as f64,
                    color: theme::RX,
                });
            }
        });

    frame.render_widget(canvas, area);
}

/// Renders a single-line compact footer bar with colored `[Key] Action` badges.
pub fn render_keybind_bar(frame: &mut Frame, area: Rect, bindings: &[(&str, &str)]) {
    let mut spans = vec![Span::raw(" ")];
    for (idx, (key, label)) in bindings.iter().enumerate() {
        if idx > 0 {
            spans.push(Span::raw("  "));
        }
        spans.push(Span::styled(
            format!("[{key}]"),
            Style::default()
                .fg(theme::BORDER_FOCUSED)
                .add_modifier(Modifier::BOLD),
        ));
        spans.push(Span::styled(format!(" {label}"), theme::text_style()));
    }

    let footer = Paragraph::new(Line::from(spans)).style(theme::surface_style());
    frame.render_widget(footer, area);
}

/// Renders the monthly per-application summary strip and proportional horizontal usage bars.
///
/// Shared by the main dashboard's Monthly Usage tab and the standalone `avnm usage --month` view.
pub fn render_monthly_apps_panel(
    frame: &mut Frame,
    area: Rect,
    month_key: &str,
    top_apps: &[(String, u64, u64)],
    total_bytes: u64,
    total_app_count: usize,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(3), Constraint::Min(6)])
        .split(area);

    let top_consumer = top_apps.first().map(|(name, rx, tx)| {
        let app_total = rx.saturating_add(*tx);
        let share = percentage_share(app_total, total_bytes);
        format!(
            "{} ({}, {:.1}%)",
            truncate_chars(name, 20),
            output::format_bytes(app_total),
            share
        )
    });

    let summary_line = Line::from(vec![
        Span::raw(" "),
        Span::styled("Month: ", theme::muted_style()),
        Span::styled(month_key.to_string(), theme::accent_bold_style()),
        Span::styled("  │  ", Style::default().fg(theme::BORDER)),
        Span::styled("Total: ", theme::muted_style()),
        Span::styled(output::format_bytes(total_bytes), theme::rx_bold_style()),
        Span::styled("  │  ", Style::default().fg(theme::BORDER)),
        Span::styled("Apps: ", theme::muted_style()),
        Span::styled(total_app_count.to_string(), theme::text_bold_style()),
        Span::styled("  │  ", Style::default().fg(theme::BORDER)),
        Span::styled("Top: ", theme::muted_style()),
        Span::styled(
            top_consumer.unwrap_or_else(|| "—".to_string()),
            theme::tx_bold_style(),
        ),
    ]);

    let summary = Paragraph::new(summary_line).block(theme::titled_block("Monthly Summary", false));
    frame.render_widget(summary, chunks[0]);

    let main_title = format!("Top Applications ({month_key})");
    if top_apps.is_empty() {
        let empty = Paragraph::new(vec![
            Line::from(""),
            Line::from(Span::styled(
                "No monthly per-app data recorded yet.",
                theme::text_bold_style(),
            )),
            Line::from(""),
            Line::from(vec![
                Span::styled("Start the collector with: ", theme::muted_style()),
                Span::styled(
                    "sudo avnm usage --install-service",
                    theme::accent_bold_style(),
                ),
            ]),
        ])
        .alignment(Alignment::Center)
        .block(theme::titled_block(&main_title, true));
        frame.render_widget(empty, chunks[1]);
        return;
    }

    let inner_w = chunks[1].width.saturating_sub(2) as usize;
    let rank_w = 3usize;
    let name_w = if inner_w >= 76 { 20 } else { 14 };
    let bytes_w = 11usize;
    let pct_w = 7usize;
    let gaps = 5usize; // spaces between columns + outer margin
    let bar_w = inner_w
        .saturating_sub(rank_w + name_w + bytes_w + pct_w + gaps + 2)
        .max(6);

    let max_app_bytes = top_apps
        .iter()
        .map(|(_, rx, tx)| rx.saturating_add(*tx))
        .max()
        .unwrap_or(0);

    let mut lines: Vec<Line> = Vec::with_capacity(top_apps.len());
    for (idx, (name, rx, tx)) in top_apps.iter().enumerate() {
        let app_total = rx.saturating_add(*tx);
        let bar_pct = percentage_share(app_total, max_app_bytes);
        let month_pct = percentage_share(app_total, total_bytes);
        let (filled, empty) = bar_segments(bar_pct, bar_w);

        let bar_color = match idx {
            0 => theme::RX,
            1 => theme::TX,
            2 => theme::ACCENT,
            _ => theme::BORDER_FOCUSED,
        };

        let display_name = truncate_chars(name, name_w);
        lines.push(Line::from(vec![
            Span::styled(format!(" {:>2} ", idx + 1), theme::muted_style()),
            Span::styled(
                format!("{display_name:<name_w$} "),
                if idx == 0 {
                    theme::text_bold_style()
                } else {
                    theme::text_style()
                },
            ),
            Span::styled(filled, Style::default().fg(bar_color)),
            Span::styled(empty, Style::default().fg(theme::BORDER)),
            Span::styled(
                format!(" {:>bytes_w$}", output::format_bytes(app_total)),
                theme::rx_style(),
            ),
            Span::styled(format!(" {:>5.1}% ", month_pct), theme::muted_style()),
        ]));
    }

    let body = Paragraph::new(lines).block(theme::titled_block(&main_title, true));
    frame.render_widget(body, chunks[1]);
}

/// Aggregated monthly per-application usage snapshot for display in monthly TUI views.
pub struct MonthlySnapshot {
    /// Up to 12 highest-usage apps as `(name, rx_bytes, tx_bytes)` sorted descending.
    pub top_apps: Vec<(String, u64, u64)>,
    /// Combined byte total across *all* apps recorded for the month.
    pub total_bytes: u64,
    /// Total number of distinct apps recorded for the month.
    pub total_app_count: usize,
}

/// Loads monthly per-application data for `month_key` (`YYYY-MM`) from `/var/lib/avnm/usage.toml`.
pub fn load_monthly_snapshot(month_key: &str) -> MonthlySnapshot {
    let history = usage::load_usage();
    let mut apps: Vec<(String, u64, u64)> = history
        .monthly_apps
        .get(month_key)
        .map(|m| {
            m.iter()
                .map(|(name, c)| (name.clone(), c.rx_bytes, c.tx_bytes))
                .collect()
        })
        .unwrap_or_default();

    let total_app_count = apps.len();
    let total_bytes = apps.iter().fold(0u64, |acc, (_, rx, tx)| {
        acc.saturating_add(rx.saturating_add(*tx))
    });

    apps.sort_by_key(|a| std::cmp::Reverse(a.1.saturating_add(a.2)));
    let top_apps = apps.into_iter().take(12).collect();

    MonthlySnapshot {
        top_apps,
        total_bytes,
        total_app_count,
    }
}

/// Returns a concise status badge `(label, color)` for `nethogs` availability.
pub fn nethogs_badge(has_nethogs: bool, root: bool, has_live_apps: bool) -> (&'static str, Color) {
    if !has_nethogs {
        ("nethogs: OFF", theme::DANGER)
    } else if root || has_live_apps {
        ("nethogs: ON", theme::RX)
    } else {
        ("nethogs: SUDO", theme::ACCENT)
    }
}

/// Renders the shared Wi-Fi networks table with inline signal bars and security badges.
pub fn render_wifi_table(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    networks: &[ScannedNetwork],
    state: &mut TableState,
    focused: bool,
) {
    let bar_w = if area.width >= 90 { 12 } else { 8 };
    let rows: Vec<Row> = if networks.is_empty() {
        vec![
            Row::new(vec![
                Cell::from(""),
                Cell::from(""),
                Cell::from(Span::styled(
                    "Waiting for nearby Wi-Fi networks...",
                    theme::muted_style(),
                )),
                Cell::from(""),
            ])
            .style(theme::base_style()),
        ]
    } else {
        networks
            .iter()
            .enumerate()
            .map(|(idx, net)| {
                let pct = parse_signal(&net.signal);
                let pct_text = if net.signal.trim() == "?" {
                    "  ?%".to_string()
                } else {
                    format!("{pct:>3}%")
                };

                Row::new(vec![
                    Cell::from(signal_bar_line(pct, bar_w)),
                    Cell::from(
                        Line::from(Span::styled(
                            pct_text,
                            Style::default().fg(signal_color(pct)),
                        ))
                        .alignment(Alignment::Right),
                    ),
                    Cell::from(Span::styled(net.ssid.clone(), theme::text_style())),
                    Cell::from(security_badge_line(&net.security)),
                ])
                .style(theme::zebra_row_style(idx))
            })
            .collect()
    };

    let header = Row::new(vec![
        Cell::from("Signal"),
        Cell::from(Line::from("  %").alignment(Alignment::Right)),
        Cell::from("SSID"),
        Cell::from("Security"),
    ])
    .style(theme::table_header_style());

    let table = Table::new(
        rows,
        [
            Constraint::Length((bar_w + 1) as u16),
            Constraint::Length(5),
            Constraint::Min(20),
            Constraint::Length(9),
        ],
    )
    .header(header)
    .block(theme::titled_block(title, focused))
    .row_highlight_style(theme::selected_row_style())
    .highlight_symbol("▸ ");

    frame.render_stateful_widget(table, area, state);
}

/// Renders the shared per-application live bandwidth table with inline share bars.
pub fn render_active_apps_table(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    apps: &[AppUsage],
    has_nethogs: bool,
    focused: bool,
) {
    let total_kbps: f64 = apps
        .iter()
        .map(|a| a.rx_kbps.max(0.0) + a.tx_kbps.max(0.0))
        .sum();
    let bar_w = if area.width >= 96 { 12 } else { 8 };

    let rows: Vec<Row> = if apps.is_empty() {
        let message = if has_nethogs {
            "No active per-app traffic (tip: run with sudo for per-app data)"
        } else {
            "nethogs not installed (sudo apt install nethogs)"
        };
        vec![
            Row::new(vec![
                Cell::from(Span::styled("-", theme::muted_style())),
                Cell::from(Span::styled(message, theme::muted_style())),
                Cell::from(Line::from("0.0 KB/s").alignment(Alignment::Right))
                    .style(theme::muted_style()),
                Cell::from(Line::from("0.0 KB/s").alignment(Alignment::Right))
                    .style(theme::muted_style()),
                Cell::from(share_bar_line(0.0, bar_w, theme::BORDER)),
            ])
            .style(theme::base_style()),
        ]
    } else {
        apps.iter()
            .enumerate()
            .map(|(idx, app)| {
                let app_total = app.rx_kbps.max(0.0) + app.tx_kbps.max(0.0);
                let share = f64_percentage_share(app_total, total_kbps);
                let share_color = if app.rx_kbps >= app.tx_kbps {
                    theme::RX
                } else {
                    theme::TX
                };

                Row::new(vec![
                    Cell::from(Span::styled(app.pid.clone(), theme::muted_style())),
                    Cell::from(Span::styled(app.name.clone(), theme::text_style())),
                    Cell::from(
                        Line::from(format!("{:.1} KB/s", app.rx_kbps)).alignment(Alignment::Right),
                    )
                    .style(theme::rx_style()),
                    Cell::from(
                        Line::from(format!("{:.1} KB/s", app.tx_kbps)).alignment(Alignment::Right),
                    )
                    .style(theme::tx_style()),
                    Cell::from(share_bar_line(share, bar_w, share_color)),
                ])
                .style(theme::zebra_row_style(idx))
            })
            .collect()
    };

    let header = Row::new(vec![
        Cell::from("PID"),
        Cell::from("Application"),
        Cell::from(Line::from("↓ Down").alignment(Alignment::Right)),
        Cell::from(Line::from("↑ Up").alignment(Alignment::Right)),
        Cell::from("Share"),
    ])
    .style(theme::table_header_style());

    let table = Table::new(
        rows,
        [
            Constraint::Length(8),
            Constraint::Min(18),
            Constraint::Length(12),
            Constraint::Length(12),
            Constraint::Length((bar_w + 1) as u16),
        ],
    )
    .header(header)
    .block(theme::titled_block(title, focused));

    frame.render_widget(table, area);
}

/// Renders a compact scanner status strip with a rotating Braille spinner and optional error tone.
pub fn render_spinner_status_bar(
    frame: &mut Frame,
    area: Rect,
    title: &str,
    spinner_tick: usize,
    is_error: bool,
    status_text: &str,
    extra_right: Option<&str>,
) {
    let spinner = if is_error {
        Span::styled("✗ ", theme::danger_bold_style())
    } else {
        Span::styled(
            format!("{} ", spinner_frame(spinner_tick)),
            Style::default()
                .fg(theme::BORDER_FOCUSED)
                .add_modifier(Modifier::BOLD),
        )
    };

    let msg_style = if is_error {
        theme::danger_style()
    } else {
        theme::text_style()
    };

    let mut spans = vec![
        Span::raw(" "),
        spinner,
        Span::styled(status_text, msg_style),
    ];
    if let Some(right) = extra_right {
        spans.push(Span::styled("  │  ", Style::default().fg(theme::BORDER)));
        spans.push(Span::styled(right, theme::muted_style()));
    }

    let bar = Paragraph::new(Line::from(spans)).block(theme::titled_block(title, false));
    frame.render_widget(bar, area);
}
