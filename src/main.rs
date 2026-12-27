//! Binary entry point for the `avnm` CLI application.
//!
//! Parses command-line arguments with `clap` and dispatches either to
//! [`avnm::cli::commands::run`] when a subcommand is given or to
//! [`avnm::cli::commands::handle_dashboard`] to launch the interactive dashboard.

use avnm::cli::{args::Cli};
use clap::Parser;

/// Parses CLI arguments and executes the selected subcommand or default dashboard.
///
/// # Side Effects
///
/// Reads process command-line arguments and executes the corresponding command handler, which may
/// spawn external commands, read or write files, or enter terminal raw mode.
fn main() {
    let cli = Cli::parse();
    match cli.command {
        Some(cmd) => avnm::cli::commands::run(cmd),
        None => avnm::cli::commands::handle_dashboard(),
    }
}