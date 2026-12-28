# Testing

This document describes the test suite layout, why tests avoid privileged operations and live radio hardware, and the commands used to check formatting, lints, tests, and release builds.

## Test Suite Layout

All tests currently reside as integration tests under `tests/`. There are no `#[cfg(test)]` unit test modules inside `src/`.

| Test File | What It Verifies |
| --- | --- |
| `tests/cli_tests.rs` | `clap` parsing via `Cli::try_parse_from`: bare `avnm` (`command` is `None`), rejection of unknown subcommands, `usage --today` and `usage --month`, all `wifi` subcommands (`scan`, `connect`, `connect <SSID>`, `interactive`, alias `scan-connect`, `disconnect`, `saved`, `forget <SSID>`), `device list` and rejecting bare `device`, and top-level `status` and `doctor`. |
| `tests/network_tests.rs` | Calls `network::list_interfaces()` on Linux sysfs and checks that at least one interface is returned, a loopback interface named `lo` exists, and all interface names are non-empty. |
| `tests/output_tests.rs` | Tests pure formatting helpers `format_bytes` (`500 B`, `1.00 KiB`, `1.00 MiB`, `1.00 GiB`) and `format_ips` (empty slice -> `N/A`, single address, multiple comma-separated addresses). |
| `tests/usage_tests.rs` | Verifies `UsageHistory` deserialization from an empty TOML string (confirming `#[serde(default)]` works) and verifies a full TOML round-trip covering `last_snapshot`, `daily`, and `monthly_apps`. |
| `tests/wifi_tests.rs` | Tests `parse_iw_scan` with realistic multi-BSS sample input (including an empty/hidden SSID), empty input, and missing/invalid frequency and signal fields. |

## Hardware-Free and Root-Free Design

The test suite is structured so every test runs on a standard Linux machine or CI runner without `sudo`, NetworkManager, `nethogs`, or physical Wi-Fi hardware:

- CLI tests parse argument arrays in memory with `Cli::try_parse_from` and never execute command handlers.
- Wi-Fi parsing tests feed static text fixtures to the pure `parse_iw_scan` function instead of running `iw dev <iface> scan`.
- Usage storage tests serialize and deserialize `UsageHistory` in memory with `toml` instead of touching `/var/lib/avnm/usage.toml`.
- Formatting tests operate on literal integers and string slices.
- Network tests read `/sys/class/net` (which is world-readable on Linux) and assert only on the presence of `lo` and non-empty interface names rather than assuming a Wi-Fi card exists.

## Verification Commands

Run these commands from the repository root:

```bash
# Check formatting against .rustfmt.toml
cargo fmt --check

# Run Clippy lints across library, binary, and test targets
cargo clippy --all-targets

# Run all integration tests
cargo test

# Build the optimized release binary
cargo build --release
```

Note that `.rustfmt.toml` sets `edition = "2024"` and `style_edition = "2024"`, `max_width = 100`, `tab_spaces = 4`, `hard_tabs = false`, and Unix newlines.
