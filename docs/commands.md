# CLI Command Reference

This reference matches the parser definitions in `src/cli/args.rs` and command handlers in `src/cli/commands.rs`.

## Global Flags

Global flags are defined on the top-level `Cli` struct in `src/cli/args.rs` (with `clap` automatically providing help and version flags).

| Flag | Short | Default | Description |
| --- | --- | --- | --- |
| `--verbose` | `-v` | `false` | Accepted globally across subcommands. **Note:** `src/main.rs` does not currently forward `cli.verbose` to command handlers, so enabling it does not yet change output. |
| `--help` | `-h` | N/A | Print help information for `avnm` or a subcommand. |
| `--version` | `-V` | N/A | Print the crate version (`0.1.0`) from `Cargo.toml`. |

## Command Overview

### `avnm` (No Subcommand)

Launches the default four-tab interactive TUI dashboard on the resolved Wi-Fi interface. If you select a network inside the Wi-Fi tab and press `Enter`, the dashboard exits, restores the terminal, and invokes the same connection flow as `avnm wifi connect <SSID>`.

```bash
avnm
sudo avnm   # Required if you want live per-app bandwidth from nethogs
```

### `avnm status`

Lists all non-loopback network interfaces currently reporting operational state `Up` in `/sys/class/net/<iface>/operstate`. Prints `You are offline` if no non-loopback interface is up.

For each active interface, prints:

- Interface name and kind (`Wifi`, `Ethernet`, `Other`)
- IPv4 address list (or `N/A`)
- Cumulative received and transmitted bytes formatted with binary IEC units (`B`, `KiB`, `MiB`, `GiB`)

```bash
avnm status
```

### `avnm device list`

Lists every interface discovered under `/sys/class/net`, displaying name, kind, operational state, MAC address, MTU, received bytes, transmitted bytes, IPv4 addresses, and IPv6 addresses.

After printing the list, it checks available Wi-Fi interfaces and calls the interface selection helper:

- If no Wi-Fi interfaces exist, prints a notice.
- If one Wi-Fi interface exists, selects it automatically without prompting and saves it as `wifi_interface` in `settings.toml`.
- If multiple Wi-Fi interfaces exist, prompts interactively via `dialoguer` and saves the selection to `settings.toml`.

```bash
avnm device list
```

### Wi-Fi Commands (`avnm wifi`)

All `avnm wifi` commands except `saved` and `forget` first resolve the target Wi-Fi interface via `resolve_wifi_interface()`:

1. Lists Wi-Fi interfaces from `/sys/class/net` (interfaces with a `wireless` subdirectory).
2. Loads `settings.toml`. If a saved `wifi_interface` exists and is still present, uses it.
3. If the saved interface is missing, prints a warning to stderr and selects a new interface (auto-selecting when only one exists, or prompting when multiple exist), then saves it to `settings.toml`.

| Subcommand | Alias | Arguments | Description |
| --- | --- | --- | --- |
| `avnm wifi scan` | None | None | Runs `nmcli -t -f SSID,SIGNAL,SECURITY dev wifi list ifname <iface> --rescan yes` and prints SSID, signal percentage, and security mode. Hidden networks (empty SSID) are skipped. |
| `avnm wifi connect [SSID]` | None | Optional `SSID` | When `SSID` is provided, checks saved NetworkManager profiles first; if matched, tries `nmcli connection up`. On failure or if not saved, prompts for a password without echoing and runs `nmcli dev wifi connect`. When `SSID` is omitted, opens the live Wi-Fi picker TUI. |
| `avnm wifi interactive` | `scan-connect` | None | Opens the standalone live-refreshing Wi-Fi picker TUI (`pick_wifi_live`). Selecting a network exits the TUI and connects using the same flow as `avnm wifi connect <SSID>`. |
| `avnm wifi disconnect` | None | None | Runs `nmcli dev disconnect <iface>` on the resolved Wi-Fi interface. |
| `avnm wifi saved` | None | None | Lists saved NetworkManager connection profiles whose type is `802-11-wireless`. |
| `avnm wifi forget <SSID>` | None | Required `SSID` | Deletes the named NetworkManager connection profile using `nmcli connection delete <SSID>`. |

Usage examples:

