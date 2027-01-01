// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The ratatui widgets and helpers of the AE terminal tools.

pub mod charts;
mod color;
pub mod glyphs;
#[cfg(feature = "images")]
pub mod images;
#[cfg(feature = "crossterm")]
pub mod keys;
#[cfg(feature = "markdown")]
pub mod markdown;
#[cfg(feature = "crossterm")]
pub mod terminal;
pub mod widgets;

pub use color::{PaletteExt, RgbExt};
pub use ratatui;

#[cfg(test)]
mod tests {
    #[test]
    fn ratatui_is_reachable_through_the_tui_module() {
        // Arrange
        let color = crate::tui::ratatui::style::Color::Red;

        // Act
        let is_red = color == ratatui::style::Color::Red;

        // Assert
        assert!(is_red);
    }
}
