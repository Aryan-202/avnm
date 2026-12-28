# Security Policy

## Supported Versions

Versions currently supported with security updates (matching `Cargo.toml`):

| Version | Supported |
| --- | --- |
| `0.1.1` | Yes |
| `< 0.1.1` | No |

## Reporting a Vulnerability

Do **not** open a public GitHub issue for security vulnerabilities.

Instead, report vulnerabilities privately by emailing `aryanvishwakarma275@gmail.com` with the subject line `[avnm security] <short summary>`.

Please include:

- Affected `avnm` version (`avnm --version` or commit hash).
- Linux distribution, kernel version, and versions of relevant tools (`nmcli`, `iw`, `nethogs`, `systemd`).
- Clear reproduction steps or a minimal proof of concept.
- Impact assessment (for example, privilege escalation, command argument injection, or unsafe file writes).

You can expect an acknowledgment as soon as the maintainer reviews the report. Please allow reasonable time for investigation and a fix before publicly disclosing details.

## Security Considerations in `avnm`

Because `avnm` interacts directly with system networking tools, elevated privileges, and shared state files, users and contributors should keep the following areas in mind:

- **External command execution**: `avnm` runs system binaries (`which`, `nmcli`, `iw`, `nethogs`, and `systemctl`) through `std::process::Command` with explicit argument slices rather than a shell interpreter (`sh -c`). Avoid introducing shell string interpolation when adding new wrappers.
- **Passwords on command arguments**: `nm::connect_wifi` and `nm::start_hotspot` pass Wi-Fi/hotspot passwords as command-line arguments to `nmcli`. On multi-user Linux systems, command-line arguments of short-lived processes may be briefly visible to other local users (for example, via `/proc`).
- **Root privileges via `sudo`**: Running `sudo avnm` or `sudo avnm usage` elevates the entire `avnm` process so that `nethogs` can capture socket traffic. Installing or uninstalling `avnm-usage.service` also requires root privileges to write `/etc/systemd/system/avnm-usage.service` and invoke `systemctl`.
- **Systemd unit execution**: `avnm-usage.service` runs `ExecStart=<current_exe> usage --daemon` as root with `Environment=AVNM_INTERFACE=<interface>`. Ensure the installed `avnm` binary is stored in a root-owned or non-world-writable location before installing the service.
- **Shared usage state file**: `/var/lib/avnm/usage.toml` is written by the root collector daemon and read by unprivileged users (and written by `avnm usage --today` when permissions allow). There is currently no file locking between concurrent writers, and TOML parsing errors fall back silently to default empty counters.
