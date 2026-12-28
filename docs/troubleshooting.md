# Troubleshooting

Common issues encountered when running `avnm`, grounded in the current behavior of the codebase.

## `nethogs` Missing or Empty Per-App Traffic Table

**Symptoms**

- `avnm doctor` reports `[MISSING] nethogs`.
- The `Live Usage` tab or `avnm usage` displays `nethogs not installed (sudo apt install nethogs)` or `No active per-app traffic (tip: run with sudo for per-app data)`.

**Cause**

- `avnm` checks for `nethogs` on `PATH` using `which nethogs`. If absent, no background per-app stream is started.
- When `nethogs` is installed but `avnm` is run without root privileges, `nethogs` fails to capture socket traffic and exits immediately. Because `avnm` discards `nethogs` stderr (`Stdio::null()`), no error banner is printed.

**Resolution**

- Install `nethogs` via your distribution's package manager (for example, `sudo apt install nethogs`).
- Run `sudo avnm` or `sudo avnm usage` for live per-application traffic.
- Note that total download/upload sparklines and speeds come from `/sys/class/net` and work without `nethogs` or `sudo`.

## `nmcli` or `iw` Missing or Failing in `avnm doctor`

**Symptoms**

- `avnm doctor` prints `[MISSING] nmcli` or `[MISSING] iw`, or `[ERROR] Failed to check AP + STA support: ...`.
- `avnm wifi ...` and `avnm hotspot ...` commands fail to spawn or return non-zero exit errors.

**Cause**

- `avnm` shells out directly to `nmcli` for Wi-Fi scanning, connecting, disconnecting, saved profiles, and hotspots, and to `iw` for AP + STA detection.
- `avnm doctor` also checks `wpa_supplicant`, `hostapd`, and `dnsmasq`, though those three tools are not yet invoked directly by `avnm`.

**Resolution**

- Install NetworkManager (`nmcli`) and `iw` through your distribution's package manager, and ensure the NetworkManager service is running if using `nmcli`.
- Run `avnm doctor` again to verify `[OK]` statuses.

## Saved Wi-Fi Interface No Longer Found

**Symptoms**

- `avnm` prints `Saved interface '<name>' not found. Please pick another one.` on stderr.

**Cause**

- The interface name saved as `wifi_interface` in `$XDG_CONFIG_HOME/avnm/settings.toml` (or `~/.config/avnm/settings.toml`) does not match any current Wi-Fi interface under `/sys/class/net` (for example, after removing a USB Wi-Fi adapter or changing predictable interface naming).

**Resolution**

- Follow the prompt (if multiple Wi-Fi interfaces exist) or let `avnm` auto-select (if only one exists); it automatically overwrites `settings.toml` with the new choice.
- You can also run `avnm device list` to inspect interfaces and update the saved default, or edit/delete `settings.toml` manually.
- If `No wifi interface found` is printed, confirm your adapter exposes a `wireless` directory under `/sys/class/net/<iface>/`.

## Hotspot Password Too Short or AP + STA Not Supported

**Symptoms**

- `avnm hotspot start` prints `Hotspot password must be at least 8 characters.` and exits.
- `avnm doctor` prints `[WARN] AP + STA not supported on this adapter`.
- Starting a hotspot disconnects your existing Wi-Fi connection or fails via `nmcli`.

**Cause**

- `handle_hotspot_start()` rejects passwords shorter than 8 bytes (`pw.len() < 8`).
- Many wireless chipsets and drivers do not advertise simultaneous `managed` and `AP` modes in `iw phy` under `valid interface combinations:`.
- `avnm` does not currently orchestrate virtual AP+STA interfaces automatically; it delegates directly to `nmcli dev wifi hotspot`.
- `avnm hotspot stop` and `avnm hotspot status` target only the hardcoded NetworkManager connection name `Hotspot`.

**Resolution**

- Provide a password with at least 8 characters via `--password` or at the interactive prompt.
- Run `avnm doctor` to check whether your adapter reports AP + STA support.
- If a hotspot created under a different profile name is stuck, inspect and deactivate it directly with `nmcli connection show --active` and `nmcli connection down <name>`.

## `avnm-usage.service` Not Active or Permission Errors on `/var/lib/avnm/usage.toml`

**Symptoms**

- `avnm doctor` reports `[INFO] avnm-usage.service is not active (run: sudo avnm usage --install-service)`.
- The Monthly Usage tab shows no data yet.
- `avnm usage --today` prints `Warning: could not save usage history: Permission denied`.
- `avnm usage --install-service` or `--uninstall-service` prints `Failed to install service (try running with sudo): ...`.

**Cause**

- Installing/removing `/etc/systemd/system/avnm-usage.service` and calling `systemctl` require root privileges.
- Writing `/var/lib/avnm/usage.toml` requires write permission to `/var/lib/avnm/`. Normal users can read the file once created by the root daemon, but `avnm usage --today` also attempts to write updated snapshots and daily totals.

**Resolution**

- Install and start the collector service with `sudo avnm usage --install-service`.
- Note that the empty-state notice inside the standalone `avnm usage --month` TUI currently displays an outdated command (`sudo avnm usage-daemon`). Use `sudo avnm usage --install-service` instead.
- Inspect service logs and status with `systemctl status avnm-usage.service` and `journalctl -u avnm-usage.service`.
- Remember the daemon flushes `usage.toml` every 6 `Refreshing:` ticks (~30 seconds) and on `SIGINT`/`SIGTERM`, so wait roughly 30 seconds after starting before expecting monthly app entries to appear.
- If `/var/lib/avnm/usage.toml` fails to write during `avnm usage --today`, run `sudo avnm usage --today` to persist the daily snapshot.

## Terminal Display Issues After an Abrupt Exit

**Symptoms**

- After killing `avnm` with `SIGKILL` (`kill -9`) or hitting an unexpected panic inside a TUI, your terminal stops echoing typed characters, wraps lines strangely, or stays in the alternate screen buffer.

**Cause**

- All TUIs enable raw mode and enter the alternate screen via `crossterm`. Restoration happens at the end of each TUI function after the event loop exits; an abrupt termination bypasses cleanup.

**Resolution**

Run `reset` (or `stty sane`) in the affected terminal:

```bash
reset
```
