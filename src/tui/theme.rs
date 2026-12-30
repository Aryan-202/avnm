//! Shared `btop`-inspired dark color palette and styling helpers for `avnm` TUIs.
//!
//! Exports color constants and reusable `ratatui` [`Style`] and [`Block`] constructors used
//! across the dashboard and standalone TUI views.

use ratatui::{
    style::{Color, Modifier, Style},
    text::Line,
    widgets::{Block, BorderType, Borders},
};

/// Deep charcoal-navy terminal background (`#101218`).
pub const BG: Color = Color::Rgb(16, 18, 24);
/// Elevated surface tint used for headers, footers, and panel accents (`#181c24`).
pub const SURFACE: Color = Color::Rgb(24, 28, 36);
/// Subtle alternating table row tint (`#141820`).
pub const ROW_ALT: Color = Color::Rgb(20, 24, 32);
/// Selection highlight background for interactive rows and active tabs (`#242e40`).
pub const HIGHLIGHT_BG: Color = Color::Rgb(36, 46, 64);

/// Inactive panel border color (`#3a4256`).
pub const BORDER: Color = Color::Rgb(58, 66, 86);
/// Focused panel border color (bright cyan, `#50dcf0`).
pub const BORDER_FOCUSED: Color = Color::Rgb(80, 220, 240);

/// Primary high-contrast foreground text (`#dce1eb`).
pub const TEXT: Color = Color::Rgb(220, 225, 235);
/// Muted secondary foreground text (`#788296`).
pub const TEXT_MUTED: Color = Color::Rgb(120, 130, 150);

/// Emerald green for download/RX rates, good signal strength, and UP badges (`#46d78c`).
pub const RX: Color = Color::Rgb(70, 215, 140);
/// Sky cyan for upload/TX rates and moderate warnings (`#50c3ff`).
pub const TX: Color = Color::Rgb(80, 195, 255);
/// Soft purple accent for highlights, active tabs, and secondary badges (`#b482ff`).
pub const ACCENT: Color = Color::Rgb(180, 130, 255);
/// Coral red for errors, weak signal, open networks, and offline/DOWN badges (`#f55f6e`).
pub const DANGER: Color = Color::Rgb(245, 95, 110);

/// Base panel background and primary text style.
pub fn base_style() -> Style {
    Style::default().fg(TEXT).bg(BG)
}

/// Elevated bar background style (used for headers and footers).
pub fn surface_style() -> Style {
    Style::default().fg(TEXT).bg(SURFACE)
}

/// Primary foreground text style without overriding background.
pub fn text_style() -> Style {
    Style::default().fg(TEXT)
}

/// Bold primary text style.
pub fn text_bold_style() -> Style {
    Style::default().fg(TEXT).add_modifier(Modifier::BOLD)
}

/// Muted secondary text style.
pub fn muted_style() -> Style {
    Style::default().fg(TEXT_MUTED)
}

/// Download / RX / healthy metric style.
pub fn rx_style() -> Style {
    Style::default().fg(RX)
}

/// Bold download / RX style.
pub fn rx_bold_style() -> Style {
    Style::default().fg(RX).add_modifier(Modifier::BOLD)
}

/// Upload / TX / warning metric style.
pub fn tx_style() -> Style {
    Style::default().fg(TX)
}

/// Bold upload / TX style.
pub fn tx_bold_style() -> Style {
    Style::default().fg(TX).add_modifier(Modifier::BOLD)
}

/// Soft purple accent style.
pub fn accent_style() -> Style {
    Style::default().fg(ACCENT)
}

/// Bold soft purple accent style.
pub fn accent_bold_style() -> Style {
    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
}

/// Coral red error / offline / weak-signal style.
pub fn danger_style() -> Style {
    Style::default().fg(DANGER)
}

/// Bold coral red style.
pub fn danger_bold_style() -> Style {
    Style::default().fg(DANGER).add_modifier(Modifier::BOLD)
}

/// Active tab pill style.
pub fn tab_active_style() -> Style {
    Style::default()
        .fg(BG)
        .bg(BORDER_FOCUSED)
        .add_modifier(Modifier::BOLD)
}

/// Inactive tab pill style.
pub fn tab_inactive_style() -> Style {
    Style::default().fg(TEXT_MUTED).bg(SURFACE)
}

/// Highlight style applied to the selected row in interactive lists and tables.
pub fn selected_row_style() -> Style {
    Style::default()
        .fg(TEXT)
        .bg(HIGHLIGHT_BG)
        .add_modifier(Modifier::BOLD)
}

/// Table column header row style.
pub fn table_header_style() -> Style {
    Style::default()
        .fg(ACCENT)
        .bg(SURFACE)
        .add_modifier(Modifier::BOLD)
}

/// Returns the background style for a data row based on its zero-based index.
pub fn zebra_row_style(index: usize) -> Style {
    if index % 2 == 1 {
        Style::default().fg(TEXT).bg(ROW_ALT)
    } else {
        Style::default().fg(TEXT).bg(BG)
    }
}

/// Builds a rounded `btop`-style [`Block`] with a styled [`Line`] title.
///
/// # Arguments
///
/// * `title` - Inline title rendered in the top border.
/// * `focused` - Uses [`BORDER_FOCUSED`] when `true`, otherwise [`BORDER`].
pub fn panel_block<'a>(title: Line<'a>, focused: bool) -> Block<'a> {
    let border_color = if focused { BORDER_FOCUSED } else { BORDER };
    Block::default()
        .title(title)
        .borders(Borders::ALL)
        .border_type(BorderType::Rounded)
        .border_style(Style::default().fg(border_color))
        .style(base_style())
}

/// Builds a rounded `btop`-style [`Block`] from a plain title string.
///
/// # Arguments
///
/// * `title` - Text displayed inside the top border.
/// * `focused` - Uses [`BORDER_FOCUSED`] when `true`, otherwise [`BORDER`].
pub fn titled_block(title: &str, focused: bool) -> Block<'_> {
    let title_color = if focused { BORDER_FOCUSED } else { ACCENT };
    let line = Line::from(ratatui::text::Span::styled(
        format!(" {title} "),
        Style::default()
            .fg(title_color)
            .add_modifier(Modifier::BOLD),
    ));
    panel_block(line, focused)
}
