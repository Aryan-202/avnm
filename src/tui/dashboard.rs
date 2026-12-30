//! Tabbed terminal dashboard combining status, Wi-Fi, live usage, and monthly usage views.
//!
//! Exports [`crate::tui::dashboard::DashboardAction`] and [`crate::tui::dashboard::run_dashboard`].

use std::{
    io,
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

use chrono::Local;
use crossterm::event::{self, Event, KeyCode, KeyEventKind};
use ratatui::{
    Frame,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, Cell, Paragraph, Row, Table, TableState},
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
    network::{self, interface::OperationalState},
    tui::{
        theme,
        widgets::{
            self, MonthlySnapshot, TerminalSession, ThroughputHistory, render_active_apps_table,
            render_braille_graph, render_dual_braille_graph, render_keybind_bar,
            render_monthly_apps_panel, render_spinner_status_bar, render_wifi_table,
        },
    },
};

/// Tabs available inside the main dashboard TUI.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
enum ActiveTab {
    /// Overview of the active Wi-Fi interface, live throughput, and all interfaces.
    Status = 0,
    /// Interactive live Wi-Fi scanner table.
    Wifi = 1,
    /// Real-time Braille graphs and per-application bandwidth table.
    LiveUsage = 2,
    /// Proportional horizontal bars of top applications by monthly usage.
    MonthlyUsage = 3,
}

impl ActiveTab {
    /// Compact tab pill definitions `(key, label)` rendered in the header.
    const PILLS: [(&'static str, &'static str); 4] = [
        ("1", "Status"),
        ("2", "Wi-Fi"),
        ("3", "Live"),
        ("4", "Monthly"),
    ];

    /// Maps an arbitrary index modulo 4 to its corresponding [`ActiveTab`].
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
/// Spawns a background thread that runs [`nm::live_wifi_scan`] every 4 seconds (or immediately
/// when `r` is pressed on the Wi-Fi tab) and, when `nethogs` is installed, another thread running
/// [`nethogs::stream_per_app_usage`]. Refreshes interface counters and Braille throughput graphs
/// once per second, reloads monthly application data when switching to `ActiveTab::MonthlyUsage`
/// (or pressing `r`), and polls keyboard events every 100 milliseconds.
///
/// Key bindings: `Tab`/`Right`/`l` and `BackTab`/`Left`/`h` cycle tabs; `1`-`4` jump directly to
/// a tab; `Up`/`k` and `Down`/`j` move selection on the Wi-Fi tab; `Enter` selects the
/// highlighted Wi-Fi SSID; `r` refreshes the active view; `q`/`Esc` quits.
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
    // Background Wi-Fi scanner thread (supports manual rescan trigger via rescan_tx)
    let (wifi_tx, wifi_rx) = mpsc::channel::<Result<Vec<ScannedNetwork>, String>>();
    let (rescan_tx, rescan_rx) = mpsc::channel::<()>();
    let wifi_iface = interface.to_string();
    thread::spawn(move || {
        loop {
            let res = nm::live_wifi_scan(&wifi_iface).map_err(|e| e.to_string());
            if wifi_tx.send(res).is_err() {
                break;
            }
            match rescan_rx.recv_timeout(Duration::from_secs(4)) {
                Ok(()) | Err(mpsc::RecvTimeoutError::Timeout) => continue,
                Err(mpsc::RecvTimeoutError::Disconnected) => break,
            }
        }
    });

    // Background nethogs stream
    let (app_tx, app_rx) = mpsc::channel::<Vec<AppUsage>>();
    let has_nethogs = command_exists("nethogs");
    let root = widgets::is_root();
    if has_nethogs {
        let nh_iface = interface.to_string();
        thread::spawn(move || {
            nethogs::stream_per_app_usage(&nh_iface, app_tx);
        });
    }

    // Shared app state
    let mut tab = ActiveTab::Status;
    let mut networks: Vec<ScannedNetwork> = Vec::new();
    let mut wifi_state = TableState::default();
    let mut wifi_status = format!("Scanning on {interface}...");
    let mut wifi_is_error = false;
    let mut spinner_tick = 0usize;

    let mut history = ThroughputHistory::new();
    let mut apps: Vec<AppUsage> = Vec::new();
    let (mut prev_rx, mut prev_tx) = read_iface_bytes(interface);

    let month_key = Local::now().format("%Y-%m").to_string();
    let mut monthly = widgets::load_monthly_snapshot(&month_key);
    let mut interfaces = network::list_interfaces().unwrap_or_default();

    let mut last_tick = Instant::now();
    let mut action = DashboardAction::Quit;

