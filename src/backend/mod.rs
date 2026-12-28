//! System command execution and platform-specific backend integrations.
//!
//! Exports [`crate::backend::command`] for executing external processes and
//! [`crate::backend::linux`] for Linux-specific networking tool wrappers.

/// Helpers for locating and executing external system commands.
pub mod command;
/// Linux backend wrappers around `iw`, `nmcli`, and `nethogs`.
pub mod linux;
