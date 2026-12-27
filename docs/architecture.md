# avnm Architecture

This document tracks the overall design, planned commands, folder structure, and build roadmap for **avnm** (Aryan Vishwakarma Network Manager).

---

## Core Design Idea

`avnm` is a Linux-only network manager written in Rust. Instead of tying CLI commands directly to raw system calls, the codebase separates concerns into layers:

1. **CLI (`cli/`)** — Parses user commands with `clap` and prints clean output.
2. **Core (`core/`)** — Shared errors, config, state, and orchestration logic.
3. **Domain (`network/`, `wifi/`, `hotspot/`, `usage/`)** — Clean Rust structs and business logic (e.g., an `AccessPoint` struct, signal strength formatting, AP+STA compatibility checks).
4. **Backend (`backend/`)** — Runs the actual Linux tools (`nmcli`, `iw`, `ip`, `procfs`, etc.) and returns parsed data to the domain layer.
5. **TUI (`tui/`)** — Future terminal UI built on top of the exact same `lib.rs` core.

Putting all core logic in `src/lib.rs` keeps `src/main.rs` tiny and allows both the CLI and future TUI (plus tests/examples) to share the same code.

---

## Planned CLI Commands

### Network Status & Devices
```bash
avnm status                         # Show current network & connection status
avnm device list                    # List available network interfaces
```

### Wi-Fi
```bash
avnm wifi scan                      # Scan for nearby Wi-Fi networks
avnm wifi connect "SSID"            # Connect to a Wi-Fi network
avnm wifi scan and connect          # Scan the network dynamically and use dialoguer to navigate through wifi       available and hit enter to enter the password after entering the password wifi connects
avnm wifi disconnect                # Disconnect from the active Wi-Fi network
avnm wifi saved                     # List saved Wi-Fi profiles
avnm wifi forget "SSID"             # Remove a saved Wi-Fi profile
```

### Hotspot
```bash
avnm hotspot start                  # Start hotspot using default config
avnm hotspot start --ssid "Aryan-Hotspot"  # Start hotspot with a custom SSID
avnm hotspot stop                   # Stop the active hotspot
avnm hotspot status                 # Check hotspot status & active clients
```

### Data Usage
```bash
avnm usage                          # Show overall data usage summary
avnm usage --today                  # Show today's data usage
avnm usage --month                  # Show this month's data usage
```

### System Diagnostics
```bash
avnm doctor                         # Run health checks (tools, permissions, AP+STA support)
avnm backend                        # Show the active/detected Linux network backend
```

---

## Planned Folder Structure (North Star)

> **Rule:** Only create a file when you are actively writing code for it. Empty placeholder files are avoided while the MVP is being built.

