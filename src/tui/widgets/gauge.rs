// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! One figure with its name, a thick bar that shows its share of a whole, and
//! a note under the bar.

use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};

use super::panel::fg;
use crate::theme::{Ink, Palette};

const BAR: &str = "\u{2584}";
/// The empty part without color, where the two parts need their own glyphs.
const BAR_THIN: &str = "\u{2581}";
const ASCII_BAR: &str = "#";
const ASCII_EMPTY: &str = "-";
/// What ends a text that was cut.
const CUT: char = '~';
/// The percent scale the usage inks are looked up on.
const PERCENT: f64 = 100.0;

/// How the bar of a [`Gauge`] is colored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum GaugeFill {
    /// Each cell wears the usage ink of its place, for a share that is worse
    /// the larger it is.
    ByLevel,
    /// The color runs from the first ink at the left end of the bar to the
    /// second at the right end.
    Fade(Ink, Ink),
}

/// A gauge of three lines: the name with the figure, the bar, and the note.
#[derive(Debug, Clone)]
pub struct Gauge {
    name: String,
    figure: String,
    note: String,
    share: f64,
    fill: GaugeFill,
    ascii: bool,
}

impl Gauge {
    /// The lines a gauge takes.
    pub const ROWS: u16 = 3;

    /// A gauge filled to `share`, from 0 to 1. `figure` is the share or the
    /// amount as text.
    pub fn new(name: impl Into<String>, figure: impl Into<String>, share: f64) -> Self {
        Self {
            name: name.into(),
            figure: figure.into(),
            note: String::new(),
            share,
            fill: GaugeFill::ByLevel,
            ascii: false,
        }
    }

    /// The text under the bar.
    #[must_use]
    pub fn note(mut self, note: impl Into<String>) -> Self {
        self.note = note.into();
        self
    }

    #[must_use]
    pub const fn fill(mut self, fill: GaugeFill) -> Self {
        self.fill = fill;
        self
    }

    /// Draws the bar without block glyphs, for a terminal that cannot show
    /// them.
    #[must_use]
    pub const fn ascii(mut self, ascii: bool) -> Self {
        self.ascii = ascii;
        self
    }

    /// The gauge in `width` columns. A share above zero shows at least one
    /// cell, and the figure wins the room over the name.
    pub fn lines(&self, width: usize, pal: &Palette) -> Vec<Line<'static>> {
        let figure = cut(&self.figure, width);
        let taken = figure.chars().count();
        let name = cut(&self.name, width.saturating_sub(taken + 1));
        let gap = width.saturating_sub(name.chars().count() + taken);
        vec![
            Line::from(vec![
                Span::raw(format!("{name}{}", " ".repeat(gap))),
                Span::styled(figure, Style::default().add_modifier(Modifier::BOLD)),
            ]),
            self.bar(width, pal),
            Line::from(Span::styled(cut(&self.note, width), fg(pal, pal.inactive))),
        ]
    }

    fn bar(&self, width: usize, pal: &Palette) -> Line<'static> {
        // A NaN share clamps to NaN, which casts to no cells.
        let cells = (self.share.clamp(0.0, 1.0) * width as f64).round() as usize;
        let on = cells.max(usize::from(self.share > 0.0)).min(width);
        let last = width.saturating_sub(1).max(1) as f64;
        let (full, empty) = match (self.ascii, pal.mono) {
            (true, _) => (ASCII_BAR, ASCII_EMPTY),
            (_, true) => (BAR, BAR_THIN),
            _ => (BAR, BAR),
        };
        let mut spans: Vec<Span> = (0..on)
            .map(|cell| Span::styled(full, fg(pal, self.ink(cell as f64 / last, pal))))
            .collect();
        spans.push(Span::styled(empty.repeat(width - on), fg(pal, pal.track)));
        Line::from(spans)
    }

    /// The ink at `t` of the width of the bar, from 0 to 1.
    fn ink(&self, t: f64, pal: &Palette) -> Ink {
        match self.fill {
            GaugeFill::ByLevel => pal.usage_ink(t * PERCENT),
            GaugeFill::Fade(from, to) => from.blend(to, t),
        }
    }
}

fn cut(text: &str, width: usize) -> String {
    if text.chars().count() <= width {
        return text.to_string();
    }
    let mut out: String = text.chars().take(width.saturating_sub(1)).collect();
    if width > 0 {
        out.push(CUT);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ColorDepth, Rgb, Theme};
    use crate::tui::PaletteExt;

    fn text(gauge: &Gauge, width: usize, theme: Theme) -> Vec<String> {
        let pal = theme.palette(ColorDepth::True);
        gauge
            .lines(width, &pal)
            .iter()
            .map(Line::to_string)
            .collect()
    }

    #[test]
    fn given_a_gauge_when_drawn_then_name_and_figure_stand_over_the_bar_and_the_note() {
        // Arrange
        let gauge = Gauge::new("Cache hit", "50%", 0.5).note("of the tokens");

        // Act
        let mono = text(&gauge, 20, Theme::Mono);
        let ascii = text(&gauge.ascii(true), 20, Theme::Mono);

        // Assert
        assert_eq!(mono.len(), usize::from(Gauge::ROWS));
        assert_eq!(mono[0], "Cache hit        50%");
        assert_eq!(mono[1], "▄▄▄▄▄▄▄▄▄▄▁▁▁▁▁▁▁▁▁▁");
        assert_eq!(mono[2], "of the tokens");
        assert_eq!(ascii[1], "##########----------");
    }

    #[test]
    fn given_any_share_when_drawn_then_the_bar_stays_in_its_room() {
        for (share, cells) in [
            (0.0, 0),
            (-1.0, 0),
            (f64::NAN, 0),
            (0.001, 1),
            (1.0, 10),
            (7.0, 10),
        ] {
            // Act
            let bar = &text(&Gauge::new("a", "b", share), 10, Theme::Mono)[1];

            // Assert
            assert_eq!(bar.matches(BAR).count(), cells, "share {share}");
            assert_eq!(bar.chars().count(), 10, "share {share}");
        }
    }

    #[test]
    fn given_too_little_room_when_drawn_then_the_figure_wins_over_the_name() {
        // Arrange
        let gauge = Gauge::new("Tools that worked", "98%", 0.98).note("31 of 1642 failed");

        for width in 0..24 {
            // Act
            let lines = text(&gauge, width, Theme::Standard);

            // Assert
            assert!(
                lines.iter().all(|l| l.chars().count() <= width),
                "{width}: {lines:?}"
            );
            assert_eq!(lines[0].ends_with("98%"), width >= 3, "{width}");
        }
        assert_eq!(text(&gauge, 12, Theme::Standard)[0], "Tools t~ 98%");
    }

    #[test]
    fn given_a_fill_when_drawn_then_the_cells_wear_its_colors() {
        // Arrange
        let pal = Theme::Standard.palette(ColorDepth::True);
        let (from, to) = (Ink::Rgb(Rgb(0, 0, 0)), Ink::Rgb(Rgb(200, 100, 0)));
        let ends = |fill| {
            let bar = Gauge::new("a", "b", 1.0)
                .fill(fill)
                .lines(11, &pal)
                .remove(1);
            (bar.spans[0].style.fg, bar.spans[10].style.fg)
        };

        // Act
        let (fade, level) = (ends(GaugeFill::Fade(from, to)), ends(GaugeFill::ByLevel));

        // Assert
        assert_eq!(fade, (Some(pal.color(from)), Some(pal.color(to))));
        let usage = |pct| Some(pal.color(pal.usage_ink(pct)));
        assert_eq!(level, (usage(0.0), usage(100.0)));
    }
}
