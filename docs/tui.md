# Terminal User Interfaces (TUI)

All interactive TUIs live under `src/tui/` and are built with `ratatui` and `crossterm`. They share a unified, dark, high-density **`btop`-inspired** design system powered by `src/tui/theme.rs` and `src/tui/widgets.rs`.

## Shared Visual System (`src/tui/theme.rs` & `src/tui/widgets.rs`)

- **Color Palette**: Deep dark background (`#101218`), elevated surface tint (`#181c24`), muted slate inactive borders (`#3a4256`), bright cyan focused borders (`#50dcf0`), emerald green RX / good signal / `UP` badges (`#46d78c`), sky cyan TX / moderate signal (`#50c3ff`), soft purple accents (`#b482ff`), and coral red weak signal / errors / `Open` / `DOWN` badges (`#f55f6e`).
- **Borders & Geometry**: Rounded borders (`BorderType::Rounded`) on all panels with inline `btop`-style titles, responsive layouts down to `80x24`, alternating row shading, and compact single-line keybind footers.
- **High-Resolution Braille Graphs**: Uses `ratatui::widgets::Canvas` with `Marker::Braille` retaining `HISTORY_LEN = 120` one-second samples. Tracks and displays current rate, peak rate, and session total (`Σ`) directly in panel borders (automatically placing peak/total on the bottom border when narrow).
- **Signal Meters & Security Badges**: Wi-Fi signal strength (`0–100%`) renders as inline `█`/`░` bar meters colored by threshold (`>= 70%` green, `40–69%` sky cyan, `< 40%` coral red), paired with normalized security badges (`[WPA3]`, `[WPA2]`, `[WPA]`, `[WEP]`, `[Open]`).
- **Proportional Usage Bars**: Monthly per-app views show a summary strip above up to 12 horizontal colored bars with aligned right-hand byte totals (`output::format_bytes`) and percentage share of the month's total.
- **Terminal Safety**: Managed through the RAII `TerminalSession` guard, which installs a panic-hook wrapper and restores raw mode, exits the alternate screen, and shows the cursor on normal exit, drop, or panic.

## Views

### 1. Main Tabbed Dashboard (`src/tui/dashboard.rs`)

Launched by running bare `avnm`. Features a `btop`-style header (brand + version, active interface and `UP`/`DOWN` badge, tab pills `[1 Status] [2 Wi-Fi] [3 Live] [4 Monthly]`, live `HH:MM:SS` clock, live `↓`/`↑` speeds, and `nethogs` status badge), an active body area, and a single-line keybind footer. On terminals narrower than 112 columns, the header automatically wraps tabs onto a second inner row so nothing clips at `80x24`.

| Tab Index | Title | Contents |
| --- | --- | --- |
| `1` | `Status` | `btop` overview grid: overlaid RX/TX live Braille graph (top-left), Active Interface card with kind, state badge, MAC, MTU, IPv4, IPv6, and totals (top-right), and All Interfaces table with alternating rows and right-aligned byte totals (bottom). |
| `2` | `Wi-Fi` | Full-height table with inline signal bar, `%`, SSID, and security badge, plus a status strip showing a rotating Braille spinner (`⠋`–`⠏`), network count, and scan errors. Preserves selection on the same SSID across refreshes. |
| `3` | `Live Usage` | Split download (green) and upload (cyan) Braille graphs (side-by-side when wide, stacked when narrow) above the Active Apps table (`PID`, `Application`, `↓ Down`, `↑ Up`, inline `Share` bar). |
| `4` | `Monthly Usage` | Monthly summary strip (`YYYY-MM`, total bytes, total app count, top consumer) above proportional horizontal bars for up to the top 12 apps sorted descending by `rx_bytes + tx_bytes`, with right-aligned byte totals and `%` share. |

When the user presses `Enter` on a network in the `Wi-Fi` tab, `run_dashboard` exits, restores the terminal, returns `DashboardAction::ConnectWifi(ssid)`, and `handle_dashboard` runs the standard connection flow (checking saved profiles or prompting for a password).

#### Key Bindings

| Key | Scope | Action |
| --- | --- | --- |
| `Tab`, `Right`, `l` | All tabs | Switch to the next tab (wraps from 4 to 1). Reloads monthly data when entering tab 4. |
| `BackTab`, `Left`, `h` | All tabs | Switch to the previous tab (wraps from 1 to 4). Reloads monthly data when entering tab 4. |
| `1`–`4` | All tabs | Jump directly to the corresponding tab (reloads monthly data when entering tab 4). |
| `Down`, `j` | `Wi-Fi` tab | Move selection down (wraps around). |
| `Up`, `k` | `Wi-Fi` tab | Move selection up (wraps around). |
| `Enter` | `Wi-Fi` tab | Select the highlighted SSID, exit the dashboard, and connect. |
| `r` | All tabs | Refresh active view: re-reads `/sys/class/net` on Status/Live, triggers an immediate `nmcli` rescan on Wi-Fi, or reloads `/var/lib/avnm/usage.toml` on Monthly. |
| `q`, `Esc` | All tabs | Quit the dashboard. |

