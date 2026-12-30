//! Terminal user interfaces built with `ratatui` and `crossterm`.
//!
//! Exports [`crate::tui::theme`], [`crate::tui::widgets`], [`crate::tui::wifi_picker`],
//! [`crate::tui::usage_dashboard`], [`crate::tui::monthly_usage`], and
//! [`crate::tui::dashboard`].

/// Tabbed main dashboard combining status, Wi-Fi, live usage, and monthly usage views.
pub mod dashboard;
/// Horizontal bar chart TUI displaying monthly per-application data usage.
pub mod monthly_usage;
/// Shared `btop`-inspired dark color palette and styling helpers.
pub mod theme;
/// Live download/upload Braille graphs and per-application bandwidth table TUI.
pub mod usage_dashboard;
/// Reusable `btop`-style widgets, terminal guard, and pure formatting helpers.
pub mod widgets;
/// Interactive live Wi-Fi network scanner and selector TUI.
pub mod wifi_picker;
