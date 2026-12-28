# Terminal User Interfaces (TUI)

All interactive TUIs live under `src/tui/` and are built with `ratatui` and `crossterm`. Each TUI switches the terminal into raw mode and the alternate screen buffer on startup, and restores raw mode, exits the alternate screen, and shows the cursor on normal exit.

## Views

### 1. Main Tabbed Dashboard (`src/tui/dashboard.rs`)

Launched by running bare `avnm`. Combines four tabs in a single interface with a top tab bar, active body area, and footer bar.

| Tab Index | Title | Contents |
| --- | --- | --- |
| `1` | `Status` | Active Wi-Fi interface name, live download and upload speed (bytes per second formatted with `format_bytes`), and a list of all interfaces with operational state and cumulative rx/tx totals. |
| `2` | `Wi-Fi` | Selectable list of scanned Wi-Fi networks showing `<SSID>  (<signal>% | <security>)` and a scanner status bar showing network count or scan errors. |
| `3` | `Live Usage` | Side-by-side download and upload sparklines (60 one-second samples) above a per-application bandwidth table (`PID`, `Application`, `Down`, `Up`) sorted descending by total rate. |
| `4` | `Monthly Usage` | Horizontal bar chart of up to the top 12 applications for the current local month (`YYYY-MM`), sorted descending by `rx_bytes + tx_bytes`. |

When the user presses `Enter` on a network in the `Wi-Fi` tab, `run_dashboard` exits, restores the terminal, returns `DashboardAction::ConnectWifi(ssid)`, and `handle_dashboard` runs the standard connection flow (checking saved profiles or prompting for a password).

#### Key Bindings

| Key | Scope | Action |
| --- | --- | --- |
| `Tab`, `Right`, `l` | All tabs | Switch to the next tab (wraps from 4 to 1). Reloads monthly data when entering tab 4. |
| `BackTab`, `Left`, `h` | All tabs | Switch to the previous tab (wraps from 1 to 4). Reloads monthly data when entering tab 4. |
| `1` | All tabs | Jump to the `Status` tab. |
| `2` | All tabs | Jump to the `Wi-Fi` tab. |
| `3` | All tabs | Jump to the `Live Usage` tab. |
| `4` | All tabs | Jump to the `Monthly Usage` tab and reload monthly data from `/var/lib/avnm/usage.toml`. |
| `Down`, `j` | `Wi-Fi` tab | Move selection down (wraps around). |
| `Up`, `k` | `Wi-Fi` tab | Move selection up (wraps around). |
| `Enter` | `Wi-Fi` tab | Select the highlighted SSID, exit the dashboard, and connect. |
| `q`, `Esc` | All tabs | Quit the dashboard. |

#### Refresh Behavior

- **Keyboard polling**: every `100 ms`. Only `KeyEventKind::Press` events are handled.
- **Interface counters and sparklines**: refreshed every `1 s` by reading `/sys/class/net` via `network::list_interfaces()`. Retains `HISTORY_LEN = 60` samples.
- **Wi-Fi background scan**: spawned thread calls `nm::live_wifi_scan` every `4 s`. Preserves highlight on the same SSID across refreshes if it is still present.
- **Per-app bandwidth**: if `nethogs` is found on `PATH`, a background thread runs `nethogs::stream_per_app_usage`, which invokes `nethogs -t -d 1 <interface>`.
- **Monthly data**: loaded at startup and reloaded whenever switching to tab 4.

### 2. Standalone Live Wi-Fi Picker (`src/tui/wifi_picker.rs`)

Launched by `avnm wifi connect` (with no SSID), `avnm wifi interactive`, or its alias `avnm wifi scan-connect`.

Displays a live-updating list of Wi-Fi networks (`<SSID>  (<signal>% | <security>)`) and a status bar. Selection stays anchored to the same SSID across refreshes when that SSID remains in the scan results.

#### Key Bindings

| Key | Action |
| --- | --- |
| `Down`, `j` | Move selection down (wraps around). |
| `Up`, `k` | Move selection up (wraps around). |
| `Enter` | Return the highlighted SSID and exit the picker. |
| `q`, `Esc` | Cancel and return `None`. |

#### Refresh Behavior

- **Keyboard polling**: every `100 ms`.
- **Wi-Fi background scan**: spawned thread calls `nm::live_wifi_scan` every `3 s` until the UI exits and drops the channel receiver.

### 3. Standalone Live Usage Dashboard (`src/tui/usage_dashboard.rs`)

Launched by `avnm usage` when no flags are provided.

Displays two 60-sample sparklines (download and upload speed in bytes per second formatted via `output::format_bytes`) above a per-application table (`PID`, `Application`, `Down`, `Up`) sorted descending by total rate.

#### Key Bindings

| Key | Action |
| --- | --- |
| `q`, `Esc` | Quit the dashboard. |

#### Refresh Behavior

- **Loop / keyboard polling**: `event::poll(Duration::from_secs(1))`, updating interface byte counters and sparklines on each loop iteration (roughly once per second when idle).
- **Per-app bandwidth**: if `nethogs` is on `PATH`, a background thread streams `nethogs -t -d 1 <interface>`.

### 4. Standalone Monthly Usage Chart (`src/tui/monthly_usage.rs`)

Launched by `avnm usage --month`.

Loads `/var/lib/avnm/usage.toml` once at startup, selects up to the top 12 applications for the current local month (`YYYY-MM`) sorted descending by `rx_bytes + tx_bytes`, and renders a horizontal bar chart.

#### Key Bindings

| Key | Action |
| --- | --- |
| `q`, `Esc` | Quit the chart. |

#### Refresh Behavior

- **Keyboard polling**: every `150 ms`.
- **Data loading**: loaded once when opened; restart the command to view newly flushed daemon data.

> Note: When no monthly data exists yet, the empty-state notice in `src/tui/monthly_usage.rs` currently prints `sudo avnm usage-daemon`. That command does not exist; use `sudo avnm usage --install-service` instead (as shown in the main dashboard's Monthly Usage tab).

## Behavior When `nethogs` Is Missing or Lacks Root Privileges

In both the main dashboard (`Live Usage` tab) and the standalone `avnm usage` dashboard:

- **If `nethogs` is not installed** (checked via `which nethogs`): no `nethogs` thread is spawned. The sparklines and total interface speeds still work because they read `/sys/class/net`, while the table shows a single placeholder row stating `nethogs not installed (sudo apt install nethogs)`.
- **If `nethogs` is installed but run without `sudo`**: `nethogs` exits immediately because it lacks packet-capture privileges, and its stderr is discarded (`Stdio::null()`). The stream thread exits silently, sparklines continue to update from `/sys/class/net`, and the table shows `No active per-app traffic (tip: run with sudo for per-app data)` (or `No active per-app traffic yet (tip: run with sudo for per-app data)` in the standalone view).

Per-app bandwidth rates in the table are printed directly as `KB/s` from `nethogs -t` output, whereas sparkline titles display bytes per second formatted in IEC binary units (`B/s`, `KiB/s`, `MiB/s`, `GiB/s`).
