// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! A window over the screen.

use ratatui::layout::{Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier};
use ratatui::widgets::{Clear, Padding, Paragraph};
use ratatui::Frame;

use super::hints::KeyHints;
use super::panel::{boxed, fg};
use crate::theme::{Ink, Palette};
use crate::tui::color::{faded, DEFAULT_FADE};
use crate::tui::PaletteExt;

const PAD: u16 = 2;
/// The rows a window takes besides its content: border and keys.
const FRAME_ROWS: u16 = 3;
/// The blank rows above the content and above the keys, on a screen with room.
const AIR: u16 = 2;
/// The rows of the screen that stay in view around a window.
const MARGIN: u16 = 2;

/// A window: a titled box in the middle of the screen with the keys on its
/// last row.
#[derive(Debug, Clone, Copy)]
pub struct Window<'a> {
    title: &'a str,
    ink: Option<Ink>,
    width: u16,
    height: u16,
    keys: &'a [(&'a str, &'a str)],
    fade: u8,
}

impl<'a> Window<'a> {
    /// The columns a window takes besides its content: border and padding.
    pub const COLUMNS: u16 = 2 + 2 * PAD;

    /// How far the screen behind a window fades by default, in percent.
    pub const FADE: u8 = DEFAULT_FADE;

    /// A window titled `title`, with no content size and no keys yet, over a
    /// screen faded by [`Self::FADE`].
    pub const fn new(title: &'a str) -> Self {
        Self {
            title,
            ink: None,
            width: 0,
            height: 0,
            keys: &[],
            fade: Self::FADE,
        }
    }

    /// The color of the border and the keys: the accent by default, or the
    /// alarm color for a question that deletes something.
    #[must_use]
    pub const fn ink(mut self, ink: Ink) -> Self {
        self.ink = Some(ink);
        self
    }

    /// The size of what the window holds, less where the screen is smaller.
    #[must_use]
    pub const fn size(mut self, width: u16, height: u16) -> Self {
        self.width = width;
        self.height = height;
        self
    }

    /// Each key with what it does, on the last row.
    #[must_use]
    pub const fn keys(mut self, keys: &'a [(&'a str, &'a str)]) -> Self {
        self.keys = keys;
        self
    }

    /// How far the screen behind fades into the ground, in percent: 0 leaves it
    /// as it is, 100 or more hides it. Without RGB colors there is nothing to
    /// blend, so any other value than 0 gives the same fade.
    #[must_use]
    pub const fn fade(mut self, percent: u8) -> Self {
        self.fade = percent;
        self
    }

    /// The rows of content a window of `height` rows shows on `area`.
    pub const fn rows(area: Rect, height: u16) -> u16 {
        let room = area.height.saturating_sub(FRAME_ROWS + MARGIN);
        if height < room {
            height
        } else {
            room
        }
    }

    /// Fades the screen unless [`Self::fade`] is 0, opens the window in the
    /// middle of `area` and returns the place of its content.
    pub fn open(&self, screen: &mut Frame, area: Rect, pal: &Palette) -> Rect {
        if self.fade > 0 {
            fade(screen, area, pal, self.fade);
        }
        let ink = self.ink.unwrap_or(pal.hi);
        let rows = Self::rows(area, self.height);
        let roomy = rows + FRAME_ROWS + AIR + MARGIN <= area.height;
        let air = u16::from(roomy);
        let rect = area.centered(
            Constraint::Length(self.width.saturating_add(Self::COLUMNS).min(area.width)),
            Constraint::Length(rows + FRAME_ROWS + 2 * air),
        );
        let block = boxed(
            fg(pal, ink),
            self.title,
            fg(pal, pal.title).add_modifier(Modifier::BOLD),
        )
        .padding(Padding::horizontal(PAD))
        .style(fg(pal, pal.fg).bg(pal.color(pal.surface)));
        let inner = block.inner(rect);
        screen.render_widget(Clear, rect);
        screen.render_widget(block, rect);
        let [_, content, _, keys] = Layout::vertical([
            Constraint::Length(air),
            Constraint::Min(0),
            Constraint::Length(air),
            Constraint::Length(1),
        ])
        .areas(inner);
        let hints = KeyHints::new(self.keys).ink(ink).line(pal);
        screen.render_widget(Paragraph::new(hints), keys);
        content
    }
}

