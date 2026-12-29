// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The frame of a panel: a rounded neutral border, the title at the left of
//! the top edge and quiet notes at its right.

use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, BorderType, Padding};

use crate::theme::{Ink, Palette};
use crate::tui::PaletteExt;

/// Cells of a top edge that hold no text: the two corners and the line beside
/// each of them.
const EDGE_CELLS: usize = 4;
/// The blank cell on each side of a title or a note.
const TEXT_MARGIN: usize = 2;
/// The narrowest panel that keeps a blank column inside its border.
const PADDED_WIDTH: u16 = 40;
const RULE: &str = "\u{2500}";

pub(super) fn fg(pal: &Palette, ink: Ink) -> Style {
    Style::default().fg(pal.color(ink))
}

/// The text of a note, in the secondary color.
pub fn dim(pal: &Palette, text: impl Into<String>) -> Vec<Span<'static>> {
    vec![Span::styled(text.into(), fg(pal, pal.inactive))]
}

/// A bordered block with the title at the left of its top edge.
pub(super) fn boxed(edge: Style, title: &str, name: Style) -> Block<'static> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(edge)
        .title(Line::from(vec![
            Span::styled(RULE, edge),
            Span::styled(format!(" {title} "), name),
        ]))
}

fn width(spans: &[Span]) -> usize {
    spans.iter().map(Span::width).sum::<usize>() + TEXT_MARGIN
}

