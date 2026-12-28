# Architecture

`avnm` is organized as a Rust library crate (`src/lib.rs`) paired with a thin binary entry point (`src/main.rs`). External integration tests under `tests/` exercise the public library API directly.

## Entry Point and Crate Layout

`src/main.rs` parses command-line arguments using `avnm::cli::args::Cli::parse()` and performs a single dispatch:

- If a subcommand is present, calls `avnm::cli::commands::run(cmd)`.
- If no subcommand is given, calls `avnm::cli::commands::handle_dashboard()`.

## Module Map

| Path | Responsibilities | Key Exported Items |
| --- | --- | --- |
| `src/main.rs` | Binary entry point; parses CLI arguments and dispatches to subcommand handlers or the default dashboard. | `main` |
| `src/lib.rs` | Library root declaring all top-level modules. | `backend`, `cli`, `network`, `storage`, `tui`, `usage`, `wifi` |
| `src/backend/mod.rs` | Declares command execution helpers and platform backend modules. | `command`, `linux` |
| `src/backend/command.rs` | Checks executable availability via `which` and runs external commands while capturing UTF-8 stdout/stderr. | `command_exists`, `run_command` |
| `src/backend/linux/mod.rs` | Declares Linux networking tool wrappers. | `iw`, `nethogs`, `nm` |
| `src/backend/linux/iw.rs` | Checks AP + STA support via `iw phy` and parses/runs `iw dev <iface> scan`. | `check_ap_sta_support`, `parse_iw_scan`, `scan_wifi` |
| `src/backend/linux/nm.rs` | Wraps `nmcli` for Wi-Fi scanning, connecting, disconnecting, saved profile management, and hotspots. | `ScannedNetwork`, `connect_wifi`, `disconnect`, `live_wifi_scan`, `list_saved_wifi`, `forget_wifi`, `connect_saved_wifi`, `start_hotspot`, `stop_hotspot`, `hotspot_status` |
| `src/backend/linux/nethogs.rs` | Streams and parses per-process bandwidth usage batches from `nethogs -t -d 1 <iface>`. | `AppUsage`, `stream_per_app_usage` |
| `src/cli/mod.rs` | Declares CLI submodules. | `args`, `commands`, `interactive`, `output` |
| `src/cli/args.rs` | Defines `clap` parser structs and subcommand enums. | `Cli`, `Commands`, `DeviceCommands`, `WifiCommands`, `HotspotCommands` |
| `src/cli/commands.rs` | Implements dispatch and handlers for every CLI subcommand and the default dashboard. | `run`, `handle_dashboard` |
| `src/cli/interactive.rs` | Provides `dialoguer` terminal prompts for interface selection, passwords, and network menus (`select_wifi_network` is currently unused by `commands.rs`). | `prompt_user_to_select_default_wifi_interface`, `prompt_wifi_password`, `select_wifi_network` |
| `src/cli/output.rs` | Pure formatting helpers for IEC byte sizes and IP address lists. | `format_bytes`, `format_ips` |
| `src/network/mod.rs` | Declares interface/IP modules and re-exports core types. | `interface`, `ip`, `Interface`, `InterfaceKind`, `OperationalState`, `list_interfaces` |
| `src/network/interface.rs` | Enumerates `/sys/class/net` entries and reads operational state, kind, MAC, MTU, byte counters, and IPs. | `OperationalState`, `InterfaceKind`, `Interface`, `list_interfaces` |
| `src/network/ip.rs` | Pure helper filtering `if_addrs::Interface` slices into `(ipv4, ipv6)` string vectors for a given interface name. | `get_ips` |
| `src/storage/mod.rs` | Declares persistent TOML storage modules. | `settings`, `usage` |
| `src/storage/settings.rs` | Reads and writes user preferences (`settings.toml`) under `$XDG_CONFIG_HOME/avnm/` or `~/.config/avnm/`. | `Settings`, `load_settings`, `save_wifi_interface_preference` |
| `src/storage/usage.rs` | Reads and writes shared usage history (`/var/lib/avnm/usage.toml`). | `ByteCounters`, `UsageHistory`, `load_usage`, `save_usage` |
| `src/tui/mod.rs` | Declares all TUI view modules. | `dashboard`, `monthly_usage`, `usage_dashboard`, `wifi_picker` |
| `src/tui/dashboard.rs` | Main four-tab interactive dashboard combining Status, Wi-Fi, Live Usage, and Monthly Usage. | `DashboardAction`, `run_dashboard` |
| `src/tui/wifi_picker.rs` | Standalone live-refreshing Wi-Fi scanner and selector TUI. | `pick_wifi_live` |
| `src/tui/usage_dashboard.rs` | Standalone live download/upload sparkline and per-app bandwidth table TUI. | `run_usage_dashboard` |
| `src/tui/monthly_usage.rs` | Standalone horizontal bar chart TUI for monthly per-app usage. | `show_monthly_apps_tui` |
| `src/usage/mod.rs` | Computes interface byte deltas, updates daily totals, and aggregates today/month/total summaries. | `daemon`, `UsageSummary`, `record_and_summarize` |
| `src/usage/daemon.rs` | Runs the background `nethogs -t -d 5` collector loop and manages the `avnm-usage.service` systemd unit. | `run_collector`, `install_systemd_service`, `uninstall_systemd_service`, `is_service_active` |
| `src/wifi/mod.rs` | Shared wireless access point data model. | `AccessPoint` |

