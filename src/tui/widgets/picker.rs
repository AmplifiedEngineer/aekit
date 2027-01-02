// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! A window with a list that narrows as the user types.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::Paragraph;
use ratatui::Frame;

use super::panel::fg;
use super::Window;
use crate::text::{columns, fit, printable};
use crate::theme::{Ink, Palette};
use crate::tui::PaletteExt;

const FILTER_MARK: &str = "\u{203a} ";
/// Rows above the list: the filter and a blank one.
const FILTER_ROWS: u16 = 2;
const PAGE_ROWS: usize = 5;
const DEFAULT_WIDTH: u16 = 100;

/// What a key did to a [`Picker`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PickerAction<'a, T> {
    /// The key only moved or narrowed the list.
    None,
    /// The user closed the picker.
    Close,
    /// The user chose this item.
    Chosen(&'a T),
}

/// What a [`Picker`] shows for one item: a colored lead, the text, and a quiet
/// tail at the right edge.
#[derive(Debug, Clone)]
pub struct PickerRow {
    lead: Option<(String, Ink)>,
    text: String,
    tail: String,
}

impl PickerRow {
    /// A row that shows `text`, which is cut where there is no room.
    #[must_use]
    pub fn new(text: &str) -> Self {
        Self {
            lead: None,
            text: printable(text),
            tail: String::new(),
        }
    }

    /// Puts `text` in `ink` before the row, such as a state.
    #[must_use]
    pub fn lead(mut self, text: &str, ink: Ink) -> Self {
        self.lead = Some((printable(text), ink));
        self
    }

    /// Puts `text` at the right edge. Give every row a tail of one width, and
    /// the columns line up.
    #[must_use]
    pub fn tail(mut self, text: &str) -> Self {
        self.tail = printable(text);
        self
    }

    fn line(&self, width: usize, pal: &Palette) -> Line<'static> {
        let (lead, ink) = self
            .lead
            .as_ref()
            .map_or(("", pal.fg), |(text, ink)| (text, *ink));
        let lead = fit(lead, width);
        let tail = fit(&self.tail, width - columns(&lead));
        let room = width - columns(&lead) - columns(&tail);
        let text = fit(&self.text, room);
        let gap = " ".repeat(room.saturating_sub(columns(&text)));
        Line::from(vec![
            Span::styled(lead, fg(pal, ink)),
            Span::styled(text, fg(pal, pal.title)),
            Span::styled(gap + &tail, fg(pal, pal.inactive)),
        ])
    }
}

/// The row the user is on. Without color it is reversed.
fn chosen(pal: &Palette) -> Style {
    if pal.mono {
        return Modifier::REVERSED.into();
    }
    fg(pal, pal.sel_fg).bg(pal.color(pal.sel_bg))
}

#[derive(Debug, Clone)]
struct Row<T> {
    value: T,
    shown: PickerRow,
    /// Lower case text the filter looks in.
    haystack: String,
}

/// A window that lists items, keeps those that hold every word typed, and
/// gives back the one the user chooses. The caller sorts the items.
#[derive(Debug, Clone)]
pub struct Picker<'a, T> {
    title: &'a str,
    keys: &'a [(&'a str, &'a str)],
    empty: &'a str,
    hint: &'a str,
    width: u16,
    rows: Vec<Row<T>>,
    filter: String,
    /// Index into the rows the filter keeps.
    selected: usize,
}

impl<'a, T> Picker<'a, T> {
    /// An empty list titled `title`.
    pub const fn new(title: &'a str) -> Self {
        Self {
            title,
            keys: &[("Enter", "choose"), ("Esc", "close")],
            empty: "nothing matches",
            hint: "Type to filter",
            width: DEFAULT_WIDTH,
            rows: Vec::new(),
            filter: String::new(),
            selected: 0,
        }
    }

    /// The key hints on the last row.
    #[must_use]
    pub const fn keys(mut self, keys: &'a [(&'a str, &'a str)]) -> Self {
        self.keys = keys;
        self
    }

    /// What shows when no item matches.
    #[must_use]
    pub const fn empty(mut self, text: &'a str) -> Self {
        self.empty = text;
        self
    }

    /// What shows in place of the filter until the user types.
    #[must_use]
    pub const fn hint(mut self, text: &'a str) -> Self {
        self.hint = text;
        self
    }

    /// The columns of the list, less where the screen is smaller.
    #[must_use]
    pub const fn width(mut self, columns: u16) -> Self {
        self.width = columns;
        self
    }

    /// Adds `value`, shown as `text`. The filter looks in `text` and in `more`,
    /// which holds other words to find it by.
    #[must_use]
    pub fn item(self, value: T, text: &str, more: &str) -> Self {
        self.row(value, PickerRow::new(text), more)
    }

