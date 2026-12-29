// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! A horizontal bar that shows how much of a whole is used.

use ratatui::style::Modifier;
use ratatui::text::{Line, Span};

use super::panel::fg;
use crate::theme::{Ink, Palette};
use crate::tui::glyphs::Glyphs;

const SHADE_FULL: &str = "\u{2588}";
const SHADE_LIGHT: &str = "\u{2591}";
const BOX_FULL: &str = "\u{2501}";
const BOX_THIN: &str = "\u{2500}";
const BOX_MARKER: &str = "\u{2503}";
const ASCII_FULL: &str = "#";
const ASCII_EMPTY: &str = "-";
const ASCII_MARKER: &str = "|";
/// The percent scale the level inks are looked up on.
const PERCENT: f64 = 100.0;

/// How the filled cells of a [`Progress`] are colored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum Fill {
    /// Every filled cell wears one ink.
    Solid(Ink),
    /// Each filled cell wears the usage ink of its place on the bar, so the
    /// bar turns from calm to alarming toward its end.
    ByLevel,
}

/// A bar of `width` cells filled to a fraction, with an optional marker for
/// where the fill is expected to be, such as the elapsed share of a period.
#[derive(Debug, Clone, Copy)]
pub struct Progress {
    fraction: f64,
    width: usize,
    marker: Option<f64>,
    fill: Option<Fill>,
    glyphs: Glyphs,
    min_visible: bool,
    shaded: bool,
}

impl Progress {
    /// A bar filled to `fraction`. Values below 0 and NaN draw as 0, values
    /// above 1 as 1.
    pub const fn new(fraction: f64) -> Self {
        Self {
            fraction,
            width: 0,
            marker: None,
            fill: None,
            glyphs: Glyphs::Off,
            min_visible: false,
            shaded: false,
        }
    }

    /// The cells the bar spans. It starts at 0, which draws nothing.
    #[must_use]
    pub const fn width(mut self, width: usize) -> Self {
        self.width = width;
        self
    }

    /// Draws one marker cell at `share` (0 to 1) of the width. It replaces
    /// the cell it lands on.
    #[must_use]
    pub const fn marker(mut self, share: f64) -> Self {
        self.marker = Some(share);
        self
    }

    /// How the filled cells are colored. Without it they wear the accent.
    #[must_use]
    pub const fn fill(mut self, fill: Fill) -> Self {
        self.fill = Some(fill);
        self
    }

    /// Which glyph set to draw with. It starts at plain ASCII.
    #[must_use]
    pub const fn glyphs(mut self, glyphs: Glyphs) -> Self {
        self.glyphs = glyphs;
        self
    }

    /// Fills at least one cell for any fraction above 0, so a small share
    /// does not vanish.
    #[must_use]
    pub const fn min_visible(mut self, min_visible: bool) -> Self {
        self.min_visible = min_visible;
        self
    }

    /// Draws full-block and light-shade cells whatever the glyph mode, for a
    /// bar that reads as text.
    #[must_use]
    pub const fn shaded(mut self, shaded: bool) -> Self {
        self.shaded = shaded;
        self
    }

