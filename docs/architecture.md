# avnm Architecture

This document tracks the overall design, folder structure, and build roadmap for **avnm** (Aryan Vishwakarma Network Manager).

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