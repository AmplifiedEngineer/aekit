// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! A list of steps with the state of each.

use ratatui::style::{Modifier, Style};
use ratatui::text::Line;

use super::panel::fg;
use crate::text::printable;
use crate::theme::Palette;
use crate::tui::glyphs::Glyphs;

/// How far a step has got.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Not started.
    Pending,
    /// Being worked on.
    Active,
    /// Finished.
    Done,
}

impl Step {
    const fn mark(self, glyphs: Glyphs) -> &'static str {
        match (glyphs, self) {
            (Glyphs::Off, Self::Pending) => "[ ]",
            (Glyphs::Off, Self::Active) => "[>]",
            (Glyphs::Off, Self::Done) => "[x]",
            (_, Self::Pending) => "\u{25cb}",
            (_, Self::Active) => "\u{25cf}",
            (_, Self::Done) => "\u{2713}",
        }
    }

    fn style(self, pal: &Palette) -> Style {
        match self {
            Self::Pending => Style::default(),
            Self::Active => fg(pal, pal.hi).add_modifier(Modifier::BOLD),
            Self::Done => fg(pal, pal.inactive).add_modifier(Modifier::CROSSED_OUT),
        }
    }
}

/// One line for each of the first `max` items, and one that counts the rest.
pub fn checklist(
    items: &[(Step, &str)],
    max: usize,
    glyphs: Glyphs,
    pal: &Palette,
) -> Vec<Line<'static>> {
    let mut lines: Vec<Line> = items
        .iter()
        .take(max)
        .map(|(step, text)| {
            let mark = step.mark(glyphs);
            Line::styled(format!("{mark} {}", printable(text)), step.style(pal))
        })
        .collect();
    let rest = items.len().saturating_sub(max);
    if rest > 0 {
        lines.push(Line::styled(
            format!("... and {rest} more"),
            fg(pal, pal.inactive),
        ));
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ColorDepth, Theme};

    const ITEMS: [(Step, &str); 3] = [
        (Step::Done, "one"),
        (Step::Active, "two\n\u{1b}"),
        (Step::Pending, "three"),
    ];

    fn texts(max: usize, glyphs: Glyphs) -> Vec<String> {
        let pal = Theme::Standard.palette(ColorDepth::True);
        let lines = checklist(&ITEMS, max, glyphs, &pal);
        lines.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn each_state_has_its_mark_with_and_without_glyphs() {
        // Act / Assert
        let want = ["\u{2713} one", "\u{25cf} two", "\u{25cb} three"];
        assert_eq!(texts(3, Glyphs::Narrow), want);
        assert_eq!(texts(3, Glyphs::Off), ["[x] one", "[>] two", "[ ] three"]);
    }

    #[test]
    fn the_items_over_the_most_are_counted() {
        // Act / Assert
        assert_eq!(texts(1, Glyphs::Off), ["[x] one", "... and 2 more"]);
        assert_eq!(texts(0, Glyphs::Off), ["... and 3 more"]);
    }
}
