# Storage and Usage Daemon

`avnm` stores data in two TOML files: a per-user configuration file (`settings.toml`) and a system-wide usage history file (`usage.toml`).

## Per-User Settings (`settings.toml`)

Implemented in `src/storage/settings.rs`.

### Location

Resolved in this order:

1. `$XDG_CONFIG_HOME/avnm/settings.toml` (when `XDG_CONFIG_HOME` is set)
2. `$HOME/.config/avnm/settings.toml` (when `XDG_CONFIG_HOME` is unset)

If neither environment variable is set, `load_settings()` returns `Settings::default()` and `save_wifi_interface_preference()` returns an `io::Error` with `ErrorKind::NotFound`.

### Schema

| Field | Type | Default | Description |
| --- | --- | --- | --- |
| `wifi_interface` | `Option<String>` | `None` | Preferred default Wi-Fi interface name (for example, `"wlan0"`). |

Example `settings.toml`:

```toml
wifi_interface = "wlan0"
```

When saving, `save_wifi_interface_preference()` creates parent directories if missing, loads existing settings first so future fields are preserved, updates `wifi_interface`, and writes pretty-printed TOML. If reading or parsing fails during `load_settings()`, it falls back silently to `Settings::default()`.

## Shared Usage History (`usage.toml`)

Implemented in `src/storage/usage.rs`.

### Location

```text
/var/lib/avnm/usage.toml
```

A single shared path is used so both the root `avnm-usage.service` daemon and normal user CLI invocations read the same file. `save_usage()` creates `/var/lib/avnm` if it does not exist.

### Schema

`UsageHistory` is annotated with `#[serde(default)]`, so missing sections or an empty TOML file deserialize cleanly into empty maps instead of failing.

| Type / Field | Rust Type | Key Format | Description |
| --- | --- | --- | --- |
| `ByteCounters.rx_bytes` | `u64` | N/A | Cumulative received bytes (defaults to `0`). |
| `ByteCounters.tx_bytes` | `u64` | N/A | Cumulative transmitted bytes (defaults to `0`). |
| `UsageHistory.last_snapshot` | `BTreeMap<String, ByteCounters>` | Interface name (e.g., `wlan0`) | Last raw kernel byte counters recorded per non-loopback interface. |
| `UsageHistory.daily` | `BTreeMap<String, ByteCounters>` | Local date `YYYY-MM-DD` | Accumulated daily interface byte totals. |
| `UsageHistory.monthly_apps` | `BTreeMap<String, BTreeMap<String, ByteCounters>>` | Local month `YYYY-MM` -> app name | Accumulated monthly per-application byte totals reported by the daemon. |

Example `usage.toml`:

```toml
[last_snapshot.wlan0]
rx_bytes = 1000
tx_bytes = 500

[daily."2026-12-28"]
rx_bytes = 1200
tx_bytes = 400

[monthly_apps."2026-12".firefox]
rx_bytes = 500000
tx_bytes = 50000
```

If `/var/lib/avnm/usage.toml` is missing, unreadable, or invalid TOML, `load_usage()` returns `UsageHistory::default()`.

## Byte Delta Calculation and Loopback Exclusion

In `src/usage/mod.rs`, `record_and_summarize(interfaces)` updates `daily` and `last_snapshot` from current `/sys/class/net` counters:

1. Any interface where `kind == InterfaceKind::Loopback` is skipped so loopback traffic is excluded from totals.
2. Missing `rx_bytes` or `tx_bytes` values default to `0`.
3. For each remaining interface, `avnm` looks up the previous snapshot in `last_snapshot`:
   - If a previous snapshot exists and `current >= prev`, the delta is `current - prev`.
   - If a previous snapshot exists and `current < prev` (for example, after a reboot or kernel counter reset), the delta is treated as `current`.
   - If no previous snapshot exists yet, the delta is treated as `current`.
4. The delta is added to `daily[YYYY-MM-DD]` using the current local date from `chrono::Local::now()`.
5. `last_snapshot[interface_name]` is overwritten with `(current_rx, current_tx)`.
6. `usage::save_usage(&history)` writes the updated file; save errors are printed as warnings to stderr rather than aborting the command.
7. `summarize()` sums `daily` into `UsageSummary { today, month, total }` (matching `YYYY-MM-DD` for `today`, prefix `YYYY-MM` for `month`, and all entries for `total`).

## Background Daemon (`avnm-usage.service`)

Implemented in `src/usage/daemon.rs`.

### Systemd Unit

Running `sudo avnm usage --install-service` resolves the current executable path (`std::env::current_exe()`) and writes `/etc/systemd/system/avnm-usage.service`:

```ini
[Unit]
Description=avnm per-app monthly network usage collector
After=network-online.target

[Service]
ExecStart=<path-to-avnm> usage --daemon
Restart=always
RestartSec=5
Environment=AVNM_INTERFACE=<interface>

[Install]
WantedBy=multi-user.target
```

After writing the unit file, `install_systemd_service()` executes:

1. `systemctl daemon-reload`
2. `systemctl enable --now avnm-usage.service`

### `AVNM_INTERFACE`

When `avnm usage --daemon` starts, it checks the `AVNM_INTERFACE` environment variable first. If unset, it falls back to `resolve_wifi_interface()`.

### Uninstalling the Service

Running `sudo avnm usage --uninstall-service`:

1. Runs `systemctl disable --now avnm-usage.service` (ignoring errors if already stopped or disabled).
2. Removes `/etc/systemd/system/avnm-usage.service` if it exists.
3. Runs `systemctl daemon-reload`.

### Collector Behavior and Flush Interval

`run_collector(interface)`:

- Spawns `nethogs -t -d 5 <interface>` with piped stdout and discarded stderr.
- Parses non-zero lines with at least 3 whitespace-separated columns (`<proc_col> <tx_kbps> <rx_kbps>`).
- Extracts the app name from the third-to-last `/`-separated segment of `<proc_col>` (for example, `/usr/bin/firefox/1234/1000` becomes `firefox`); if fewer than 3 segments exist, keeps `<proc_col>` as the app name.
- Adds `(rate_kbps * 1024.0 * 5.0) as u64` bytes to `monthly_apps[YYYY-MM][app_name]` (where `YYYY-MM` is the current local month).
- Counts `Refreshing:` markers and flushes `usage.toml` to disk every **6 ticks** (approximately every **30 seconds** at the 5-second interval).
- Registers a `ctrlc` signal handler (with `termination` feature) covering `SIGINT` and `SIGTERM`. When triggered (or when `nethogs` stdout reaches EOF), it kills the `nethogs` child process and performs a final flush of in-memory counts to `/var/lib/avnm/usage.toml`.

> Note: Both `avnm-usage.service` and `avnm usage --today` write to `/var/lib/avnm/usage.toml` without file locking. The daemon reads the file once at startup and overwrites it on each flush, so concurrent writes from separate processes can overwrite each other's updates.