    /// Adds `value`, shown as `row`. The filter looks in the text of the row and
    /// in `more`, which holds other words to find it by.
    #[must_use]
    pub fn row(mut self, value: T, row: PickerRow, more: &str) -> Self {
        let haystack = format!("{} {more}", row.text).to_lowercase();
        self.rows.push(Row {
            value,
            shown: row,
            haystack,
        });
        self
    }

    fn visible(&self) -> Vec<&Row<T>> {
        let wanted = self.filter.to_lowercase();
        let words: Vec<&str> = wanted.split_whitespace().collect();
        self.rows
            .iter()
            .filter(|row| words.iter().all(|word| row.haystack.contains(word)))
            .collect()
    }

    /// Takes a key: the arrows, Ctrl+P, Ctrl+N and the page keys move, Enter
    /// chooses, Esc closes, and a character narrows the list.
    pub fn handle_key(&mut self, key: KeyEvent) -> PickerAction<'_, T> {
        if key.kind == KeyEventKind::Release {
            return PickerAction::None;
        }
        let ctrl = key.modifiers.contains(KeyModifiers::CONTROL);
        let alt = key.modifiers.contains(KeyModifiers::ALT);
        let last = self.visible().len().saturating_sub(1);
        match key.code {
            KeyCode::Esc => return PickerAction::Close,
            KeyCode::Enter => {
                let chosen = self.visible().get(self.selected).map(|row| &row.value);
                return chosen.map_or(PickerAction::None, PickerAction::Chosen);
            }
            KeyCode::Up => self.move_up(1),
            KeyCode::Char('p') if ctrl => self.move_up(1),
            KeyCode::PageUp => self.move_up(PAGE_ROWS),
            KeyCode::Down => self.move_down(1, last),
            KeyCode::Char('n') if ctrl => self.move_down(1, last),
            KeyCode::PageDown => self.move_down(PAGE_ROWS, last),
            KeyCode::Backspace => {
                self.filter.pop();
                self.selected = 0;
            }
            KeyCode::Char(ch) if !ctrl && !alt => {
                self.filter.push(ch);
                self.selected = 0;
            }
            _ => {}
        }
        PickerAction::None
    }

    fn move_up(&mut self, by: usize) {
        self.selected = self.selected.saturating_sub(by);
    }

    fn move_down(&mut self, by: usize, last: usize) {
        self.selected = (self.selected + by).min(last);
    }

    /// Opens the window over `screen` with the chosen row in view.
    pub fn render(&self, frame: &mut Frame, screen: Rect, pal: &Palette) {
        if screen.is_empty() {
            return;
        }
        let visible = self.visible();
        let wanted = u16::try_from(visible.len().max(1))
            .unwrap_or(u16::MAX)
            .saturating_add(FILTER_ROWS);
        let area = Window::new(self.title)
            .size(self.width, wanted)
            .keys(self.keys)
            .open(frame, screen, pal);
        let room = usize::from(area.height.saturating_sub(FILTER_ROWS)).max(1);
        let width = usize::from(area.width);
        let first = (self.selected + 1).saturating_sub(room);
        let filter = if self.filter.is_empty() {
            Span::styled(self.hint, fg(pal, pal.inactive))
        } else {
            Span::styled(printable(&self.filter), fg(pal, pal.title))
        };
        let mut lines = vec![
            Line::from(vec![Span::styled(FILTER_MARK, fg(pal, pal.hi)), filter]),
            Line::default(),
        ];
        if visible.is_empty() {
            lines.push(Line::styled(self.empty, fg(pal, pal.inactive)));
        }
        for (at, row) in visible.iter().enumerate().skip(first).take(room) {
            let line = row.shown.line(width, pal);
            lines.push(if at == self.selected {
                line.style(chosen(pal))
            } else {
                line
            });
        }
        frame.render_widget(Paragraph::new(lines), area);
    }
}

#[cfg(test)]
mod tests {
    use ratatui::backend::TestBackend;
    use ratatui::Terminal;

    use super::*;
    use crate::theme::{ColorDepth, Theme};

    fn pal() -> Palette {
        Theme::Standard.palette(ColorDepth::True)
    }