    /// The bar as one line.
    pub fn line(&self, pal: &Palette) -> Line<'static> {
        let set = self.cells(pal);
        let filled = self.filled().min(self.width);
        let fill = self.fill.unwrap_or(Fill::Solid(pal.hi));
        let track = fg(pal, pal.track);
        if let (None, Fill::Solid(ink)) = (self.marker, fill) {
            return Line::from(vec![
                Span::styled(set.full.repeat(filled), fg(pal, ink)),
                Span::styled(set.empty.repeat(self.width - filled), track),
            ]);
        }
        if self.width == 0 {
            return Line::default();
        }
        let marker = self.marker.map(|share| marker_cell(share, self.width));
        let spans = (0..self.width)
            .map(|i| {
                if Some(i) == marker {
                    Span::styled(set.marker, fg(pal, pal.title).add_modifier(Modifier::BOLD))
                } else if i < filled {
                    let ink = match fill {
                        Fill::Solid(ink) => ink,
                        Fill::ByLevel => pal.usage_ink(i as f64 / self.width as f64 * PERCENT),
                    };
                    Span::styled(set.full, fg(pal, ink))
                } else {
                    Span::styled(set.empty, track)
                }
            })
            .collect::<Vec<_>>();
        Line::from(spans)
    }

    /// How many cells are filled.
    fn filled(&self) -> usize {
        let fraction = unit(self.fraction);
        let filled = ((fraction * self.width as f64).round() as usize).min(self.width);
        if self.min_visible && fraction > 0.0 {
            filled.max(1)
        } else {
            filled
        }
    }

    fn cells(&self, pal: &Palette) -> Cells {
        if self.shaded {
            return Cells {
                full: SHADE_FULL,
                empty: SHADE_LIGHT,
                marker: BOX_MARKER,
            };
        }
        match self.glyphs {
            Glyphs::Off => Cells {
                full: ASCII_FULL,
                empty: ASCII_EMPTY,
                marker: ASCII_MARKER,
            },
            _ => Cells {
                full: BOX_FULL,
                empty: if pal.mono { BOX_THIN } else { BOX_FULL },
                marker: BOX_MARKER,
            },
        }
    }
}

/// The glyphs of one bar.
struct Cells {
    full: &'static str,
    empty: &'static str,
    marker: &'static str,
}

/// `value` held to 0 through 1, with NaN as 0.
fn unit(value: f64) -> f64 {
    if value.is_nan() {
        0.0
    } else {
        value.clamp(0.0, 1.0)
    }
}