    let mut session = TerminalSession::enter()?;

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
                    wifi_is_error = false;
                    if networks.is_empty() {
                        wifi_state.select(None);
                        wifi_status =
                            format!("No networks found on {interface}. Still scanning...");
                    } else {
                        let new_idx = prev_ssid
                            .and_then(|s| networks.iter().position(|n| n.ssid == s))
                            .unwrap_or(0);
                        wifi_state.select(Some(new_idx));
                        wifi_status = format!("{} networks on {interface}", networks.len());
                    }
                }
                Err(e) => {
                    wifi_is_error = true;
                    wifi_status = format!("Scan error: {e}");
                }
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

            let rx_delta = curr_rx.saturating_sub(prev_rx);
            let tx_delta = curr_tx.saturating_sub(prev_tx);
            prev_rx = curr_rx;
            prev_tx = curr_tx;

            history.push(rx_delta, tx_delta);
        }

        let rx_vec = history.rx_samples();
        let tx_vec = history.tx_samples();
        let clock = Local::now().format("%H:%M:%S").to_string();
        let active_state = interfaces
            .iter()
            .find(|i| i.name == interface)
            .map(|i| &i.state)
            .unwrap_or(&OperationalState::Unknown);
        let (nh_label, nh_color) = widgets::nethogs_badge(has_nethogs, root, !apps.is_empty());

        session.terminal.draw(|frame| {
            let area = frame.area();
            widgets::fill_background(frame, area);

            let header_height = if area.width >= 112 { 3 } else { 4 };
            let layout = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(header_height),
                    Constraint::Min(10),
                    Constraint::Length(1),
                ])
                .split(area);

            render_header(
                frame,
                layout[0],
                interface,
                active_state,
                tab,
                &clock,
                history.rx_speed,
                history.tx_speed,
                nh_label,
                nh_color,
            );

            match tab {
                ActiveTab::Status => render_status(
                    frame,
                    layout[1],
                    interface,
                    &interfaces,
                    &rx_vec,
                    &tx_vec,
                    &history,
                ),
                ActiveTab::Wifi => render_wifi(
                    frame,
                    layout[1],
                    &networks,
                    &mut wifi_state,
                    &wifi_status,
                    wifi_is_error,
                    spinner_tick,
                ),
                ActiveTab::LiveUsage => render_live_usage(
                    frame,
                    layout[1],
                    interface,
                    &rx_vec,
                    &tx_vec,
                    &history,
                    &apps,
                    has_nethogs,
                ),
                ActiveTab::MonthlyUsage => {
                    render_monthly_usage(frame, layout[1], &month_key, &monthly)
                }
            }

            render_keybind_bar(
                frame,
                layout[2],
                &[
                    ("Tab/1-4", "Switch"),
                    ("↑/↓", "Select"),
                    ("Enter", "Connect"),
                    ("r", "Refresh"),
                    ("q", "Quit"),
                ],
            );
        })?;

        // Poll keyboard events (100ms keeps tabs, spinner, & background updates snappy)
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
                            monthly = widgets::load_monthly_snapshot(&month_key);
                        }
                    }
                    KeyCode::BackTab | KeyCode::Left | KeyCode::Char('h') => {
                        tab = tab.prev();
                        if tab == ActiveTab::MonthlyUsage {
                            monthly = widgets::load_monthly_snapshot(&month_key);
                        }
                    }
                    KeyCode::Char('1') => tab = ActiveTab::Status,
                    KeyCode::Char('2') => tab = ActiveTab::Wifi,
                    KeyCode::Char('3') => tab = ActiveTab::LiveUsage,
                    KeyCode::Char('4') => {
                        tab = ActiveTab::MonthlyUsage;
                        monthly = widgets::load_monthly_snapshot(&month_key);
                    }
                    KeyCode::Char('r') => match tab {
                        ActiveTab::Status | ActiveTab::LiveUsage => {
                            interfaces = network::list_interfaces().unwrap_or_default();
                        }
                        ActiveTab::Wifi => {
                            wifi_is_error = false;
                            wifi_status = format!("Rescanning on {interface}...");
                            let _ = rescan_tx.send(());
                        }
                        ActiveTab::MonthlyUsage => {
                            monthly = widgets::load_monthly_snapshot(&month_key);
                        }
                    },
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

        spinner_tick = spinner_tick.wrapping_add(1);
    }

    session.restore()?;
    Ok(action)
}

