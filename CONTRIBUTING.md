# Contributing to avnm

Thank you for your interest in improving `avnm`. Note that `avnm` is a **Linux-only** project focused on simple, direct CLI and TUI network management. Contributions should keep that scope and avoid adding Windows or macOS code paths.

Before submitting a pull request, please note the project's review stance in [README.md](README.md): keep changes focused, well-motivated, and aligned with existing issues or clear bugs.

## Local Development Setup

1. Ensure you are running Linux with Rust and Cargo installed.
2. Fork and clone the repository:

```bash
git clone https://github.com/Aryan-202/avnm.git
cd avnm
```

3. Install optional runtime tools you want to test manually (`nmcli`, `iw`, `nethogs`, and `systemctl`).
4. Confirm the existing build and tests pass:

```bash
cargo test
```

## Branch and Pull Request Workflow

1. Create a descriptive branch from `master` (for example, `feat/hotspot-profile-name` or `fix/usage-delta-reset`).
2. Make focused changes that address a single bug, refactor, or feature.
3. Follow Conventional Commits for commit messages (matching the repository history, such as `feat:`, `fix:`, `refactor:`, `test:`, and `docs:`).
4. Run all quality checks listed below before pushing.
5. Open a pull request describing what changed, why it is needed, and how you tested it (note whether live hardware or `sudo` was used).

## Code Quality Requirements

All changes should pass the following commands from the repository root:

```bash
cargo fmt --check
cargo clippy --all-targets
cargo test
```

Formatting rules are defined in `.rustfmt.toml` (`edition = "2024"`, `style_edition = "2024"`, `max_width = 100`, `tab_spaces = 4`, Unix newlines).

## Adding New Commands, Parsers, and Tests

- **CLI commands**: Define arguments and subcommands in `src/cli/args.rs` using `clap`, then add handler logic in `src/cli/commands.rs`. Do not forget to update [docs/commands.md](docs/commands.md).
- **Pure parser helpers**: When wrapping a new external command or output format, separate the parsing logic into a pure function taking `&str` (like `parse_iw_scan` in `src/backend/linux/iw.rs`) rather than embedding parsing directly inside the subprocess wrapper.
- **Formatting and pure helpers**: Keep stateless formatting and filtering helpers pure (like `format_bytes` and `format_ips` in `src/cli/output.rs`, and `get_ips` in `src/network/ip.rs`).
- **Tests**: Add integration tests under `tests/` that run without root privileges, NetworkManager, `nethogs`, or physical Wi-Fi hardware. Feed static sample strings into pure parsers and use `Cli::try_parse_from` for new CLI subcommands and flags.
- **Documentation**: Keep doc comments accurate on public modules and functions, and update relevant files in `docs/` when user-facing behavior changes.

## Reporting Issues

Open bugs or feature proposals at `https://github.com/Aryan-202/avnm/issues`. For security vulnerabilities, follow [SECURITY.md](SECURITY.md) instead of opening a public issue.
