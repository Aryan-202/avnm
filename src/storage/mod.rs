//! Persistent TOML storage for user preferences and network usage history.
//!
//! Exports [`crate::storage::settings`] and [`crate::storage::usage`].

/// Loading and saving user preferences in `settings.toml`.
pub mod settings;
/// Loading and saving cumulative usage counters in `usage.toml`.
pub mod usage;