/// Renders the top `btop`-style header containing brand, interface badge, tab pills, clock, and rates.
#[allow(clippy::too_many_arguments)]
fn render_header(
    frame: &mut Frame,
    area: Rect,
    interface: &str,
    active_state: &OperationalState,
    tab: ActiveTab,
    clock: &str,
    rx_speed: u64,
    tx_speed: u64,
    nh_label: &str,
    nh_color: ratatui::style::Color,
) {
    let block = Block::default()
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(theme::BORDER))
        .style(theme::surface_style());

    let inner = block.inner(area);
    frame.render_widget(block, area);

    let (state_text, state_color) = widgets::state_badge(active_state);

    let left_line = Line::from(vec![
        Span::raw(" "),
        Span::styled(
            format!("avnm v{}", env!("CARGO_PKG_VERSION")),
            Style::default()
                .fg(theme::BORDER_FOCUSED)
                .add_modifier(Modifier::BOLD),
        ),
        Span::styled(" │ ", Style::default().fg(theme::BORDER)),
        Span::styled(interface.to_string(), theme::text_bold_style()),
        Span::raw(" "),
        Span::styled(
            format!("[{state_text}]"),
            Style::default()
                .fg(state_color)
                .add_modifier(Modifier::BOLD),
        ),
    ]);

    let mut pill_spans = Vec::with_capacity(ActiveTab::PILLS.len() * 2);
    for (idx, (key, label)) in ActiveTab::PILLS.iter().enumerate() {
        if idx > 0 {
            pill_spans.push(Span::raw(" "));
        }
        let style = if idx == tab as usize {
            theme::tab_active_style()
        } else {
            theme::tab_inactive_style()
        };
        pill_spans.push(Span::styled(format!(" {key} {label} "), style));
    }
    let tabs_line = Line::from(pill_spans);

    let right_line = Line::from(vec![
        Span::styled(clock.to_string(), theme::muted_style()),
        Span::raw(" "),
        Span::styled(
            format!("↓{}/s", output::format_bytes(rx_speed)),
            theme::rx_bold_style(),
        ),
        Span::raw(" "),
        Span::styled(
            format!("↑{}/s", output::format_bytes(tx_speed)),
            theme::tx_bold_style(),
        ),
        Span::raw(" "),
        Span::styled(
            format!("[{nh_label}]"),
            Style::default().fg(nh_color).add_modifier(Modifier::BOLD),
        ),
        Span::raw(" "),
    ]);

    if inner.height >= 2 {
        let rows = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Length(1), Constraint::Length(1)])
            .split(inner);
        let top_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Min(24), Constraint::Min(36)])
            .split(rows[0]);

        frame.render_widget(Paragraph::new(left_line), top_cols[0]);
        frame.render_widget(
            Paragraph::new(right_line).alignment(Alignment::Right),
            top_cols[1],
        );
        frame.render_widget(
            Paragraph::new(tabs_line).alignment(Alignment::Center),
            rows[1],
        );
    } else {
        let cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([
                Constraint::Min(24),
                Constraint::Length(42),
                Constraint::Min(38),
            ])
            .split(inner);
        frame.render_widget(Paragraph::new(left_line), cols[0]);
        frame.render_widget(
            Paragraph::new(tabs_line).alignment(Alignment::Center),
            cols[1],
        );
        frame.render_widget(
            Paragraph::new(right_line).alignment(Alignment::Right),
            cols[2],
        );
    }
}

/// Renders the Status tab as a `btop`-style grid with live graph, active card, and interfaces table.
#[allow(clippy::too_many_arguments)]
fn render_status(
    frame: &mut Frame,
    area: Rect,
    interface: &str,
    interfaces: &[network::Interface],
    rx_vec: &[u64],
    tx_vec: &[u64],
    history: &ThroughputHistory,
) {
    let rows = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(48), Constraint::Percentage(52)])
        .split(area);

    let active_iface = interfaces.iter().find(|i| i.name == interface);

    if rows[0].width >= 74 {
        let top_cols = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(58), Constraint::Percentage(42)])
            .split(rows[0]);
        render_dual_braille_graph(frame, top_cols[0], rx_vec, tx_vec, history, true);
        render_active_interface_card(frame, top_cols[1], interface, active_iface);
    } else {
        let stacked = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(55), Constraint::Percentage(45)])
            .split(rows[0]);
        render_dual_braille_graph(frame, stacked[0], rx_vec, tx_vec, history, true);
        render_active_interface_card(frame, stacked[1], interface, active_iface);
    }

    render_interfaces_table(frame, rows[1], interface, interfaces);
}

