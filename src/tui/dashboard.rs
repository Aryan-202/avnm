//! Tabbed terminal dashboard combining status, Wi-Fi, live usage, and monthly usage views.
//!
//! Exports [`crate::tui::dashboard::DashboardAction`] and [`crate::tui::dashboard::run_dashboard`].

use std::{
    collections::VecDeque,
    io,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use chrono::Local;
use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};
use ratatui::{
    Frame, Terminal,
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    widgets::{
        Bar, BarChart, BarGroup, Block, Borders, Cell, List, ListItem, ListState, Paragraph, Row,
        Sparkline, Table, Tabs,
    },
};

use crate::{
    backend::{
        command::command_exists,
        linux::{
            nethogs::{self, AppUsage},
            nm::{self, ScannedNetwork},
        },
    },
    cli::output,
    network,
    storage::usage,
};

/// Number of one-second samples retained for live download and upload sparklines.
const HISTORY_LEN: usize = 60;

/// Tabs available inside the main dashboard TUI.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ActiveTab {
    /// Overview of the active Wi-Fi interface, current speed, and all interfaces.
    Status = 0,
    /// Interactive live Wi-Fi scanner list.
    Wifi = 1,
    /// Real-time sparklines and per-application bandwidth table.
    LiveUsage = 2,
    /// Bar chart of top applications by monthly usage.
    MonthlyUsage = 3,
}

impl ActiveTab {
    /// Display titles rendered in the dashboard tab bar, ordered by tab index.
    const TITLES: [&'static str; 4] = [
        " 1: Status ",
        " 2: Wi-Fi ",
        " 3: Live Usage ",
        " 4: Monthly Usage ",
    ];

    /// Maps an arbitrary index modulo 4 to its corresponding [`ActiveTab`].
    ///
    /// # Arguments
    ///
    /// * `idx` - Tab index wrapped using `idx % 4`.
    ///
    /// # Returns
    ///
    /// The matching [`ActiveTab`] variant.
    fn from_index(idx: usize) -> Self {
        match idx % 4 {
            0 => Self::Status,
            1 => Self::Wifi,
            2 => Self::LiveUsage,
            _ => Self::MonthlyUsage,
        }
    }

    /// Returns the next tab, wrapping around from [`ActiveTab::MonthlyUsage`] to
    /// [`ActiveTab::Status`].
    fn next(self) -> Self {
        Self::from_index((self as usize) + 1)
    }

    /// Returns the previous tab, wrapping around from [`ActiveTab::Status`] to
    /// [`ActiveTab::MonthlyUsage`].
    fn prev(self) -> Self {
        Self::from_index((self as usize + 3) % 4)
    }
}

/// Outcome returned when [`run_dashboard`] exits and restores the terminal.
pub enum DashboardAction {
    /// User exited the dashboard without requesting a connection.
    Quit,
    /// User selected a Wi-Fi SSID to connect to from the Wi-Fi tab.
    ConnectWifi(String),
}

