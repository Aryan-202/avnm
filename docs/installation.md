# Installation

This document covers supported platforms, dependencies, installation methods, and permission requirements for `avnm`.

## Supported Operating Systems

`avnm` is **Linux-only**. Windows and macOS are not supported because the crate depends directly on Linux-specific interfaces and utilities:

- Network interface discovery reads directly from `/sys/class/net/<interface>/` (`operstate`, `type`, `wireless`, `address`, `mtu`, `statistics/rx_bytes`, and `statistics/tx_bytes`).
- Wireless management and scanning shell out to Linux tools (`nmcli` and `iw`).
- Per-application bandwidth tracking streams output from `nethogs`.
- Background monthly usage tracking installs and manages a `systemd` unit at `/etc/systemd/system/avnm-usage.service`.

## Dependencies

### Build Dependencies

- **Rust and Cargo** (the crate specifies `edition = "2021"` in `Cargo.toml`; `.rustfmt.toml` uses `edition = "2024"` and `style_edition = "2024"`).

Direct Rust crate dependencies declared in `Cargo.toml`:

| Crate | Version | Purpose |
| --- | --- | --- |
| `chrono` | `0.4.46` | Local date and month formatting (`YYYY-MM-DD`, `YYYY-MM`). |
| `clap` | `4.6.10` | CLI argument and subcommand parsing (`derive` feature). |
| `crossterm` | `0.29.0` | Raw mode, alternate screen, and keyboard event polling. |
| `ctrlc` | `3.5.4` | `SIGINT` and `SIGTERM` handling in the usage daemon (`termination` feature). |
| `dialoguer` | `0.12.1` | Interactive terminal prompts for interface selection and passwords. |
| `if-addrs` | `0.16.0` | Querying IPv4 and IPv6 addresses assigned to network interfaces. |
| `ratatui` | `0.30.2` | Rendering TUI dashboards, tables, sparklines, lists, and bar charts. |
| `serde` | `1.0.230` | Serialization and deserialization (`derive` feature). |
| `toml` | `1.2.3` | Reading and writing `settings.toml` and `usage.toml`. |

### Runtime System Dependencies

`avnm` invokes external system binaries through `std::process::Command` and checks availability with `which`.

| Tool | Required For | Notes |
| --- | --- | --- |
| `nmcli` | Wi-Fi scanning, connecting, disconnecting, saved profiles, and hotspots | Part of NetworkManager. Checked by `avnm doctor`. |
| `iw` | AP + STA capability check in `avnm doctor` and `iw` scan wrapper | Checked by `avnm doctor`. |
| `nethogs` | Live per-app bandwidth tables and background monthly per-app collector | Optional for basic CLI commands; required for per-app usage data. Checked by `avnm doctor`. |
| `systemctl` | Installing, removing, and checking status of `avnm-usage.service` | Required for `--install-service`, `--uninstall-service`, and service status in `avnm doctor`. |
| `which` | Checking whether external tools exist on `PATH` | Used internally by `avnm doctor` and TUI checks for `nethogs`. |
| `wpa_supplicant` | Checked by `avnm doctor` | Not invoked directly by the current codebase. |
| `hostapd` | Checked by `avnm doctor` | Not invoked directly by the current codebase. |
| `dnsmasq` | Checked by `avnm doctor` | Not invoked directly by the current codebase. |

On Debian/Ubuntu systems, missing runtime tools such as `nethogs` can be installed with your package manager (for example, `sudo apt install nethogs`).

## Installing from crates.io

```bash
cargo install avnm
```

Ensure Cargo's binary directory (typically `~/.cargo/bin`) is on your `PATH`.

## Building from Source

```bash
git clone https://github.com/Aryan-202/avnm.git
cd avnm
cargo build --release
```

The compiled binary is written to `target/release/avnm`.

## Running Tests

Run the test suite with:

```bash
cargo test
```

See [testing.md](testing.md) for details on what each test file covers and additional formatting and linting commands.

## Required Permissions

Most `avnm` commands run as a normal user (including `avnm status`, `avnm device list`, `avnm wifi ...`, `avnm doctor`, and reading existing usage data). Root privileges via `sudo` are needed in the following cases:

| Action | Why `sudo` Is Needed |
| --- | --- |
| Live per-application traffic in `avnm` or `avnm usage` | `nethogs` requires elevated privileges to capture per-process socket traffic. Without `sudo`, the per-app table remains empty. |
| `sudo avnm usage --install-service` | Writes `/etc/systemd/system/avnm-usage.service` and runs `systemctl daemon-reload` and `systemctl enable --now avnm-usage.service`. |
| `sudo avnm usage --uninstall-service` | Runs `systemctl disable --now avnm-usage.service`, deletes `/etc/systemd/system/avnm-usage.service`, and runs `systemctl daemon-reload`. |
| Writing `/var/lib/avnm/usage.toml` | `avnm usage --today` calls `record_and_summarize`, which attempts to write to `/var/lib/avnm/usage.toml`. Standard users typically lack write permission to `/var/lib/avnm/` and will see a warning on stderr while still receiving the computed summary. |