```text
avnm/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
├── .gitignore
├── rustfmt.toml
│
├── src/
│   ├── main.rs                 # Thin entrypoint: parses CLI & calls lib.rs
│   ├── lib.rs                  # Public crate root exposing modules
│   │
│   ├── cli/                    # Command-line interface (clap)
│   │   ├── mod.rs
│   │   ├── args.rs             # Parser & Subcommand definitions
│   │   ├── commands.rs         # Subcommand handlers
│   │   ├── output.rs           # Table / color / plain text formatting
│   │   └── interactive.rs      # Password prompts & selection menus
│   │
│   ├── core/                   # Shared plumbing
│   │   ├── mod.rs
│   │   ├── manager.rs          # High-level coordinator
│   │   ├── state.rs            # Current runtime state
│   │   ├── error.rs            # Unified crate error enum
│   │   ├── config.rs           # Config loading/saving
│   │   └── events.rs           # Internal events (useful for TUI later)
│   │
│   ├── network/                # General networking abstractions
│   │   ├── mod.rs
│   │   ├── interface.rs
│   │   ├── device.rs
│   │   ├── connection.rs
│   │   ├── ip.rs
│   │   ├── dns.rs
│   │   ├── routing.rs
│   │   └── status.rs
│   │
│   ├── wifi/                   # Wi-Fi domain logic
│   │   ├── mod.rs
│   │   ├── scanner.rs
│   │   ├── access_point.rs
│   │   ├── connection.rs
│   │   ├── security.rs
│   │   ├── profiles.rs
│   │   └── signal.rs
│   │
│   ├── hotspot/                # Hotspot & AP+STA sharing
│   │   ├── mod.rs
│   │   ├── manager.rs
│   │   ├── config.rs
│   │   ├── sharing.rs
│   │   └── compatibility.rs    # Parses `iw phy` limits (channels, AP+STA)
│   │
│   ├── usage/                  # Data usage tracking
│   │   ├── mod.rs
│   │   ├── monitor.rs
│   │   ├── process.rs
│   │   ├── interface.rs
│   │   ├── statistics.rs
│   │   ├── history.rs
│   │   └── storage.rs
│   │
│   ├── backend/                # OS / external tool adapters
│   │   ├── mod.rs
│   │   ├── traits.rs
│   │   ├── detection.rs        # Detect available Linux network tools
│   │   ├── command.rs          # Safe wrapper around std::process::Command
│   │   └── linux/
│   │       ├── mod.rs
│   │       ├── network_manager.rs
│   │       ├── wpa_supplicant.rs
│   │       ├── iw.rs
│   │       ├── iwctl.rs
│   │       ├── ip.rs
│   │       ├── nftables.rs
│   │       └── procfs.rs
│   │
│   ├── storage/                # Persistent profiles & usage history
│   │   ├── mod.rs
│   │   ├── database.rs
│   │   ├── settings.rs
│   │   └── migrations.rs
│   │
│   └── tui/                    # Future terminal UI (ratatui + crossterm)
│       ├── mod.rs
│       ├── app.rs
│       ├── event.rs
│       ├── ui.rs
│       ├── theme.rs
│       └── screens/
│           ├── mod.rs
│           ├── dashboard.rs
│           ├── wifi.rs
│           ├── hotspot.rs
│           ├── devices.rs
│           └── usage.rs
│
├── config/
│   └── default.toml
├── tests/
│   ├── cli_tests.rs
│   ├── wifi_tests.rs
│   ├── hotspot_tests.rs
│   └── usage_tests.rs
├── docs/
│   ├── architecture.md
│   ├── commands.md
│   ├── backend.md
│   └── roadmap.md
└── examples/
    └── basic_connection.rs
```

---

## Phased Build Plan

### Phase 1: MVP CLI (Start Here)
Goal: A working, modular binary with nested `clap` subcommands (`wifi`, `device`, `hotspot`, `usage`, `status`, `doctor`, `backend`).
- [x] `src/main.rs` and `src/lib.rs`
- [ ] `src/core/error.rs` — basic error enum
- [ ] `src/cli/args.rs` — `clap` derive structs matching the planned CLI commands
- [ ] `src/backend/command.rs` — helper to run Linux commands and capture stdout/stderr
- [ ] `src/backend/linux/network_manager.rs` — run `nmcli` for `status`, `device list`, and `wifi scan/connect`
- [ ] `src/wifi/access_point.rs` & `src/wifi/scanner.rs` — parse raw output into structs

### Phase 2: Better UX & Network Info
Goal: Make daily Wi-Fi usage dead simple.
- [ ] `src/cli/output.rs` — clean table formatting and signal bars
- [ ] `src/cli/interactive.rs` — password prompt when not passed via flag
- [ ] `src/network/status.rs` & `interface.rs` — show active connection, IP, DNS, gateway
- [ ] `src/wifi/profiles.rs` — implement `wifi saved`, `wifi disconnect`, and `wifi forget`
- [ ] `src/backend/detection.rs` — power `avnm backend` and `avnm doctor`

### Phase 3: Hotspot & AP + STA
Goal: Check hardware limits and run a hotspot alongside Wi-Fi where supported.
- [ ] `src/backend/linux/iw.rs` — parse `iw dev` and `iw phy <phy> info`
- [ ] `src/hotspot/compatibility.rs` — detect AP + STA support and channel constraints (e.g., single-channel `#channels <= 1` limits)
- [ ] `src/hotspot/manager.rs` & `sharing.rs` — implement `hotspot start/stop/status` and handle NAT/forwarding

### Phase 4: Data Usage Tracking
Goal: Track per-interface and per-app data usage.
- [ ] `src/backend/linux/procfs.rs` — read interface byte counters from `/proc/net/dev`
- [ ] `src/usage/monitor.rs` & `statistics.rs` — power `usage`, `usage --today`, and `usage --month`
- [ ] `src/usage/storage.rs` — persist history (start with JSON/TOML before considering SQLite)

### Phase 5: TUI
Goal: Full interactive terminal interface using `ratatui` and `crossterm`.
- [ ] `src/tui/app.rs`, `event.rs`, `ui.rs`, `theme.rs`
- [ ] Screens: `dashboard`, `wifi`, `hotspot`, `devices`, `usage`