#### Refresh Behavior

- **Keyboard polling**: every `100 ms`. Only `KeyEventKind::Press` events are handled.
- **Interface counters and Braille graphs**: refreshed every `1 s` by reading `/sys/class/net` via `network::list_interfaces()`. Retains `HISTORY_LEN = 120` samples with peak and session totals.
- **Wi-Fi background scan**: spawned thread calls `nm::live_wifi_scan` every `4 s` (or immediately on `r`). Preserves highlight on the same SSID across refreshes if it is still present.
- **Per-app bandwidth**: if `nethogs` is found on `PATH`, a background thread runs `nethogs::stream_per_app_usage`, which invokes `nethogs -t -d 1 <interface>`.
- **Monthly data**: loaded at startup and reloaded whenever switching to tab 4 or pressing `r`.

### 2. Standalone Live Wi-Fi Picker (`src/tui/wifi_picker.rs`)

Launched by `avnm wifi connect` (with no SSID), `avnm wifi interactive`, or its alias `avnm wifi scan-connect`.

Uses the shared rounded Wi-Fi table with signal bars, percentages, SSIDs, security badges, rotating Braille scan spinner, and keybind footer. Selection stays anchored to the same SSID across refreshes when that SSID remains in the scan results.

#### Key Bindings

| Key | Action |
| --- | --- |
| `Down`, `j` | Move selection down (wraps around). |
| `Up`, `k` | Move selection up (wraps around). |
| `r` | Trigger an immediate background Wi-Fi rescan. |
| `Enter` | Return the highlighted SSID and exit the picker. |
| `q`, `Esc` | Cancel and return `None`. |

#### Refresh Behavior

- **Keyboard polling**: every `100 ms`.
- **Wi-Fi background scan**: spawned thread calls `nm::live_wifi_scan` every `3 s` (or immediately on `r`) until the UI exits and drops the channel receiver.

### 3. Standalone Live Usage Dashboard (`src/tui/usage_dashboard.rs`)

Launched by `avnm usage` when no flags are provided.

Displays a compact header (with clock and `nethogs` badge), two 120-sample Braille graphs (download in green, upload in cyan) with current/peak/session stats, the styled Active Apps table with inline share bars, and a keybind footer.

#### Key Bindings

| Key | Action |
| --- | --- |
| `q`, `Esc` | Quit the dashboard. |

#### Refresh Behavior

- **Keyboard polling**: every `100 ms`.
- **Interface counters and Braille graphs**: refreshed every `1 s` from `/sys/class/net`.
- **Per-app bandwidth**: if `nethogs` is on `PATH`, a background thread streams `nethogs -t -d 1 <interface>`.

### 4. Standalone Monthly Usage Chart (`src/tui/monthly_usage.rs`)

Launched by `avnm usage --month`.

Displays the monthly summary strip (`YYYY-MM`, total bytes, app count, top consumer) above proportional horizontal bars for up to the top 12 apps sorted descending by `rx_bytes + tx_bytes`, with right-aligned byte totals and percentage share of the month's total. When no monthly data exists yet, the empty-state panel directs users to run `sudo avnm usage --install-service`.

#### Key Bindings

| Key | Action |
| --- | --- |
| `r` | Reload `/var/lib/avnm/usage.toml`. |
| `q`, `Esc` | Quit the chart. |

#### Refresh Behavior

- **Keyboard polling**: every `150 ms`.
- **Data loading**: loaded when opened and reloaded on `r`.

## Behavior When `nethogs` Is Missing or Lacks Root Privileges

In both the main dashboard (`Live Usage` tab) and the standalone `avnm usage` dashboard:

- **If `nethogs` is not installed** (checked via `which nethogs`): header badge shows `[nethogs: OFF]`, no `nethogs` thread is spawned, Braille graphs and interface totals still work via `/sys/class/net`, and the table shows `nethogs not installed (sudo apt install nethogs)`.
- **If `nethogs` is installed but run without `sudo`**: header badge shows `[nethogs: SUDO]` (switching to `[nethogs: ON]` automatically if live per-app samples arrive, e.g. via file capabilities). Graphs continue to update from `/sys/class/net`, and the table shows `No active per-app traffic (tip: run with sudo for per-app data)`.

Per-app bandwidth rates in the table are printed directly as `KB/s` from `nethogs -t` output, whereas graph titles display bytes per second formatted in IEC binary units (`B/s`, `KiB/s`, `MiB/s`, `GiB/s`).
