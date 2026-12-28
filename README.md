# avnm

This is **avnm**, which stands for **Aryan Vishwakarma Network Manager**. Yeah, I name all my crates after myself just like I did with [`avdoc`](https://crates.io/crates/avdoc). Deal with it.

> **Status:** Early WIP. If it breaks your Wi-Fi, figure it out.

---

## Why the hell did I build this?

1. **Other Linux network managers suck to use.** Stuff like `nm` or `nmtui` is way harder than it needs to be, and nobody wants to Google a manual every single time on another device 'cause there's no Wi-Fi connected on the broken one lmao... they just want to connect to Wi-Fi.
2. **Commands that don't require a PhD.** Everything will be dead simple and actually learnable.
3. **Interactive TUI.** Bare `avnm` launches a four-tab dashboard for status, live Wi-Fi picking, live usage sparklines, and monthly per-app data usage.
4. **Fuck you, Windows users.** This is Linux-only. Cry about it.
5. **Wi-Fi + Hotspot at the same time.** The toughest part on Linux is turning both on simultaneously because all the radio channels end up in use. I'll try my worst to fix it... if I can't, deal with it, I don't care.

---

## What else?

This is a personal project I'm working on, hoping everyone tries it on their distro. It makes life easier so beginners actually stick with Linux instead of rage-quitting back to Windows.

Oh, and it'll also keep track of your data usage so you can finally see how much of your data you're investing in what applications... in other words, iykyk.

lmao ded xd

---

## Requirements

- **Linux** (if you missed point #4, scroll back up and read it again)
- Rust & Cargo (to build/install)
- Runtime tools: `nmcli`, `iw`, and optionally `nethogs` (for per-app tracking) and `systemctl` (for the background usage daemon)

See [docs/installation.md](docs/installation.md) for the full dependency and permission breakdown.

## Installation

```bash
cargo install avnm
```

Or build it yourself from [GitHub](https://github.com/Aryan-202/avnm):

```bash
git clone https://github.com/Aryan-202/avnm.git
cd avnm
cargo build --release
```

## Usage

```bash
# Launch the tabbed interactive TUI dashboard
avnm
sudo avnm                      # With live per-app traffic from nethogs

# Network status, devices, and health checks
avnm status
avnm device list
avnm doctor

# Wi-Fi management
avnm wifi scan
avnm wifi connect "HomeWiFi"
avnm wifi interactive          # Alias: avnm wifi scan-connect
avnm wifi disconnect
avnm wifi saved
avnm wifi forget "HomeWiFi"

# Hotspot management (AP + STA orchestration is still WIP)
avnm hotspot start --ssid "MyHotspot" --password "secretpass"
avnm hotspot status
avnm hotspot stop

# Data usage tracking
avnm usage                     # Standalone live sparklines and per-app table
avnm usage --today
avnm usage --month
sudo avnm usage --install-service
sudo avnm usage --uninstall-service
```

See [docs/commands.md](docs/commands.md) for the full CLI reference and [docs/tui.md](docs/tui.md) for key bindings.

---

## Documentation and Governance

- [docs/README.md](docs/README.md) — Documentation index
- [CONTRIBUTING.md](CONTRIBUTING.md) — Local setup, PR workflow, and code quality checks
- [CODE_OF_CONDUCT.md](CODE_OF_CONDUCT.md) — Community standards and reporting
- [SECURITY.md](SECURITY.md) — Supported versions and vulnerability reporting
- [CHANGELOG.md](CHANGELOG.md) — Release history and verified changes

## Contributions

As always, you are **not** welcome to contribute unless your idea is really good. You can always fix the issues created in this project though if I'm in the mood to accept it, I will. If I see your face or username and I don't like it, I won't. See [CONTRIBUTING.md](CONTRIBUTING.md) if you still want to send a PR.

---

## License

MIT — see [LICENSE](LICENSE).