fn spaced(mut spans: Vec<Span<'static>>) -> Vec<Span<'static>> {
    spans.insert(0, Span::raw(" "));
    spans.push(Span::raw(" "));
    spans
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    Plain,
    Quiet,
    Message(Ink),
}

/// A panel frame. The panel with the focus wears the accent; without color
/// its title is reversed instead. A note that does not fit beside the title
/// and the notes before it is left out.
#[derive(Debug, Clone)]
pub struct Panel {
    title: String,
    notes: Vec<Vec<Span<'static>>>,
    focused: bool,
    look: Look,
}

impl Panel {
    /// A panel titled `title`, without notes, not focused.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            notes: Vec::new(),
            focused: false,
            look: Look::Plain,
        }
    }

    /// A small box whose title is quiet, for a figure that is louder than its
    /// name. It takes no notes and has no focus.
    pub fn quiet(title: impl Into<String>) -> Self {
        Self {
            look: Look::Quiet,
            ..Self::new(title)
        }
    }

    /// The box of a message among the panels, its border and title in `ink`.
    /// It takes no notes and has no focus.
    pub fn message(title: impl Into<String>, ink: Ink) -> Self {
        Self {
            look: Look::Message(ink),
            ..Self::new(title)
        }
    }

    /// Adds a note at the right of the top edge. Notes read left to right in
    /// the order added, and an earlier note wins the room over a later one.
    #[must_use]
    pub fn note(mut self, spans: Vec<Span<'static>>) -> Self {
        self.notes.push(spans);
        self
    }

    /// Whether the panel has the focus.
    #[must_use]
    pub const fn focused(mut self, focused: bool) -> Self {
        self.focused = focused;
        self
    }

    /// The block to render on `area`.
    pub fn block(&self, pal: &Palette, area: Rect) -> Block<'static> {
        let block = match self.look {
            Look::Plain => self.plain(pal, area),
            Look::Quiet => boxed(fg(pal, pal.border), &self.title, fg(pal, pal.inactive))
                .padding(Padding::horizontal(1)),
            Look::Message(ink) => {
                let edge = fg(pal, ink);
                boxed(edge, &self.title, edge.add_modifier(Modifier::BOLD))
                    .padding(Padding::horizontal(1))
            }
        };
        block.style(Style::default().bg(pal.color(pal.panel)))
    }

    fn plain(&self, pal: &Palette, area: Rect) -> Block<'static> {
        let mut name = fg(pal, pal.title).add_modifier(Modifier::BOLD);
        if self.focused && pal.mono {
            name = name.add_modifier(Modifier::REVERSED);
        }
        let edge = fg(pal, if self.focused { pal.hi } else { pal.border });
        let mut block = boxed(edge, &self.title, name).padding(Self::padding(area));
        let mut room = self.note_room(area) + TEXT_MARGIN;
        for note in &self.notes {
            let need = width(note);
            if need > room {
                continue;
            }
            room = room.saturating_sub(need + 1);
            let mut spans = spaced(note.clone());
            spans.push(Span::styled(RULE, edge));
            block = block.title(Line::from(spans).right_aligned());
        }
        block
    }

    /// The cells a note can take beside this title on a box `area` wide.
    pub fn note_room(&self, area: Rect) -> usize {
        usize::from(area.width)
            .saturating_sub(EDGE_CELLS + self.title.chars().count() + 2 * TEXT_MARGIN)
    }

    /// The blank columns inside the border of a panel, none on a narrow one.
    pub const fn padding(area: Rect) -> Padding {
        Padding::horizontal(if area.width >= PADDED_WIDTH { 1 } else { 0 })
    }

    /// A note that starts with the key that acts on it.
    pub fn key_note(pal: &Palette, key: &str, text: &str) -> Line<'static> {
        let accent = fg(pal, pal.hi).add_modifier(Modifier::BOLD);
        let mut spans = vec![Span::raw(" "), Span::styled(key.to_string(), accent)];
        spans.extend(dim(pal, format!(" {text} ")));
        spans.push(Span::styled(RULE, fg(pal, pal.border)));
        Line::from(spans)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ColorDepth, Palette, Theme};
    use crate::tui::PaletteExt;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::style::{Modifier, Style};
    use ratatui::text::Span;
    use ratatui::widgets::{Padding, Widget};

    fn pal() -> Palette {
        Theme::Standard.palette(ColorDepth::True)
    }

    fn draw(block: ratatui::widgets::Block<'static>, area: Rect) -> Buffer {
        let mut buf = Buffer::empty(area);
        block.render(area, &mut buf);
        buf
    }

    fn row(buf: &Buffer, y: u16) -> String {
        (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
    }

    #[test]
    fn given_an_unfocused_panel_with_a_note_when_drawn_then_title_left_note_right() {
        // Arrange
        let pal = pal();
        let area = Rect::new(0, 0, 40, 3);
        let panel = Panel::new("Spend").note(dim(&pal, "last 7 days"));

        // Act
        let buf = draw(panel.block(&pal, area), area);

        // Assert
        assert_eq!(row(&buf, 0), "╭─ Spend ──────────────── last 7 days ─╮");
        assert_eq!(row(&buf, 1), "│                                      │");
        assert_eq!(row(&buf, 2), "╰──────────────────────────────────────╯");
        assert_eq!(buf[(0, 0)].fg, pal.color(pal.border));
        assert_eq!(buf[(3, 0)].fg, pal.color(pal.title));
        assert!(buf[(3, 0)].modifier.contains(Modifier::BOLD));
        assert!(!buf[(3, 0)].modifier.contains(Modifier::REVERSED));
        assert_eq!(buf[(26, 0)].fg, pal.color(pal.inactive));
    }

    #[test]
    fn given_a_focused_panel_when_drawn_then_the_border_wears_the_accent() {
        // Arrange
        let pal = pal();
        let area = Rect::new(0, 0, 20, 3);

        // Act
        let buf = draw(Panel::new("Spend").focused(true).block(&pal, area), area);

        // Assert
        assert_eq!(buf[(0, 0)].fg, pal.color(pal.hi));
        assert_eq!(buf[(0, 1)].fg, pal.color(pal.hi));
        assert!(!buf[(3, 0)].modifier.contains(Modifier::REVERSED));
    }

    #[test]
    fn given_a_focused_panel_without_color_when_drawn_then_only_the_focused_title_is_reversed() {
        for (focused, reversed) in [(true, true), (false, false)] {
            // Arrange
            let pal = Theme::Mono.palette(ColorDepth::True);
            let area = Rect::new(0, 0, 20, 3);

            // Act
            let buf = draw(Panel::new("Spend").focused(focused).block(&pal, area), area);

            // Assert
            assert_eq!(
                buf[(3, 0)].modifier.contains(Modifier::REVERSED),
                reversed,
                "focused {focused}"
            );
        }
    }

    #[test]
    fn given_a_note_at_the_edge_of_the_room_when_drawn_then_it_fits_only_with_room_to_spare() {
        for (width, top) in [(15, "╭─ Spend  ok ─╮"), (14, "╭─ Spend ────╮")]
        {
            // Arrange
            let pal = pal();
            let area = Rect::new(0, 0, width, 3);
            let panel = Panel::new("Spend").note(dim(&pal, "ok"));

            // Act
            let buf = draw(panel.block(&pal, area), area);

            // Assert
            assert_eq!(row(&buf, 0), top, "width {width}");
        }
    }

    #[test]
    fn given_a_note_that_does_not_fit_when_drawn_then_it_is_left_out() {
        // Arrange
        let pal = pal();
        let area = Rect::new(0, 0, 20, 3);
        let panel = Panel::new("Spend")
            .note(dim(&pal, "a very long note indeed"))
            .note(dim(&pal, "ok"));

        // Act
        let buf = draw(panel.block(&pal, area), area);

        // Assert
        assert_eq!(row(&buf, 0), "╭─ Spend ───── ok ─╮");
    }

    #[test]
    fn given_two_notes_when_drawn_then_they_read_in_the_order_added() {
        // Arrange
        let pal = pal();
        let area = Rect::new(0, 0, 40, 3);
        let panel = Panel::new("Spend")
            .note(dim(&pal, "one"))
            .note(dim(&pal, "two"));

        // Act
        let buf = draw(panel.block(&pal, area), area);

        // Assert
        assert_eq!(row(&buf, 0), "╭─ Spend ───────────────── one ── two ─╮");
    }

    #[test]
    fn given_widths_around_the_threshold_when_asking_for_padding_then_only_wide_panels_pad() {
        for (width, padding) in [(39, Padding::horizontal(0)), (40, Padding::horizontal(1))] {
            // Arrange
            let area = Rect::new(0, 0, width, 3);

            // Act
            let got = Panel::padding(area);

            // Assert
            assert_eq!(got, padding, "width {width}");
        }
    }

    #[test]
    fn given_a_title_when_asking_for_note_room_then_edges_and_margins_are_taken_off() {
        // Arrange
        let area = Rect::new(0, 0, 40, 3);

        // Act
        let room = Panel::new("Spend").note_room(area);
        let none = Panel::new("Spend").note_room(Rect::new(0, 0, 5, 3));

        // Assert
        assert_eq!(room, 27);
        assert_eq!(none, 0);
    }

    #[test]
    fn given_text_when_dimmed_then_one_span_in_the_secondary_color() {
        // Arrange
        let pal = pal();

        // Act
        let spans = dim(&pal, "hello");

        // Assert
        let style = Style::default().fg(pal.color(pal.inactive));
        assert_eq!(spans, vec![Span::styled("hello", style)]);
    }

    #[test]
    fn given_a_key_when_making_a_key_note_then_the_key_is_bold_and_the_text_dim() {
        // Arrange
        let pal = pal();

        // Act
        let line = Panel::key_note(&pal, "i", "info");

        // Assert
        let accent = Style::default()
            .fg(pal.color(pal.hi))
            .add_modifier(Modifier::BOLD);
        let quiet = Style::default().fg(pal.color(pal.inactive));
        let edge = Style::default().fg(pal.color(pal.border));
        assert_eq!(
            line.spans,
            vec![
                Span::raw(" "),
                Span::styled("i", accent),
                Span::styled(" info ", quiet),
                Span::styled("─", edge),
            ]
        );
    }

    #[test]
    fn given_a_quiet_panel_when_drawn_then_the_title_is_dim_and_padded_by_one() {
        // Arrange
        let pal = pal();
        let area = Rect::new(0, 0, 20, 3);

        // Act
        let block = Panel::quiet("Today").block(&pal, area);
        let inner = block.inner(area);
        let buf = draw(block, area);

        // Assert
        assert_eq!(row(&buf, 0), "╭─ Today ──────────╮");
        assert_eq!(buf[(3, 0)].fg, pal.color(pal.inactive));
        assert_eq!(buf[(0, 0)].fg, pal.color(pal.border));
        assert_eq!(inner, Rect::new(2, 1, 16, 1));
    }

    #[test]
    fn given_the_light_theme_when_drawn_then_every_panel_stands_out_from_the_page() {
        // Arrange
        let pal = Theme::Light.palette(ColorDepth::True);
        let area = Rect::new(0, 0, 20, 3);

        for panel in [
            Panel::new("Spend"),
            Panel::quiet("Today"),
            Panel::message("Oops", pal.error),
        ] {
            // Act
            let buf = draw(panel.block(&pal, area), area);

            // Assert
            let ground = pal.color(pal.panel);
            assert!(buf.content().iter().all(|cell| cell.bg == ground));
            assert_ne!(ground, pal.color(pal.bg));
        }
    }

    #[test]
    fn given_a_message_panel_when_drawn_then_border_and_title_share_the_ink() {
        // Arrange
        let pal = pal();
        let area = Rect::new(0, 0, 20, 3);

        // Act
        let block = Panel::message("Oops", pal.error).block(&pal, area);
        let inner = block.inner(area);
        let buf = draw(block, area);

        // Assert
        assert_eq!(row(&buf, 0), "╭─ Oops ───────────╮");
        assert_eq!(buf[(0, 0)].fg, pal.color(pal.error));
        assert_eq!(buf[(3, 0)].fg, pal.color(pal.error));
        assert!(buf[(3, 0)].modifier.contains(Modifier::BOLD));
        assert_eq!(inner, Rect::new(2, 1, 16, 1));
    }
}