/// Runs the main tabbed `avnm` terminal dashboard until the user quits or picks a Wi-Fi network.
///
/// Spawns a background thread that runs [`nm::live_wifi_scan`] every 4 seconds and, when `nethogs`
/// is installed, another thread running [`nethogs::stream_per_app_usage`]. Refreshes interface
/// counters and sparkline histories once per second, reloads monthly application data when
/// switching to `ActiveTab::MonthlyUsage`, and polls keyboard events every 100 milliseconds.
///
/// Key bindings: `Tab`/`Right`/`l` and `BackTab`/`Left`/`h` cycle tabs; `1`-`4` jump directly to
/// a tab; `Up`/`k` and `Down`/`j` move selection on the Wi-Fi tab; `Enter` selects the
/// highlighted Wi-Fi SSID; `q`/`Esc` quits.
///
/// # Arguments
///
/// * `interface` - Name of the Wi-Fi interface monitored and scanned by the dashboard.
///
/// # Returns
///
/// `Ok(DashboardAction::ConnectWifi(ssid))` if the user pressed `Enter` on a scanned network, or
/// `Ok(DashboardAction::Quit)` if the user exited.
///
/// # Errors
///
/// Returns an [`io::Error`] if entering/leaving terminal raw mode, manipulating the alternate
/// screen, initializing or drawing with `ratatui`, polling/reading terminal events, or showing
/// the cursor fails.
///
/// # Side Effects
///
/// Spawns background threads calling `nmcli` and (if available) `nethogs`, reads `/sys/class/net`
/// and `/var/lib/avnm/usage.toml`, and switches the terminal into raw mode and alternate screen
/// before restoring it on exit.
pub fn run_dashboard(interface: &str) -> io::Result<DashboardAction> {
    // Background Wi-Fi scanner thread
    let (wifi_tx, wifi_rx) = mpsc::channel::<Result<Vec<ScannedNetwork>, String>>();
    let wifi_iface = interface.to_string();
    thread::spawn(move || {
        loop {
            let res = nm::live_wifi_scan(&wifi_iface).map_err(|e| e.to_string());
            if wifi_tx.send(res).is_err() {
                break;
            }
            thread::sleep(Duration::from_secs(4));
        }
    });

    // Background nethogs stream
    let (app_tx, app_rx) = mpsc::channel::<Vec<AppUsage>>();
    let has_nethogs = command_exists("nethogs");
    if has_nethogs {
        let nh_iface = interface.to_string();
        thread::spawn(move || {
            nethogs::stream_per_app_usage(&nh_iface, app_tx);
        });
    }

    // Shared app state
    let mut tab = ActiveTab::Status;
    let mut networks: Vec<ScannedNetwork> = Vec::new();
    let mut wifi_state = ListState::default();
    let mut wifi_status = format!("Scanning on {interface}...");

    let mut rx_history: VecDeque<u64> = VecDeque::from(vec![0; HISTORY_LEN]);
    let mut tx_history: VecDeque<u64> = VecDeque::from(vec![0; HISTORY_LEN]);
    let mut rx_speed = 0u64;
    let mut tx_speed = 0u64;
    let mut apps: Vec<AppUsage> = Vec::new();
    let (mut prev_rx, mut prev_tx) = read_iface_bytes(interface);

    let month_key = Local::now().format("%Y-%m").to_string();
    let mut monthly_apps = load_monthly_apps(&month_key);
    let mut interfaces = network::list_interfaces().unwrap_or_default();

    let mut last_tick = Instant::now();
    let mut action = DashboardAction::Quit;

    // Terminal setup
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    loop {
        // Pull background Wi-Fi scan updates
        while let Ok(res) = wifi_rx.try_recv() {
            match res {
                Ok(list) => {
                    let prev_ssid = wifi_state
                        .selected()
                        .and_then(|i| networks.get(i))
                        .map(|n| n.ssid.clone());
                    networks = list;
                    if networks.is_empty() {
                        wifi_state.select(None);
                        wifi_status = "No networks found. Still scanning...".to_string();
                    } else {
                        let new_idx = prev_ssid
                            .and_then(|s| networks.iter().position(|n| n.ssid == s))
                            .unwrap_or(0);
                        wifi_state.select(Some(new_idx));
                        wifi_status = format!(
                            "{} networks on {interface} | Enter to connect",
                            networks.len()
                        );
                    }
                }
                Err(e) => wifi_status = format!("Scan error: {e}"),
            }
        }

        // Pull background nethogs updates
        while let Ok(latest_apps) = app_rx.try_recv() {
            apps = latest_apps;
        }

        // Update interface counters once per second
        if last_tick.elapsed() >= Duration::from_secs(1) {
            last_tick = Instant::now();
            interfaces = network::list_interfaces().unwrap_or_default();

            let (curr_rx, curr_tx) = interfaces
                .iter()
                .find(|i| i.name == interface)
                .map(|i| (i.rx_bytes.unwrap_or(0), i.tx_bytes.unwrap_or(0)))
                .unwrap_or((prev_rx, prev_tx));

            rx_speed = curr_rx.saturating_sub(prev_rx);
            tx_speed = curr_tx.saturating_sub(prev_tx);
            prev_rx = curr_rx;
            prev_tx = curr_tx;

            rx_history.pop_front();
            rx_history.push_back(rx_speed);
            tx_history.pop_front();
            tx_history.push_back(tx_speed);
        }

        // Draw frame
        let rx_vec: Vec<u64> = rx_history.iter().copied().collect();
        let tx_vec: Vec<u64> = tx_history.iter().copied().collect();

        terminal.draw(|frame| {
            let layout = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3), // Tabs bar
                    Constraint::Min(10),   // Active tab body
                    Constraint::Length(3), // Footer
                ])
                .split(frame.area());

            let tabs = Tabs::new(ActiveTab::TITLES)
                .block(Block::default().title(" avnm ").borders(Borders::ALL))
                .select(tab as usize)
                .style(Style::default().fg(Color::White))
                .highlight_style(
                    Style::default()
                        .fg(Color::Black)
                        .bg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                );
            frame.render_widget(tabs, layout[0]);

            match tab {
                ActiveTab::Status => render_status(frame, layout[1], interface, &interfaces, rx_speed, tx_speed),
                ActiveTab::Wifi => render_wifi(frame, layout[1], &networks, &mut wifi_state, &wifi_status),
                ActiveTab::LiveUsage => {
                    render_live_usage(frame, layout[1], interface, &rx_vec, &tx_vec, rx_speed, tx_speed, &apps, has_nethogs)
                }
                ActiveTab::MonthlyUsage => render_monthly_usage(frame, layout[1], &month_key, &monthly_apps),
            }

            let footer = Paragraph::new("Tab / ← / → (or 1-4): Switch Tab  |  ↑/↓: Move  |  Enter: Connect (Wi-Fi)  |  q: Quit")
                .block(Block::default().borders(Borders::ALL));
            frame.render_widget(footer, layout[2]);
        })?;

        // Poll keyboard events (100ms keeps tabs & background updates snappy)
        if event::poll(Duration::from_millis(100))? {
            if let Event::Key(key) = event::read()? {
                if key.kind != KeyEventKind::Press {
                    continue;
                }

                match key.code {
                    KeyCode::Char('q') | KeyCode::Esc => break,
                    KeyCode::Tab | KeyCode::Right | KeyCode::Char('l') => {
                        tab = tab.next();
                        if tab == ActiveTab::MonthlyUsage {
                            monthly_apps = load_monthly_apps(&month_key);
                        }
                    }
                    KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h') => {
                        tab = tab.prev();
                        if tab == ActiveTab::MonthlyUsage {
                            monthly_apps = load_monthly_apps(&month_key);
                        }
                    }
                    KeyCode::Char('1') => tab = ActiveTab::Status,
                    KeyCode::Char('2') => tab = ActiveTab::Wifi,
                    KeyCode::Char('3') => tab = ActiveTab::LiveUsage,
                    KeyCode::Char('4') => {
                        tab = ActiveTab::MonthlyUsage;
                        monthly_apps = load_monthly_apps(&month_key);
                    }
                    KeyCode::Down | KeyCode::Char('j') if tab == ActiveTab::Wifi => {
                        if !networks.is_empty() {
                            let i = wifi_state
                                .selected()
                                .map_or(0, |i| (i + 1) % networks.len());
                            wifi_state.select(Some(i));
                        }
                    }
                    KeyCode::Up | KeyCode::Char('k') if tab == ActiveTab::Wifi => {
                        if !networks.is_empty() {
                            let i = wifi_state
                                .selected()
                                .map_or(0, |i| if i == 0 { networks.len() - 1 } else { i - 1 });
                            wifi_state.select(Some(i));
                        }
                    }
                    KeyCode::Enter if tab == ActiveTab::Wifi => {
                        if let Some(i) = wifi_state.selected() {
                            if let Some(net) = networks.get(i) {
                                action = DashboardAction::ConnectWifi(net.ssid.clone());
                                break;
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }

    // 5. Always restore terminal
    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    Ok(action)
}

/// Renders the Status tab showing the active interface, current speeds, and all interfaces.
///
/// # Arguments
///
/// * `frame` - Mutable `ratatui` frame to draw into.
/// * `area` - Layout rectangle allocated for the tab body.
/// * `interface` - Name of the active Wi-Fi interface.
/// * `interfaces` - Latest snapshot of network interfaces.
/// * `rx_speed` - Measured receive rate in bytes per second.
/// * `tx_speed` - Measured transmit rate in bytes per second.
fn render_status(
    frame: &mut Frame,
    area: Rect,
    interface: &str,
    interfaces: &[network::Interface],
    rx_speed: u64,
    tx_speed: u64,
) {
    let mut lines = vec![
        format!("Active Wi-Fi Interface: {interface}"),
        format!(
            "Current Speed: ↓ {}/s  |  ↑ {}/s",
            output::format_bytes(rx_speed),
            output::format_bytes(tx_speed)
        ),
        String::new(),
        "Interfaces:".to_string(),
    ];

    for iface in interfaces {
        let rx = output::format_bytes(iface.rx_bytes.unwrap_or(0));
        let tx = output::format_bytes(iface.tx_bytes.unwrap_or(0));
        lines.push(format!(
            "  • {:<12} {:?}  (↓ {} | ↑ {})",
            iface.name, iface.state, rx, tx
        ));
    }

    let para = Paragraph::new(lines.join("\n")).block(
        Block::default()
            .title(" Network Status ")
            .borders(Borders::ALL),
    );
    frame.render_widget(para, area);
}

/// Renders the Wi-Fi tab containing the selectable network list and scanner status bar.
///
/// # Arguments
///
/// * `frame` - Mutable `ratatui` frame to draw into.
/// * `area` - Layout rectangle allocated for the tab body.
/// * `networks` - Latest scanned Wi-Fi networks.
/// * `state` - Mutable list selection state.
/// * `status` - Status text displayed below the network list.
fn render_wifi(
    frame: &mut Frame,
    area: Rect,
    networks: &[ScannedNetwork],
    state: &mut ListState,
    status: &str,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(3), Constraint::Length(3)])
        .split(area);

    let items: Vec<ListItem> = networks
        .iter()
        .map(|n| ListItem::new(format!("{}  ({}% | {})", n.ssid, n.signal, n.security)))
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .title(" Live Wi-Fi Scanner ")
                .borders(Borders::ALL),
        )
        .highlight_style(
            Style::default()
                .fg(Color::Black)
                .bg(Color::Cyan)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("▸ ");
    frame.render_stateful_widget(list, chunks[0], state);

    let bar = Paragraph::new(status).block(
        Block::default()
            .title(" Scanner Status ")
            .borders(Borders::ALL),
    );
    frame.render_widget(bar, chunks[1]);
}

/// Renders the Live Usage tab with download/upload sparklines and the per-app bandwidth table.
///
/// # Arguments
///
/// * `frame` - Mutable `ratatui` frame to draw into.
/// * `area` - Layout rectangle allocated for the tab body.
/// * `interface` - Name of the monitored network interface.
/// * `rx_vec` - Historical receive speed samples in bytes per second.
/// * `tx_vec` - Historical transmit speed samples in bytes per second.
/// * `rx_speed` - Latest receive speed in bytes per second.
/// * `tx_speed` - Latest transmit speed in bytes per second.
/// * `apps` - Latest per-process bandwidth samples from `nethogs`.
/// * `has_nethogs` - Whether the `nethogs` executable was detected on `PATH`.
#[allow(clippy::too_many_arguments)]
fn render_live_usage(
    frame: &mut Frame,
    area: Rect,
    interface: &str,
    rx_vec: &[u64],
    tx_vec: &[u64],
    rx_speed: u64,
    tx_speed: u64,
    apps: &[AppUsage],
    has_nethogs: bool,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(7), Constraint::Min(6)])
        .split(area);

    let graphs = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(chunks[0]);

    frame.render_widget(
        Sparkline::default()
            .block(
                Block::default()
                    .title(format!(
                        " ↓ Download ({}/s) ",
                        output::format_bytes(rx_speed)
                    ))
                    .borders(Borders::ALL),
            )
            .data(rx_vec)
            .style(Style::default().fg(Color::Green)),
        graphs[0],
    );

    frame.render_widget(
        Sparkline::default()
            .block(
                Block::default()
                    .title(format!(" ↑ Upload ({}/s) ", output::format_bytes(tx_speed)))
                    .borders(Borders::ALL),
            )
            .data(tx_vec)
            .style(Style::default().fg(Color::Cyan)),
        graphs[1],
    );

    let rows: Vec<Row> = if apps.is_empty() {
        vec![Row::new(vec![
            Cell::from("-"),
            Cell::from(if has_nethogs {
                "No active per-app traffic (tip: run with sudo for per-app data)"
            } else {
                "nethogs not installed (sudo apt install nethogs)"
            }),
            Cell::from("0.0"),
            Cell::from("0.0"),
        ])]
    } else {
        apps.iter()
            .map(|a| {
                Row::new(vec![
                    Cell::from(a.pid.clone()),
                    Cell::from(a.name.clone()),
                    Cell::from(format!("{:.1} KB/s", a.rx_kbps))
                        .style(Style::default().fg(Color::Green)),
                    Cell::from(format!("{:.1} KB/s", a.tx_kbps))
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
            .title(format!(" Active Apps ({interface}) "))
            .borders(Borders::ALL),
    );
    frame.render_widget(table, chunks[1]);
}

/// Renders the Monthly Usage tab as a horizontal bar chart or an empty-state notice.
///
/// # Arguments
///
/// * `frame` - Mutable `ratatui` frame to draw into.
/// * `area` - Layout rectangle allocated for the tab body.
/// * `month_key` - Month label formatted as `YYYY-MM`.
/// * `top_apps` - Top applications as `(name, rx_bytes, tx_bytes)` tuples.
fn render_monthly_usage(
    frame: &mut Frame,
    area: Rect,
    month_key: &str,
    top_apps: &[(String, u64, u64)],
) {
    if top_apps.is_empty() {
        let empty = Paragraph::new(
            "No monthly per-app data recorded yet.\nStart the collector with: sudo avnm usage --install-service",
        )
        .block(
            Block::default()
                .title(format!(" Monthly App Usage ({month_key}) "))
                .borders(Borders::ALL),
        );
        frame.render_widget(empty, area);
        return;
    }

    let bars: Vec<Bar> = top_apps
        .iter()
        .map(|(name, rx, tx)| {
            let total = rx + tx;
            Bar::default()
                .value(total)
                .label(ratatui::text::Line::from(name.clone()))
                .text_value(output::format_bytes(total))
                .style(Style::default().fg(Color::Cyan))
        })
        .collect();

    let chart = BarChart::default()
        .block(
            Block::default()
                .title(format!(" Monthly App Data Usage ({month_key}) "))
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

    frame.render_widget(chart, area);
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

/// Loads up to 12 applications with the highest combined usage for the given month.
///
/// # Arguments
///
/// * `month_key` - Month key formatted as `YYYY-MM` to look up in
///   [`usage::UsageHistory::monthly_apps`].
///
/// # Returns
///
/// Up to 12 `(app_name, rx_bytes, tx_bytes)` tuples sorted descending by `rx_bytes + tx_bytes`.
///
/// # Side Effects
///
/// Reads `/var/lib/avnm/usage.toml` via [`usage::load_usage`].
fn load_monthly_apps(month_key: &str) -> Vec<(String, u64, u64)> {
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

    apps.sort_by(|a, b| (b.1 + b.2).cmp(&(a.1 + a.2)));
    apps.into_iter().take(12).collect()
}
