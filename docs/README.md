# avnm Documentation

This directory contains technical documentation for `avnm` (Aryan Vishwakarma Network Manager), a Linux-only CLI and TUI network management tool written in Rust.

## Guides and Reference

| File | Description |
| --- | --- |
| [installation.md](installation.md) | Supported operating systems, build and runtime dependencies, installation steps, and privilege requirements. |
| [commands.md](commands.md) | Complete CLI reference covering global flags, every subcommand, aliases, defaults, and unimplemented items. |
| [tui.md](tui.md) | Overview of the tabbed dashboard and standalone TUI views, including key bindings and refresh behavior. |
| [architecture.md](architecture.md) | Module layout, responsibilities, exported items, parsing separation, and system data sources. |
| [storage-and-daemon.md](storage-and-daemon.md) | File locations and schemas for `settings.toml` and `usage.toml`, delta math, and the `avnm-usage.service` daemon. |
| [testing.md](testing.md) | Integration test layout, hardware-free test design, and formatting, linting, and build commands. |
| [troubleshooting.md](troubleshooting.md) | Common runtime, permission, hotspot, systemd service, and terminal recovery issues. |

## Project Governance and Root Documents

| File | Description |
| --- | --- |
| [../README.md](../README.md) | Project overview, motivation, quick installation, and basic usage examples. |
| [../CONTRIBUTING.md](../CONTRIBUTING.md) | Local development workflow, pull request process, and code quality standards. |
| [../CODE_OF_CONDUCT.md](../CODE_OF_CONDUCT.md) | Community behavior expectations, reporting process, and enforcement contact. |
| [../SECURITY.md](../SECURITY.md) | Supported versions, private vulnerability reporting instructions, and security considerations. |
| [../CHANGELOG.md](../CHANGELOG.md) | Chronological summary of verified features, fixes, and test additions in the repository. |
| [../LICENSE](../LICENSE) | MIT License text for the repository. |