/// The cell of a `width` cell bar that `share` falls in.
fn marker_cell(share: f64, width: usize) -> usize {
    ((unit(share) * width as f64) as usize).min(width.saturating_sub(1))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ColorDepth, Palette, Theme};
    use crate::tui::glyphs::Glyphs;
    use crate::tui::PaletteExt;
    use ratatui::style::{Modifier, Style};
    use ratatui::text::{Line, Span};

    const FULL: &str = "\u{2501}";
    const THIN: &str = "\u{2500}";
    const MARK: &str = "\u{2503}";

    fn standard() -> Palette {
        Theme::Standard.palette(ColorDepth::True)
    }

    fn mono() -> Palette {
        Theme::Mono.palette(ColorDepth::True)
    }

    fn fg(pal: &Palette, ink: crate::theme::Ink) -> Style {
        Style::default().fg(pal.color(ink))
    }

    fn text(line: &Line<'_>) -> String {
        line.spans.iter().map(|s| s.content.as_ref()).collect()
    }

    #[test]
    fn given_no_marker_and_solid_fill_when_drawn_then_full_and_light_shade_cells_follow_the_rounded_fraction(
    ) {
        // (fraction, width, want)
        for (fraction, width, want) in [
            (0.5, 4, "\u{2588}\u{2588}\u{2591}\u{2591}"),
            (2.0, 2, "\u{2588}\u{2588}"),
            (-1.0, 2, "\u{2591}\u{2591}"),
        ] {
            // Arrange
            let pal = standard();
            let progress = Progress::new(fraction)
                .width(width)
                .shaded(true)
                .fill(Fill::Solid(pal.hi));

            // Act
            let line = progress.line(&pal);

            // Assert
            assert_eq!(text(&line), want);
        }
    }

    #[test]
    fn given_no_marker_and_solid_fill_when_drawn_then_two_spans_wear_the_ink_and_the_track() {
        // Arrange
        let pal = standard();
        let progress = Progress::new(0.5)
            .width(4)
            .glyphs(Glyphs::Wide)
            .fill(Fill::Solid(pal.hi));

        // Act
        let line = progress.line(&pal);

        // Assert
        assert_eq!(
            line.spans,
            vec![
                Span::styled(FULL.repeat(2), fg(&pal, pal.hi)),
                Span::styled(FULL.repeat(2), fg(&pal, pal.track)),
            ]
        );
    }

    #[test]
    fn given_a_tiny_fraction_and_min_visible_when_drawn_then_one_cell_is_filled_and_mono_uses_the_thin_track(
    ) {
        // (palette is mono, track glyph)
        for (is_mono, track) in [(false, FULL), (true, THIN)] {
            // Arrange
            let pal = if is_mono { mono() } else { standard() };
            let progress = Progress::new(0.01)
                .width(4)
                .glyphs(Glyphs::Wide)
                .min_visible(true)
                .fill(Fill::Solid(pal.hi));

            // Act
            let line = progress.line(&pal);

            // Assert
            assert_eq!(
                line.spans,
                vec![
                    Span::styled(FULL, fg(&pal, pal.hi)),
                    Span::styled(track.repeat(3), fg(&pal, pal.track)),
                ]
            );
        }
    }

    #[test]
    fn given_a_tiny_fraction_without_min_visible_when_drawn_then_no_cell_is_filled() {
        // Arrange
        let pal = mono();
        let progress = Progress::new(0.01)
            .width(4)
            .glyphs(Glyphs::Wide)
            .fill(Fill::Solid(pal.hi));

        // Act
        let line = progress.line(&pal);

        // Assert
        assert_eq!(text(&line), THIN.repeat(4));
    }

    #[test]
    fn given_each_glyph_mode_when_drawn_then_its_filled_and_empty_cells_are_chosen() {
        // (glyph mode, palette is mono, filled, empty, marker)
        for (glyphs, is_mono, filled, empty, marker) in [
            (Glyphs::Off, false, "#", "-", "|"),
            (Glyphs::Off, true, "#", "-", "|"),
            (Glyphs::Narrow, false, FULL, FULL, MARK),
            (Glyphs::Narrow, true, FULL, THIN, MARK),
            (Glyphs::Wide, false, FULL, FULL, MARK),
            (Glyphs::Wide, true, FULL, THIN, MARK),
        ] {
            // Arrange
            let pal = if is_mono { mono() } else { standard() };
            let plain = Progress::new(0.5).width(4).glyphs(glyphs);
            let marked = plain.marker(1.0);

            // Act
            let line = plain.line(&pal);
            let marked_line = marked.line(&pal);

            // Assert
            assert_eq!(
                text(&line),
                format!("{}{}", filled.repeat(2), empty.repeat(2))
            );
            assert_eq!(
                text(&marked_line),
                format!("{}{}{marker}", filled.repeat(2), empty)
            );
        }
    }

    #[test]
    fn given_a_marker_and_per_level_fill_when_drawn_then_one_marker_sits_at_the_elapsed_share_and_each_filled_cell_takes_its_level_ink(
    ) {
        // Arrange
        let pal = standard();
        let progress = Progress::new(0.5)
            .width(10)
            .marker(0.8)
            .glyphs(Glyphs::Wide)
            .fill(Fill::ByLevel);

        // Act
        let line = progress.line(&pal);

        // Assert
        let mut want = Vec::new();
        for i in 0..5 {
            let ink = pal.usage_ink(f64::from(i) / 10.0 * 100.0);
            want.push(Span::styled(FULL, fg(&pal, ink)));
        }
        for _ in 5..8 {
            want.push(Span::styled(FULL, fg(&pal, pal.track)));
        }
        want.push(Span::styled(
            MARK,
            fg(&pal, pal.title).add_modifier(Modifier::BOLD),
        ));
        want.push(Span::styled(FULL, fg(&pal, pal.track)));
        assert_eq!(line.spans, want);
    }

    #[test]
    fn given_a_marker_inside_the_filled_part_when_drawn_then_the_marker_replaces_that_cell() {
        // Arrange
        let pal = mono();
        let progress = Progress::new(0.5)
            .width(10)
            .marker(0.2)
            .glyphs(Glyphs::Off)
            .fill(Fill::ByLevel);

        // Act
        let line = progress.line(&pal);

        // Assert
        assert_eq!(text(&line), "##|##-----");
    }

    #[test]
    fn given_a_marker_share_out_of_range_when_drawn_then_it_sits_in_the_first_or_last_cell() {
        // (share, text)
        for (share, want) in [
            (f64::NAN, "|---"),
            (-2.0, "|---"),
            (1.0, "---|"),
            (9.0, "---|"),
        ] {
            // Arrange
            let pal = standard();
            let progress = Progress::new(0.0)
                .width(4)
                .marker(share)
                .glyphs(Glyphs::Off);

            // Act
            let line = progress.line(&pal);

            // Assert
            assert_eq!(text(&line), want);
        }
    }

    #[test]
    fn given_odd_fractions_when_drawn_then_they_clamp_to_empty_or_full() {
        // (fraction, text)
        for (fraction, want) in [
            (0.0, "----"),
            (1.0, "####"),
            (f64::NAN, "----"),
            (-3.0, "----"),
            (f64::NEG_INFINITY, "----"),
            (7.0, "####"),
            (f64::INFINITY, "####"),
        ] {
            // Arrange
            let pal = standard();
            let progress = Progress::new(fraction).width(4).glyphs(Glyphs::Off);

            // Act
            let line = progress.line(&pal);

            // Assert
            assert_eq!(text(&line), want, "fraction {fraction}");
        }
    }

    #[test]
    fn given_zero_width_and_solid_fill_without_marker_when_drawn_then_two_empty_spans_keep_their_styles(
    ) {
        for min_visible in [false, true] {
            // Arrange
            let pal = standard();
            let progress = Progress::new(0.5)
                .width(0)
                .fill(Fill::Solid(pal.hi))
                .min_visible(min_visible);

            // Act
            let line = progress.line(&pal);

            // Assert
            assert_eq!(
                line.spans,
                vec![
                    Span::styled("", fg(&pal, pal.hi)),
                    Span::styled("", fg(&pal, pal.track)),
                ]
            );
        }
    }

    #[test]
    fn given_zero_width_on_the_per_cell_path_when_drawn_then_the_line_is_empty() {
        // (marker, min_visible)
        for (marker, min_visible) in [(Some(0.5), false), (None, true)] {
            // Arrange
            let pal = standard();
            let mut progress = Progress::new(0.5)
                .width(0)
                .fill(Fill::ByLevel)
                .min_visible(min_visible);
            if let Some(share) = marker {
                progress = progress.marker(share);
            }

            // Act
            let line = progress.line(&pal);

            // Assert
            assert!(line.spans.is_empty());
        }
    }

    #[test]
    fn given_fractions_on_a_rounding_edge_when_drawn_then_they_round_half_up() {
        // (fraction, width, filled cells)
        for (fraction, width, want) in [(0.375, 4, 2), (0.5, 1, 1)] {
            // Arrange
            let pal = standard();
            let progress = Progress::new(fraction).width(width).glyphs(Glyphs::Off);

            // Act
            let line = progress.line(&pal);

            // Assert
            assert_eq!(
                text(&line),
                format!("{}{}", "#".repeat(want), "-".repeat(width - want))
            );
        }
    }

    #[test]
    fn given_a_marker_share_between_cells_when_drawn_then_it_sits_in_the_cell_below() {
        // Arrange
        let pal = standard();
        let progress = Progress::new(0.0)
            .width(10)
            .marker(0.39)
            .glyphs(Glyphs::Off);

        // Act
        let line = progress.line(&pal);

        // Assert
        assert_eq!(text(&line), "---|------");
    }

    #[test]
    fn given_no_fill_when_drawn_then_the_filled_part_wears_the_accent() {
        // Arrange
        let pal = standard();
        let progress = Progress::new(1.0).width(2).glyphs(Glyphs::Wide);

        // Act
        let line = progress.line(&pal);

        // Assert
        assert_eq!(
            line.spans[0],
            Span::styled(FULL.repeat(2), fg(&pal, pal.hi))
        );
    }
}