## Separation of Pure Logic and Side Effects

Where feasible, `avnm` separates pure parsing, filtering, and formatting functions from functions that spawn external processes or read system files:

- **`iw::parse_iw_scan` vs. `iw::scan_wifi`**: `parse_iw_scan(&str) -> Vec<AccessPoint>` parses raw `iw` scan text with no I/O or subprocesses, making it directly unit/integration testable in `tests/wifi_tests.rs`. `scan_wifi(&str)` handles spawning `iw dev <interface> scan` and delegates parsing to `parse_iw_scan`.
- **`cli::output::format_bytes` and `cli::output::format_ips`**: Pure formatting helpers tested in `tests/output_tests.rs`.
- **`network::ip::get_ips`**: Pure filtering over a slice of `if_addrs::Interface` values, separated from `network::interface::list_interfaces()`.
- **`cli::args::Cli`**: Declarative `clap` schema tested directly with `Cli::try_parse_from` in `tests/cli_tests.rs` without executing command handlers.
- **`storage::usage::UsageHistory`**: Pure `serde`/TOML data structure tested via round-trip serialization in `tests/usage_tests.rs` without touching `/var/lib/avnm/usage.toml`.

Not all parsers are currently separated this way: `nm::live_wifi_scan`, `nm::list_saved_wifi`, `nm::hotspot_status`, `iw::check_ap_sta_support`, and the `nethogs` line parsing in `backend/linux/nethogs.rs` and `usage/daemon.rs` currently parse directly inside the functions that execute the external commands.

## How `avnm` Reads System Data

| Data Source | Module(s) | What Is Read |
| --- | --- | --- |
| `/sys/class/net/<iface>/` | `src/network/interface.rs` | `operstate`, `wireless/` directory presence, `type` (`772` loopback, `1` Ethernet), `address` (MAC), `mtu`, `statistics/rx_bytes`, and `statistics/tx_bytes`. Interfaces whose `operstate` cannot be read are logged to stderr and skipped. |
| `if-addrs` crate | `src/network/interface.rs`, `src/network/ip.rs` | OS-reported IPv4 and IPv6 addresses, queried once per `list_interfaces()` call (falling back to an empty list on error) and matched to interfaces by name. |
| `iw` | `src/backend/linux/iw.rs` | `iw phy` for AP + STA support in `avnm doctor`, and `iw dev <iface> scan` (library wrapper, currently not called by CLI). |
| `nmcli` | `src/backend/linux/nm.rs` | `nmcli -t -f SSID,SIGNAL,SECURITY dev wifi list ifname <iface> --rescan yes`, `nmcli -t -f NAME,TYPE connection show`, `nmcli dev wifi connect`, `nmcli connection up`, `nmcli dev disconnect`, `nmcli connection delete`, `nmcli dev wifi hotspot`, `nmcli connection down Hotspot`, and `nmcli -t -f NAME,DEVICE connection show --active`. |
| `nethogs` | `src/backend/linux/nethogs.rs`, `src/usage/daemon.rs` | `nethogs -t -d 1 <iface>` for live TUI updates and `nethogs -t -d 5 <iface>` for the background monthly collector daemon. Expects columns `<proc_path_pid_uid> <tx_kbps> <rx_kbps>` and `Refreshing:` markers. |
| `systemctl` | `src/usage/daemon.rs` | `is-active --quiet`, `daemon-reload`, `enable --now`, and `disable --now` for `avnm-usage.service`. |
| `which` | `src/backend/command.rs` | Checks whether external binaries exist on `PATH`. |
