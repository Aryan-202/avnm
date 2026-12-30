# Changelog

All notable changes to `avnm` are documented in this file.

The format follows Keep a Changelog, and this project adheres to Semantic Versioning.

## [Unreleased]

## [0.1.3] - 2026-12-30

### Added

- Shared dark TUI theme (`src/tui/theme.rs`) and reusable widgets (`src/tui/widgets.rs`), including:
  - RAII `TerminalSession` with panic-hook cleanup.
  - High-resolution Braille throughput graphs (`Canvas` with `Marker::Braille`), retaining 120 one-second samples with current rate, peak rate, and session total (`Σ`) legends.
  - Inline Wi-Fi signal strength bar meters, normalized security badges (`[WPA3]`, `[WPA2]`, `[WPA]`, `[WEP]`, `[Open]`), and rotating Braille scan spinner.
  - Monthly usage summary strip and proportional horizontal usage bars with aligned byte totals and percentage share.
  - Shared single-line keybind footer and `nethogs` availability badge (`ON` / `SUDO` / `OFF`).
- Hardware-free, root-free integration test suite `tests/tui_tests.rs` covering signal parsing/thresholds, bar rendering, security badges, percentage share math, throughput history tracking, graph scaling/windowing, spinner cycling, status badges, and truncation.
- Manual refresh key binding (`r`) across dashboard tabs and standalone Wi-Fi picker / monthly usage views.

### Changed

- Redesigned all four TUI views (`dashboard.rs`, `wifi_picker.rs`, `usage_dashboard.rs`, `monthly_usage.rs`) with rounded borders, responsive `80x24` layouts, alternating row shading, and unified styling.
- Updated `docs/tui.md` for the new layout, widgets, and key bindings.
- CI release workflow now auto-publishes to crates.io and fixes APT `Release` headers (`8dbcaa8`).

### Fixed

- Updated outdated `sudo avnm usage-daemon` empty-state notice in `src/tui/monthly_usage.rs` to `sudo avnm usage --install-service`.

## [0.1.2] - 2026-12-29

### Added

- Release CI workflow for building `.deb` packages and publishing an APT repository on GitHub Pages (`f3b7fd7`).

## [0.1.1] - 2026-12-28

### Added

- Documentation suite under `docs/` (`README.md`, `installation.md`, `commands.md`, `tui.md`, `architecture.md`, `storage-and-daemon.md`, `testing.md`, `troubleshooting.md`).
- Governance files: `CONTRIBUTING.md`, `CODE_OF_CONDUCT.md`, `SECURITY.md`, and `CHANGELOG.md`.

### Changed

- Updated `README.md` with working CLI/TUI usage commands and links to documentation and governance files.
- Removed outdated `.vscode`/old architecture documentation in favor of `docs/architecture.md` (commit `e503942`).
- Streamlined error handling using `io::Error::other` across `command`, `interactive`, and `nm` modules (commits `be0dc5b`, `5d3ac1c`).
- Formatted codebase with `cargo fmt` (commit `c8f516c`) and expanded module/function doc comments (commit `465eb3f`).

## [0.1.0] - 2026-12-28

### Added

- **CLI and argument parsing** (`src/cli/args.rs`, `src/cli/commands.rs`, `src/cli/output.rs`, `src/cli/interactive.rs`):
  - Bare `avnm` launches the four-tab interactive dashboard TUI.
  - `avnm status` displays active non-loopback interfaces, IPv4 addresses, and rx/tx totals.
  - `avnm device list` enumerates interfaces from `/sys/class/net` and saves a default Wi-Fi interface preference to `settings.toml`.
  - `avnm doctor` checks AP + STA hardware capability via `iw phy`, checks availability of `nethogs`, `nmcli`, `iw`, `wpa_supplicant`, `hostapd`, and `dnsmasq`, and checks whether `avnm-usage.service` is active.
  - Global `-v` / `--verbose` flag parsed by `clap` (not yet wired to command handlers).
- **Wi-Fi management** (`src/backend/linux/nm.rs`, `src/backend/linux/iw.rs`, `src/wifi/mod.rs`):
  - `avnm wifi scan` using `nmcli --rescan yes`.
  - `avnm wifi connect [SSID]` (saved profile activation or password prompt, or live picker when SSID is omitted).
  - `avnm wifi interactive` (alias: `scan-connect`) launching the live-refreshing Wi-Fi picker TUI.
  - `avnm wifi disconnect`, `avnm wifi saved`, and `avnm wifi forget <SSID>`.
  - Library helper `iw::parse_iw_scan` and `iw::scan_wifi` for parsing/running `iw dev <iface> scan`.
  - AP + STA support check via `iw::check_ap_sta_support`.
- **Hotspot management** (`src/backend/linux/nm.rs`, `src/cli/commands.rs`):
  - `avnm hotspot start [--ssid <SSID>] [--password <PASSWORD>]` (default SSID `Linux-Hotspot`, minimum 8-character password check).
  - `avnm hotspot stop` and `avnm hotspot status` targeting the `Hotspot` NetworkManager connection.
- **Usage tracking and daemon** (`src/usage/mod.rs`, `src/usage/daemon.rs`, `src/backend/linux/nethogs.rs`, `src/storage/usage.rs`):
  - `avnm usage` live download/upload sparkline and per-application `nethogs` dashboard.
  - `avnm usage --today` daily interface summary excluding loopback interfaces and handling kernel counter resets.
  - `avnm usage --month` horizontal bar chart TUI of top 12 monthly applications.
  - `avnm usage --install-service`, `avnm usage --uninstall-service`, and hidden `avnm usage --daemon` managing `/etc/systemd/system/avnm-usage.service` with `AVNM_INTERFACE`, 30-second periodic flushes, and `SIGINT`/`SIGTERM` shutdown flush.
- **Terminal user interfaces** (`src/tui/`):
  - Main tabbed dashboard (`dashboard.rs`) with Status, Wi-Fi, Live Usage, and Monthly Usage tabs.
  - Standalone live Wi-Fi picker (`wifi_picker.rs`).
  - Standalone live usage dashboard (`usage_dashboard.rs`).
  - Standalone monthly usage bar chart (`monthly_usage.rs`).
- **Storage** (`src/storage/settings.rs`, `src/storage/usage.rs`):
  - Per-user settings in `$XDG_CONFIG_HOME/avnm/settings.toml` (or `~/.config/avnm/settings.toml`).
  - Shared usage history in `/var/lib/avnm/usage.toml` with `#[serde(default)]`.
- **Network inspection** (`src/network/interface.rs`, `src/network/ip.rs`):
  - Interface discovery from `/sys/class/net` with `if-addrs` IPv4/IPv6 extraction.
- **Integration tests** (`tests/`):
  - `tests/cli_tests.rs`, `tests/network_tests.rs`, `tests/output_tests.rs`, `tests/usage_tests.rs`, and `tests/wifi_tests.rs`.

### Fixed

- Added `#[serde(default)]` on `UsageHistory` so empty or partial `usage.toml` files deserialize cleanly to defaults (commit `e4aa0da`).