    fn screen(width: u16, height: u16, render: impl FnOnce(&mut Frame)) -> String {
        let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
        terminal.draw(render).unwrap();
        let buffer = terminal.backend().buffer().clone();
        (0..height)
            .map(|y| {
                (0..width)
                    .map(|x| buffer[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect::<Vec<_>>()
            .join("\n")
    }

    const ROWS: [&str; 4] = [
        "Alpha one",
        "beta two",
        "gamma one",
        "\u{4e2d}\u{6587} three",
    ];

    fn picker() -> Picker<'static, usize> {
        let more = ["", "hidden", "", ""];
        ROWS.iter()
            .enumerate()
            .fold(Picker::new("Pick"), |picker, (at, text)| {
                picker.item(at, text, more[at])
            })
    }

    fn press(picker: &mut Picker<usize>, code: KeyCode) {
        assert_eq!(picker.handle_key(code.into()), PickerAction::None);
    }

    fn type_text(picker: &mut Picker<usize>, text: &str) {
        for ch in text.chars() {
            press(picker, KeyCode::Char(ch));
        }
    }

    #[test]
    fn typing_keeps_the_items_that_hold_every_word_shown_or_not() {
        for (typed, want) in [("ONE", 0), ("one gam", 2), ("hidden", 1)] {
            // Arrange
            let mut picker = picker();

            // Act
            type_text(&mut picker, typed);

            // Assert
            let chosen = picker.handle_key(KeyCode::Enter.into());
            assert_eq!(chosen, PickerAction::Chosen(&want), "{typed}");
        }
    }

    #[test]
    fn the_keys_move_within_the_list_and_stop_at_its_ends() {
        // Arrange
        let mut picker = picker();
        let ctrl = |ch| KeyEvent::new(KeyCode::Char(ch), KeyModifiers::CONTROL);

        // Act / Assert
        press(&mut picker, KeyCode::Up);
        assert_eq!(picker.selected, 0);
        picker.handle_key(ctrl('n'));
        assert_eq!(picker.selected, 1);
        press(&mut picker, KeyCode::PageDown);
        press(&mut picker, KeyCode::Down);
        assert_eq!(picker.selected, 3);
        picker.handle_key(ctrl('p'));
        assert_eq!(picker.selected, 2);
        press(&mut picker, KeyCode::PageUp);
        assert_eq!(picker.selected, 0);
        assert!(picker.filter.is_empty());
    }

    #[test]
    fn a_list_with_no_match_says_so_and_enter_chooses_nothing() {
        // Arrange
        let mut picker = picker().empty("no luck");
        type_text(&mut picker, "zzz");

        // Act
        let shown = screen(60, 14, |frame| picker.render(frame, frame.area(), &pal()));

        // Assert
        assert!(shown.contains("\u{203a} zzz"), "{shown}");
        assert!(shown.contains("no luck"), "{shown}");
        press(&mut picker, KeyCode::Enter);
        press(&mut picker, KeyCode::Down);
        press(&mut picker, KeyCode::Backspace);
        assert_eq!(picker.handle_key(KeyCode::Esc.into()), PickerAction::Close);
    }

    #[test]
    fn a_short_screen_scrolls_to_the_chosen_row() {
        // Arrange
        let mut picker = picker();
        press(&mut picker, KeyCode::PageDown);

        // Act
        let shown = screen(60, 8, |frame| picker.render(frame, frame.area(), &pal()));

        // Assert
        assert!(shown.contains("three"), "{shown}");
        assert!(!shown.contains("Alpha"), "{shown}");
    }

    #[test]
    fn the_hint_shows_until_the_user_types() {
        // Arrange
        let mut picker = picker().hint("Find it");
        let shown = |picker: &Picker<usize>| {
            screen(60, 14, |frame| picker.render(frame, frame.area(), &pal()))
        };

        // Act
        let before = shown(&picker);
        type_text(&mut picker, "one");
        let after = shown(&picker);

        // Assert
        assert!(before.contains("\u{203a} Find it"), "{before}");
        assert!(!after.contains("Find it"), "{after}");
    }

    #[test]
    fn a_row_keeps_its_lead_and_tail_and_cuts_the_text_between_them() {
        // Arrange
        let pal = pal();
        let row = PickerRow::new("a long title")
            .lead("! wait  ", pal.warn)
            .tail("  2m ago");

        for (width, want) in [
            (30, "! wait  a long title    2m ago"),
            (24, "! wait  a long ~  2m ago"),
            (16, "! wait    2m ago"),
            (10, "! wait   ~"),
            (0, ""),
        ] {
            // Act
            let line = row.line(width, &pal);

            // Assert
            assert_eq!(line.to_string(), want, "{width}");
            assert_eq!(line.spans[0].style, fg(&pal, pal.warn));
        }
    }

    #[test]
    fn the_row_the_user_is_on_is_reversed_only_without_color() {
        for (theme, want) in [(Theme::Standard, false), (Theme::Mono, true)] {
            // Act
            let style = chosen(&theme.palette(ColorDepth::True));

            // Assert
            assert_eq!(style.add_modifier.contains(Modifier::REVERSED), want);
            assert_eq!(style.bg.is_some(), !want);
        }
    }

    #[test]
    fn a_tiny_screen_and_hostile_text_are_safe() {
        // Arrange
        let picker = picker().item(9, "x\u{1b}[2J\ny", "");

        for (width, height) in [(0, 0), (1, 1), (5, 2), (20, 4)] {
            // Act
            let _ = screen(width, height, |frame| {
                picker.render(frame, frame.area(), &pal());
            });
        }

        // Assert
        assert_eq!(picker.rows[4].shown.text, "x[2Jy");
    }
}