/// Fades everything on `area`, so the window over it is the one thing to read.
/// Without color the text is drawn dim instead.
fn fade(screen: &mut Frame, area: Rect, pal: &Palette, percent: u8) {
    let buf = screen.buffer_mut();
    for at in area.positions() {
        let cell = &mut buf[at];
        if pal.mono {
            cell.modifier = Modifier::DIM;
            continue;
        }
        cell.modifier = Modifier::empty();
        cell.fg = faded(pal, cell.fg, percent);
        // A fill cannot blend into a ground the terminal picks, so it goes.
        let ground = pal.color(pal.bg);
        cell.bg = match (cell.bg, ground) {
            (filled @ Color::Rgb(..), Color::Rgb(..)) => faded(pal, filled, percent),
            _ => ground,
        };
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{ColorDepth, Palette, Theme};
    use crate::tui::PaletteExt;
    use ratatui::backend::TestBackend;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::style::{Color, Modifier};
    use ratatui::Terminal;

    const KEYS: &[(&str, &str)] = &[("Esc", "close")];

    fn row(buf: &Buffer, y: u16) -> String {
        (0..buf.area.width).map(|x| buf[(x, y)].symbol()).collect()
    }

    /// Opens a window on a screen of `w` by `h` filled with `x` in a fixed
    /// color, returns where the content goes and what was drawn.
    fn open(pal: &Palette, window: &Window, w: u16, h: u16) -> (Rect, Buffer) {
        let mut term = Terminal::new(TestBackend::new(w, h)).unwrap();
        let mut content = Rect::default();
        term.draw(|f| {
            let area = f.area();
            for at in area.positions() {
                let cell = &mut f.buffer_mut()[at];
                cell.set_char('x');
                cell.fg = Color::Rgb(200, 200, 200);
                cell.bg = Color::Rgb(100, 100, 100);
                cell.modifier = Modifier::BOLD;
            }
            content = window.open(f, area, pal);
        })
        .unwrap();
        (content, term.backend().buffer().clone())
    }

    #[test]
    fn given_a_window_on_a_roomy_screen_when_opened_then_it_is_centered_with_air_and_keys() {
        // Arrange
        let pal = Theme::Standard.palette(ColorDepth::True);
        let window = Window::new("Reset").size(10, 3).keys(KEYS);

        // Act
        let (content, buf) = open(&pal, &window, 30, 12);

        // Assert
        assert_eq!(content, Rect::new(10, 4, 10, 3));
        assert_eq!(row(&buf, 1), "xxxxxxxxxxxxxxxxxxxxxxxxxxxxxx");
        assert_eq!(row(&buf, 2), "xxxxxxx╭─ Reset ──────╮xxxxxxx");
        assert_eq!(row(&buf, 3), "xxxxxxx│              │xxxxxxx");
        assert_eq!(row(&buf, 8), "xxxxxxx│  Esc close   │xxxxxxx");
        assert_eq!(row(&buf, 9), "xxxxxxx╰──────────────╯xxxxxxx");
        assert_eq!(buf[(7, 2)].fg, pal.color(pal.hi));
        assert_eq!(buf[(10, 8)].fg, pal.color(pal.hi));
        assert!(buf[(10, 8)].modifier.contains(Modifier::BOLD));
        assert_eq!(buf[(14, 8)].fg, pal.color(pal.inactive));
        assert_eq!(buf[(12, 5)].bg, pal.color(pal.surface));
    }

    #[test]
    fn given_an_alarm_ink_when_opened_then_border_and_keys_wear_it() {
        // Arrange
        let pal = Theme::Standard.palette(ColorDepth::True);
        let window = Window::new("Reset").ink(pal.error).size(10, 3).keys(KEYS);

        // Act
        let (_, buf) = open(&pal, &window, 30, 12);

        // Assert
        assert_eq!(buf[(7, 2)].fg, pal.color(pal.error));
        assert_eq!(buf[(10, 8)].fg, pal.color(pal.error));
    }

    #[test]
    fn given_a_color_screen_when_opened_then_the_cells_behind_fade_toward_the_ground() {
        // Arrange
        let pal = Theme::Standard.palette(ColorDepth::True);
        let window = Window::new("Reset").size(10, 3).keys(KEYS);

        // Act
        let (_, buf) = open(&pal, &window, 30, 12);

        // Assert
        assert_eq!(buf[(0, 0)].fg, pal.behind(Color::Rgb(200, 200, 200)));
        assert_eq!(buf[(0, 0)].bg, pal.behind(Color::Rgb(100, 100, 100)));
        assert_eq!(buf[(0, 0)].modifier, Modifier::empty());
        assert_eq!(buf[(0, 0)].symbol(), "x");
    }

    #[test]
    fn given_a_fade_when_opened_then_the_screen_behind_blends_by_that_much() {
        // (percent, text behind, fill behind)
        let (text, fill) = (Color::Rgb(200, 200, 200), Color::Rgb(100, 100, 100));
        let pal = Theme::Standard.palette(ColorDepth::True);
        let ground = pal.color(pal.bg);
        let cases = [
            (0, text, fill),
            (Window::FADE, pal.behind(text), pal.behind(fill)),
            (100, ground, ground),
            (u8::MAX, ground, ground),
        ];
        for (percent, want_text, want_fill) in cases {
            // Arrange
            let window = Window::new("Reset").size(10, 3).keys(KEYS).fade(percent);

            // Act
            let (_, buf) = open(&pal, &window, 30, 12);

            // Assert
            assert_eq!(buf[(0, 0)].fg, want_text, "{percent}%");
            assert_eq!(buf[(0, 0)].bg, want_fill, "{percent}%");
        }
    }

    #[test]
    fn given_no_fade_when_opened_then_the_screen_behind_keeps_its_style_on_every_palette() {
        for (theme, depth) in [
            (Theme::Standard, ColorDepth::True),
            (Theme::Standard, ColorDepth::Ansi16),
            (Theme::Mono, ColorDepth::True),
        ] {
            // Arrange
            let pal = theme.palette(depth);
            let window = Window::new("Reset").size(10, 3).keys(KEYS).fade(0);

            // Act
            let (_, buf) = open(&pal, &window, 30, 12);

            // Assert
            assert_eq!(buf[(0, 0)].fg, Color::Rgb(200, 200, 200), "{theme:?}");
            assert_eq!(buf[(0, 0)].bg, Color::Rgb(100, 100, 100), "{theme:?}");
            assert_eq!(buf[(0, 0)].modifier, Modifier::BOLD, "{theme:?}");
            assert_eq!(buf[(12, 5)].bg, pal.color(pal.surface), "{theme:?}");
        }
    }

    #[test]
    fn given_a_screen_cell_the_terminal_colors_when_opened_then_it_gets_the_ground() {
        // Arrange
        let pal = Theme::Standard.palette(ColorDepth::Ansi16);
        let window = Window::new("Reset").size(10, 3).keys(KEYS);

        // Act
        let (_, buf) = open(&pal, &window, 30, 12);

        // Assert
        assert_eq!(buf[(0, 0)].fg, pal.color(pal.inactive));
        assert_eq!(buf[(0, 0)].bg, pal.color(pal.bg));
    }

    #[test]
    fn given_a_mono_palette_when_opened_then_the_screen_behind_is_dim_and_colors_stay() {
        // Arrange
        let pal = Theme::Mono.palette(ColorDepth::True);
        let window = Window::new("Reset").size(10, 3).keys(KEYS);

        // Act
        let (_, buf) = open(&pal, &window, 30, 12);

        // Assert
        assert_eq!(buf[(0, 0)].modifier, Modifier::DIM);
        assert_eq!(buf[(0, 0)].fg, Color::Rgb(200, 200, 200));
        assert_eq!(buf[(0, 0)].bg, Color::Rgb(100, 100, 100));
    }

    #[test]
    fn given_a_screen_smaller_than_the_window_when_opened_then_it_clamps_without_panic() {
        // (screen, content, top row, key row); the key row is None where it is cut off
        let cases = [
            (
                (12, 4),
                Rect::new(3, 2, 6, 0),
                "╭─ Reset ──╮",
                Some("│  Esc cl  │"),
            ),
            ((12, 2), Rect::new(3, 1, 6, 0), "╭─ Reset ──╮", None),
            ((3, 1), Rect::new(3, 1, 0, 0), "╭─╮", None),
            ((0, 0), Rect::new(2, 0, 0, 0), "", None),
        ];
        for ((w, h), want, top, keys) in cases {
            // Arrange
            let pal = Theme::Standard.palette(ColorDepth::True);
            let window = Window::new("Reset").size(40, 10).keys(KEYS);

            // Act
            let (content, buf) = open(&pal, &window, w, h);

            // Assert
            assert_eq!(content, want, "{w}x{h}");
            if h > 0 {
                let top_y = if h == 4 { 1 } else { 0 };
                assert_eq!(row(&buf, top_y), top, "{w}x{h}");
            }
            if let Some(keys) = keys {
                assert_eq!(row(&buf, 2), keys, "{w}x{h}");
            }
        }
    }

    #[test]
    fn given_a_cramped_screen_when_opened_then_it_drops_the_air_and_fits_the_frame() {
        // Arrange
        let pal = Theme::Standard.palette(ColorDepth::True);
        let window = Window::new("Reset").size(10, 8).keys(KEYS);

        // Act
        let (content, buf) = open(&pal, &window, 30, 9);

        // Assert
        assert_eq!(content, Rect::new(10, 2, 10, 4));
        assert_eq!(row(&buf, 1), "xxxxxxx╭─ Reset ──────╮xxxxxxx");
        assert_eq!(row(&buf, 6), "xxxxxxx│  Esc close   │xxxxxxx");
    }

    #[test]
    fn given_a_height_when_asking_for_rows_then_the_frame_and_margin_come_off_the_screen() {
        for (screen, height, rows) in [(20, 5, 5), (10, 20, 5), (4, 20, 0)] {
            // Arrange
            let area = Rect::new(0, 0, 30, screen);

            // Act
            let got = Window::rows(area, height);

            // Assert
            assert_eq!(got, rows, "screen {screen} height {height}");
        }
    }

    #[test]
    fn given_the_constants_then_columns_are_border_and_padding() {
        // Assert
        assert_eq!(Window::COLUMNS, 6);
    }
}