/// Renders the metadata card for the currently active Wi-Fi interface.
fn render_active_interface_card(
    frame: &mut Frame,
    area: Rect,
    interface: &str,
    active_iface: Option<&network::Interface>,
) {
    let lines = match active_iface {
        Some(iface) => {
            let (state_text, state_color) = widgets::state_badge(&iface.state);
            let mac = iface.mac_address.as_deref().unwrap_or("N/A");
            let mtu = iface
                .mtu
                .map(|m| m.to_string())
                .unwrap_or_else(|| "N/A".to_string());
            let ipv4 = output::format_ips(&iface.ipv4);
            let ipv6 = output::format_ips(&iface.ipv6);

            vec![
                Line::from(vec![
                    Span::styled(" Name   ", theme::muted_style()),
                    Span::styled(iface.name.clone(), theme::text_bold_style()),
                    Span::raw("  "),
                    Span::styled(
                        format!("[{state_text}]"),
                        Style::default()
                            .fg(state_color)
                            .add_modifier(Modifier::BOLD),
                    ),
                ]),
                Line::from(vec![
                    Span::styled(" Kind   ", theme::muted_style()),
                    Span::styled(widgets::kind_label(&iface.kind), theme::accent_style()),
                    Span::styled("   MTU ", theme::muted_style()),
                    Span::styled(mtu, theme::text_style()),
                ]),
                Line::from(vec![
                    Span::styled(" MAC    ", theme::muted_style()),
                    Span::styled(mac.to_string(), theme::text_style()),
                ]),
                Line::from(vec![
                    Span::styled(" IPv4   ", theme::muted_style()),
                    Span::styled(ipv4, theme::rx_style()),
                ]),
                Line::from(vec![
                    Span::styled(" IPv6   ", theme::muted_style()),
                    Span::styled(ipv6, theme::tx_style()),
                ]),
                Line::from(vec![
                    Span::styled(" Total  ", theme::muted_style()),
                    Span::styled(
                        format!("↓ {}", output::format_bytes(iface.rx_bytes.unwrap_or(0))),
                        theme::rx_style(),
                    ),
                    Span::styled("  ", theme::muted_style()),
                    Span::styled(
                        format!("↑ {}", output::format_bytes(iface.tx_bytes.unwrap_or(0))),
                        theme::tx_style(),
                    ),
                ]),
            ]
        }
        None => vec![
            Line::from(""),
            Line::from(vec![
                Span::styled(" Interface ", theme::muted_style()),
                Span::styled(interface.to_string(), theme::danger_bold_style()),
                Span::styled(" not found", theme::danger_style()),
            ]),
        ],
    };

    let card = Paragraph::new(lines).block(theme::titled_block("Active Interface", false));
    frame.render_widget(card, area);
}

/// Renders the full network interfaces table with alternating row tints and right-aligned byte totals.
fn render_interfaces_table(
    frame: &mut Frame,
    area: Rect,
    active_name: &str,
    interfaces: &[network::Interface],
) {
    let mut sorted: Vec<&network::Interface> = interfaces.iter().collect();
    sorted.sort_by(|a, b| a.name.cmp(&b.name));

    let rows: Vec<Row> = if sorted.is_empty() {
        vec![
            Row::new(vec![
                Cell::from(Span::styled("-", theme::muted_style())),
                Cell::from(Span::styled("No interfaces detected", theme::muted_style())),
                Cell::from(""),
                Cell::from(""),
                Cell::from(""),
                Cell::from(""),
            ])
            .style(theme::base_style()),
        ]
    } else {
        sorted
            .iter()
            .enumerate()
            .map(|(idx, iface)| {
                let (state_text, state_color) = widgets::state_badge(&iface.state);
                let ipv4 = iface.ipv4.first().map(String::as_str).unwrap_or("—");
                let is_active = iface.name == active_name;
                let row_style = if is_active {
                    Style::default().fg(theme::TEXT).bg(theme::HIGHLIGHT_BG)
                } else {
                    theme::zebra_row_style(idx)
                };

                let name_cell = if is_active {
                    Cell::from(Span::styled(
                        format!("▸ {}", iface.name),
                        theme::text_bold_style(),
                    ))
                } else {
                    Cell::from(Span::styled(
                        format!("  {}", iface.name),
                        theme::text_style(),
                    ))
                };

                Row::new(vec![
                    name_cell,
                    Cell::from(Span::styled(
                        widgets::kind_label(&iface.kind),
                        theme::muted_style(),
                    )),
                    Cell::from(Span::styled(
                        format!("[{state_text}]"),
                        Style::default()
                            .fg(state_color)
                            .add_modifier(Modifier::BOLD),
                    )),
                    Cell::from(Span::styled(ipv4.to_string(), theme::text_style())),
                    Cell::from(
                        Line::from(output::format_bytes(iface.rx_bytes.unwrap_or(0)))
                            .alignment(Alignment::Right),
                    )
                    .style(theme::rx_style()),
                    Cell::from(
                        Line::from(output::format_bytes(iface.tx_bytes.unwrap_or(0)))
                            .alignment(Alignment::Right),
                    )
                    .style(theme::tx_style()),
                ])
                .style(row_style)
            })
            .collect()
    };

    let header = Row::new(vec![
        Cell::from("Name"),
        Cell::from("Kind"),
        Cell::from("State"),
        Cell::from("IPv4"),
        Cell::from(Line::from("RX Total").alignment(Alignment::Right)),
        Cell::from(Line::from("TX Total").alignment(Alignment::Right)),
    ])
    .style(theme::table_header_style());

    let table = Table::new(
        rows,
        [
            Constraint::Length(14),
            Constraint::Length(7),
            Constraint::Length(8),
            Constraint::Min(15),
            Constraint::Length(12),
            Constraint::Length(12),
        ],
    )
    .header(header)
    .block(theme::titled_block("All Interfaces", false));

    frame.render_widget(table, area);
}

