//! Linux-specific backend modules wrapping external networking utilities.
//!
//! Exports [`crate::backend::linux::iw`], [`crate::backend::linux::nm`], and
//! [`crate::backend::linux::nethogs`].

/// Wrapper around the `iw` wireless configuration utility.
pub mod iw;
/// Streaming wrapper around `nethogs` for per-process bandwidth usage.
pub mod nethogs;
/// Wrapper around NetworkManager's `nmcli` command-line client.
pub mod nm;
