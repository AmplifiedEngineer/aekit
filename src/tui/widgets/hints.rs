// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The keys of a screen and what they do, on one line.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::panel::dim;
use crate::theme::{Ink, Palette};
use crate::tui::PaletteExt;

/// Keys and what they do, on one line: each key bold in the ink, its text
/// dim, three blanks between the pairs.
#[derive(Debug, Clone, Copy)]
pub struct KeyHints<'a> {
    keys: &'a [(&'a str, &'a str)],
    ink: Option<Ink>,
}

impl<'a> KeyHints<'a> {
    /// Hints for each key with what it does.
    pub const fn new(keys: &'a [(&'a str, &'a str)]) -> Self {
        Self { keys, ink: None }
    }

    /// The color of the keys. Without it they wear the accent.
    #[must_use]
    pub const fn ink(mut self, ink: Ink) -> Self {
        self.ink = Some(ink);
        self
    }

    /// The hints as one line.
    pub fn line(&self, pal: &Palette) -> Line<'static> {
        let ink = self.ink.unwrap_or(pal.hi);
        let key = Style::default()
            .fg(pal.color(ink))
            .add_modifier(Modifier::BOLD);
        let mut spans = Vec::new();
        for (name, text) in self.keys {
            if !spans.is_empty() {
                spans.push(Span::raw("   "));
            }
            spans.push(Span::styled((*name).to_string(), key));
            spans.extend(dim(pal, format!(" {text}")));
        }
        Line::from(spans)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ColorDepth, Theme};
    use crate::tui::PaletteExt;
    use ratatui::style::{Modifier, Style};
    use ratatui::text::Span;

    #[test]
    fn given_two_keys_when_building_the_line_then_each_key_is_bold_and_its_text_dim() {
        // Arrange
        let pal = Theme::Standard.palette(ColorDepth::True);
        let hints = KeyHints::new(&[("Esc", "close"), ("Enter", "ok")]).ink(pal.error);

        // Act
        let line = hints.line(&pal);

        // Assert
        let key = Style::default()
            .fg(pal.color(pal.error))
            .add_modifier(Modifier::BOLD);
        let text = Style::default().fg(pal.color(pal.inactive));
        assert_eq!(
            line.spans,
            vec![
                Span::styled("Esc", key),
                Span::styled(" close", text),
                Span::raw("   "),
                Span::styled("Enter", key),
                Span::styled(" ok", text),
            ]
        );
    }

    #[test]
    fn given_no_ink_when_building_the_line_then_the_keys_wear_the_accent() {
        // Arrange
        let pal = Theme::Standard.palette(ColorDepth::True);

        // Act
        let line = KeyHints::new(&[("q", "quit")]).line(&pal);

        // Assert
        assert_eq!(line.spans[0].style.fg, Some(pal.color(pal.hi)));
    }

    #[test]
    fn given_no_keys_when_building_the_line_then_it_is_empty() {
        // Arrange
        let pal = Theme::Standard.palette(ColorDepth::True);

        // Act
        let line = KeyHints::new(&[]).line(&pal);

        // Assert
        assert!(line.spans.is_empty());
    }
}