```bash
avnm wifi scan
avnm wifi connect "HomeWiFi"
avnm wifi connect
avnm wifi interactive
avnm wifi scan-connect
avnm wifi disconnect
avnm wifi saved
avnm wifi forget "HomeWiFi"
```

### Hotspot Commands (`avnm hotspot`)

Hotspot management wraps NetworkManager's `nmcli` hotspot support.

| Subcommand | Arguments / Flags | Default | Description |
| --- | --- | --- | --- |
| `avnm hotspot start` | `--ssid <SSID>` | `Linux-Hotspot` | Starts a hotspot on the resolved Wi-Fi interface via `nmcli dev wifi hotspot`. |
| `avnm hotspot start` | `--password <PASSWORD>` | `None` (prompts interactively) | Hotspot password. Must be at least 8 bytes (`pw.len() < 8` aborts with an error message). |
| `avnm hotspot stop` | None | N/A | Deactivates the NetworkManager connection named `Hotspot` (`nmcli connection down Hotspot`). |
| `avnm hotspot status` | None | N/A | Checks active NetworkManager connections for one named `Hotspot` and prints the active device name if running. |

Usage examples:

```bash
avnm hotspot start
avnm hotspot start --ssid "MyHotspot" --password "secretpass"
avnm hotspot status
avnm hotspot stop
```

Limitations in the current implementation:

- `stop` and `status` look only for the hardcoded NetworkManager connection name `Hotspot`.
- Simultaneous Wi-Fi + Hotspot (AP + STA) orchestration is not yet implemented. `avnm doctor` only checks whether the wireless adapter advertises `managed` and `AP` combinations in `iw phy`.

### Usage Commands (`avnm usage`)

Flags are evaluated in the following precedence order in `handle_usage` (`src/cli/commands.rs`):

1. `--uninstall-service`
2. `--daemon`
3. `--install-service`
4. `--month`
5. `--today`
6. Default (no flags): launches the standalone live usage dashboard TUI.

| Flag | Hidden | Description |
| --- | --- | --- |
| `--today` | No | Reads `/sys/class/net` counters, calls `record_and_summarize` (which computes deltas against `usage.toml` and attempts to save), and prints today's total, received, and transmitted bytes. |
| `--month` | No | Opens the standalone horizontal bar chart TUI showing up to the top 12 applications recorded for the current month (`YYYY-MM`). |
| `--install-service` | No | Resolves the Wi-Fi interface, writes `/etc/systemd/system/avnm-usage.service`, reloads systemd, and enables/starts the service. Requires `sudo`. |
| `--uninstall-service` | No | Disables and stops `avnm-usage.service` (ignoring stop/disable errors), removes the unit file if present, and reloads systemd. Requires `sudo`. |
| `--daemon` | Yes | Hidden flag invoked by `avnm-usage.service`. Uses `AVNM_INTERFACE` if set, otherwise calls `resolve_wifi_interface()`, and runs the continuous `nethogs -t -d 5` collector loop. |

Usage examples:

```bash
avnm usage
sudo avnm usage
avnm usage --today
avnm usage --month
sudo avnm usage --install-service
sudo avnm usage --uninstall-service
```

### `avnm doctor`

Runs environment health checks and prints status lines prefixed with `[OK]`, `[WARN]`, `[ERROR]`, `[MISSING]`, or `[INFO]`:

1. Checks simultaneous AP + STA support via `iw phy` (`valid interface combinations:`).
2. Checks `PATH` availability (via `which`) for:
   - `nethogs`
   - `nmcli`
   - `iw`
   - `wpa_supplicant`
   - `hostapd`
   - `dnsmasq`
3. Checks whether `avnm-usage.service` is active via `systemctl is-active --quiet avnm-usage.service`.

```bash
avnm doctor
```

## Incomplete or Unimplemented Items

- **`avnm backend`**: No `backend` subcommand exists in `src/cli/args.rs`.
- **`-v` / `--verbose`**: Parsed globally by `clap` but not yet wired into command handlers in `src/main.rs` or `src/cli/commands.rs`.
- **Simultaneous Wi-Fi + Hotspot (AP + STA)**: Hardware capability detection exists in `avnm doctor`, but automated dual-mode hotspot setup is not yet implemented.
- **`src/backend/linux/iw.rs::scan_wifi`**: Implemented and exported in the library crate, but `avnm wifi scan` currently uses `nm::live_wifi_scan` instead of `iw::scan_wifi`.
