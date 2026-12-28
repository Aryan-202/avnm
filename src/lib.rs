//! Library crate for `avnm`, a Linux CLI and TUI network management tool.
//!
//! Organizes system command wrappers ([`backend`]), command-line parsing and handlers ([`cli`]),
//! sysfs interface inspection ([`network`]), TOML persistence ([`storage`]), wireless types
//! ([`wifi`]), terminal user interfaces ([`tui`]), and data usage accounting ([`usage`]).

/// External command execution and Linux networking tool wrappers.
pub mod backend;
/// Command-line argument definitions, handlers, prompts, and formatters.
pub mod cli;
/// Network interface discovery and IP address extraction utilities.
pub mod network;
/// Persistent TOML storage for settings and usage history.
pub mod storage;
/// Terminal user interfaces built with `ratatui` and `crossterm`.
pub mod tui;
/// Network data usage aggregation and background collector daemon.
pub mod usage;
/// Wireless access point data types.
pub mod wifi;