/// Renders the Wi-Fi tab containing the selectable network table and scanner status bar.
fn render_wifi(
    frame: &mut Frame,
    area: Rect,
    networks: &[ScannedNetwork],
    state: &mut TableState,
    status: &str,
    is_error: bool,
    spinner_tick: usize,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Min(4), Constraint::Length(3)])
        .split(area);

    render_wifi_table(
        frame,
        chunks[0],
        "Live Wi-Fi Scanner",
        networks,
        state,
        true,
    );

    render_spinner_status_bar(
        frame,
        chunks[1],
        "Scanner Status",
        spinner_tick,
        is_error,
        status,
        Some("Enter to connect • r to rescan"),
    );
}

/// Renders the Live Usage tab with Braille download/upload graphs and the per-app table.
#[allow(clippy::too_many_arguments)]
fn render_live_usage(
    frame: &mut Frame,
    area: Rect,
    interface: &str,
    rx_vec: &[u64],
    tx_vec: &[u64],
    history: &ThroughputHistory,
    apps: &[AppUsage],
    has_nethogs: bool,
) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Percentage(46), Constraint::Percentage(54)])
        .split(area);

    if chunks[0].width >= 78 {
        let graphs = Layout::default()
            .direction(Direction::Horizontal)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(chunks[0]);

        render_braille_graph(
            frame,
            graphs[0],
            "↓ Download",
            rx_vec,
            history.rx_speed,
            history.peak_rx,
            history.session_rx,
            theme::RX,
            true,
        );
        render_braille_graph(
            frame,
            graphs[1],
            "↑ Upload",
            tx_vec,
            history.tx_speed,
            history.peak_tx,
            history.session_tx,
            theme::TX,
            false,
        );
    } else {
        let graphs = Layout::default()
            .direction(Direction::Vertical)
            .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
            .split(chunks[0]);

        render_braille_graph(
            frame,
            graphs[0],
            "↓ Download",
            rx_vec,
            history.rx_speed,
            history.peak_rx,
            history.session_rx,
            theme::RX,
            true,
        );
        render_braille_graph(
            frame,
            graphs[1],
            "↑ Upload",
            tx_vec,
            history.tx_speed,
            history.peak_tx,
            history.session_tx,
            theme::TX,
            false,
        );
    }

    let title = format!("Active Apps ({interface})");
    render_active_apps_table(frame, chunks[1], &title, apps, has_nethogs, false);
}

/// Renders the Monthly Usage tab with summary strip and proportional horizontal usage bars.
fn render_monthly_usage(frame: &mut Frame, area: Rect, month_key: &str, monthly: &MonthlySnapshot) {
    render_monthly_apps_panel(
        frame,
        area,
        month_key,
        &monthly.top_apps,
        monthly.total_bytes,
        monthly.total_app_count,
    );
}

/// Reads cumulative `(rx_bytes, tx_bytes)` counters for a named interface.
fn read_iface_bytes(interface: &str) -> (u64, u64) {
    network::list_interfaces()
        .ok()
        .and_then(|list| list.into_iter().find(|i| i.name == interface))
        .map(|i| (i.rx_bytes.unwrap_or(0), i.tx_bytes.unwrap_or(0)))
        .unwrap_or((0, 0))
}
