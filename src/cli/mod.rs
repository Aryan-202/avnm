//! Command-line interface layer for `avnm`.
//!
//! Exports [`crate::cli::args`], [`crate::cli::commands`], [`crate::cli::interactive`], and
//! [`crate::cli::output`].

/// `clap` CLI parser definitions and subcommand enums.
pub mod args;
/// Subcommand execution handlers and default dashboard entry point.
pub mod commands;
/// Terminal prompts for interface selection, Wi-Fi passwords, and network picking.
pub mod interactive;
/// Formatting helpers for byte counts and IP address lists.
pub mod output;
