// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The look of each kind of piece.

use ratatui::style::{Modifier, Style};

use crate::highlight::Kind;
use crate::theme::Palette;
use crate::tui::PaletteExt;

/// How a piece of a message is drawn. The text keeps the colour of the window.
pub fn style(kind: Kind, pal: &Palette) -> Style {
    let plain = Style::default();
    let ink = |i| plain.fg(pal.color(i));
    let bold = Modifier::BOLD;
    match kind {
        Kind::Text => plain,
        Kind::Strong => plain.add_modifier(bold),
        Kind::Emphasis => plain.add_modifier(Modifier::ITALIC),
        Kind::Struck => plain.add_modifier(Modifier::CROSSED_OUT),
        Kind::Heading => ink(pal.title).add_modifier(bold | Modifier::UNDERLINED),
        Kind::Code => ink(pal.hi),
        Kind::Keyword => ink(pal.hi).add_modifier(bold),
        Kind::Str | Kind::Added => ink(pal.live),
        Kind::Number => ink(pal.warn),
        Kind::Removed => ink(pal.error),
        Kind::Quiet | Kind::Comment => ink(pal.inactive),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ColorDepth, Theme};
    use crate::tui::PaletteExt;
    use ratatui::style::{Modifier, Style};

    #[test]
    fn given_each_kind_when_styled_then_it_gets_its_colour_and_modifiers() {
        // Arrange
        let pal = Theme::Standard.palette(ColorDepth::True);
        let ink = |i| Style::default().fg(pal.color(i));
        let bold = Modifier::BOLD;
        let cases = [
            (Kind::Text, Style::default()),
            (Kind::Strong, Style::default().add_modifier(bold)),
            (
                Kind::Emphasis,
                Style::default().add_modifier(Modifier::ITALIC),
            ),
            (
                Kind::Struck,
                Style::default().add_modifier(Modifier::CROSSED_OUT),
            ),
            (
                Kind::Heading,
                ink(pal.title).add_modifier(bold | Modifier::UNDERLINED),
            ),
            (Kind::Code, ink(pal.hi)),
            (Kind::Keyword, ink(pal.hi).add_modifier(bold)),
            (Kind::Str, ink(pal.live)),
            (Kind::Added, ink(pal.live)),
            (Kind::Number, ink(pal.warn)),
            (Kind::Removed, ink(pal.error)),
            (Kind::Quiet, ink(pal.inactive)),
            (Kind::Comment, ink(pal.inactive)),
        ];

        for (kind, expected) in cases {
            // Act
            let style = style(kind, &pal);

            // Assert
            assert_eq!(style, expected, "{kind:?}");
        }
    }
}
