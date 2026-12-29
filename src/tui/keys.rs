// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! A key table that the key handler, the footer and the help window all read,
//! so none of them can drift from the keys that really work. The caller owns
//! the command type and the table; this module owns the lookup and the views
//! built from it.

use crate::tui::ratatui::crossterm::event::KeyCode;

/// What `Binding::panels` says of a key that works everywhere.
pub const ALL_PANELS: &str = "all panels";

/// A short hint for the footer. `order` places it from the left.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct Hint {
    /// The key as the footer shows it.
    pub key: &'static str,
    /// What the key does, in one word.
    pub verb: &'static str,
    /// The place from the left, lowest first.
    pub order: u8,
}

impl Hint {
    /// A hint that shows `key` and `verb` at place `order`.
    #[must_use]
    pub const fn new(key: &'static str, verb: &'static str, order: u8) -> Self {
        Self { key, verb, order }
    }
}

/// One entry of a key table: the keys that run a command, and how the help
/// window and the footer describe them.
#[derive(Debug, Clone, Copy)]
#[non_exhaustive]
pub struct Binding<C> {
    /// The command the keys run.
    pub cmd: C,
    /// The keys that run it.
    pub keys: &'static [KeyCode],
    /// With Ctrl held.
    pub ctrl: bool,
    /// How the keys read in the help window.
    pub shown: &'static str,
    /// The help window group the entry sits under.
    pub group: &'static str,
    /// Which panels the key acts on.
    pub panels: &'static str,
    /// What the key does, for the help window.
    pub text: &'static str,
    /// The footer hint, if the key earns one.
    pub hint: Option<Hint>,
}

impl<C> Binding<C> {
    /// A plain key binding that works on all panels and has no footer hint.
    #[must_use]
    pub const fn new(
        cmd: C,
        keys: &'static [KeyCode],
        shown: &'static str,
        group: &'static str,
        text: &'static str,
    ) -> Self {
        Self {
            cmd,
            keys,
            ctrl: false,
            shown,
            group,
            panels: ALL_PANELS,
            text,
            hint: None,
        }
    }

    /// Makes the keys count only with Ctrl held.
    #[must_use]
    pub const fn ctrl(mut self) -> Self {
        self.ctrl = true;
        self
    }

    /// Names the panels the key acts on.
    #[must_use]
    pub const fn panels(mut self, panels: &'static str) -> Self {
        self.panels = panels;
        self
    }

    /// Gives the binding a footer hint.
    #[must_use]
    pub const fn hint(mut self, key: &'static str, verb: &'static str, order: u8) -> Self {
        self.hint = Some(Hint::new(key, verb, order));
        self
    }
}

/// The command a key runs. A Ctrl key with no Ctrl binding falls back to the
/// plain binding.
#[must_use]
pub fn lookup<C: Copy>(bindings: &[Binding<C>], code: KeyCode, ctrl: bool) -> Option<C> {
    let find = |ctrl: bool| {
        bindings
            .iter()
            .find(|b| b.ctrl == ctrl && b.keys.contains(&code))
            .map(|b| b.cmd)
    };
    find(ctrl).or_else(|| if ctrl { find(false) } else { None })
}

/// One line of the help window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HelpLine {
    /// A group title.
    Heading(&'static str),
    /// One key and what it does.
    Key {
        /// How the keys read.
        shown: &'static str,
        /// What the key does.
        text: &'static str,
        /// Which panels the key acts on.
        panels: &'static str,
    },
    /// A gap between groups.
    Blank,
}

/// The help window's lines: one block per group, in the order of `groups`,
/// then `extra` after a blank line when it is not empty. A binding whose group
/// is not in `groups` is left out.
#[must_use]
pub fn help_lines<C>(
    bindings: &[Binding<C>],
    groups: &[&'static str],
    extra: &[HelpLine],
) -> Vec<HelpLine> {
    let mut out = Vec::new();
    for &group in groups {
        if !out.is_empty() {
            out.push(HelpLine::Blank);
        }
        out.push(HelpLine::Heading(group));
        for b in bindings.iter().filter(|b| b.group == group) {
            out.push(HelpLine::Key {
                shown: b.shown,
                text: b.text,
                panels: b.panels,
            });
        }
    }
    if !extra.is_empty() {
        out.push(HelpLine::Blank);
        out.extend_from_slice(extra);
    }
    out
}

/// The footer hints in the order they are shown.
#[must_use]
pub fn footer_hints<C>(bindings: &[Binding<C>]) -> Vec<Hint> {
    let mut hints: Vec<Hint> = bindings.iter().filter_map(|b| b.hint).collect();
    hints.sort_by_key(|h| h.order);
    hints
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tui::ratatui::crossterm::event::KeyCode;

    #[derive(Debug, Clone, Copy, PartialEq, Eq)]
    enum Cmd {
        Quit,
        Next,
        Go,
        Help,
        Down,
        Clear,
    }

    const fn c(ch: char) -> KeyCode {
        KeyCode::Char(ch)
    }

    const BINDINGS: &[Binding<Cmd>] = &[
        Binding::new(
            Cmd::Next,
            &[KeyCode::Tab],
            "Tab",
            "Navigation",
            "Next panel",
        )
        .hint("Tab", "panel", 0),
        Binding::new(
            Cmd::Go,
            &[c('1'), c('2'), KeyCode::F(1)],
            "1 to 2",
            "Navigation",
            "Show a tab",
        ),
        Binding::new(
            Cmd::Down,
            &[KeyCode::Down, c('j')],
            "Down, j",
            "Navigation",
            "Next row",
        )
        .panels("tables"),
        Binding::new(Cmd::Help, &[c('?')], "?", "Views", "Show help").hint("?", "help", 5),
        Binding::new(Cmd::Quit, &[c('q'), KeyCode::Esc], "q, Esc", "Quit", "Quit")
            .hint("q", "quit", 6),
        Binding::new(Cmd::Quit, &[c('c')], "Ctrl-C", "Quit", "Quit while typing").ctrl(),
    ];

    const GROUPS: &[&str] = &["Navigation", "Views", "Quit"];

    #[test]
    fn given_a_plain_key_when_looked_up_then_its_command_is_returned() {
        // Arrange
        let code = c('j');

        // Act
        let found = lookup(BINDINGS, code, false);

        // Assert
        assert_eq!(found, Some(Cmd::Down));
    }

    #[test]
    fn given_a_ctrl_binding_when_looked_up_with_ctrl_then_it_is_returned() {
        // Arrange
        let code = c('c');

        // Act
        let found = lookup(BINDINGS, code, true);

        // Assert
        assert_eq!(found, Some(Cmd::Quit));
    }

    #[test]
    fn given_a_ctrl_binding_when_looked_up_without_ctrl_then_none() {
        // Arrange
        let code = c('c');

        // Act
        let found = lookup(BINDINGS, code, false);

        // Assert
        assert_eq!(found, None);
    }

    #[test]
    fn given_ctrl_with_no_ctrl_binding_when_looked_up_then_the_plain_binding_is_used() {
        // Arrange
        let code = c('q');

        // Act
        let found = lookup(BINDINGS, code, true);

        // Assert
        assert_eq!(found, Some(Cmd::Quit));
    }

    #[test]
    fn given_an_unbound_key_when_looked_up_then_none() {
        // Arrange
        let code = c('z');

        // Act
        let found = lookup(BINDINGS, code, true);

        // Assert
        assert_eq!(found, None);
    }

    #[test]
    fn given_groups_and_extra_lines_when_help_is_built_then_the_lines_are_exact() {
        // Arrange
        let extra = [
            HelpLine::Heading("Marks"),
            HelpLine::Key {
                shown: "~",
                text: "Count only",
                panels: "",
            },
        ];

        // Act
        let lines = help_lines(BINDINGS, GROUPS, &extra);

        // Assert
        let key = |shown, text, panels| HelpLine::Key {
            shown,
            text,
            panels,
        };
        assert_eq!(
            lines,
            vec![
                HelpLine::Heading("Navigation"),
                key("Tab", "Next panel", "all panels"),
                key("1 to 2", "Show a tab", "all panels"),
                key("Down, j", "Next row", "tables"),
                HelpLine::Blank,
                HelpLine::Heading("Views"),
                key("?", "Show help", "all panels"),
                HelpLine::Blank,
                HelpLine::Heading("Quit"),
                key("q, Esc", "Quit", "all panels"),
                key("Ctrl-C", "Quit while typing", "all panels"),
                HelpLine::Blank,
                HelpLine::Heading("Marks"),
                key("~", "Count only", ""),
            ]
        );
    }

    #[test]
    fn given_no_extra_lines_when_help_is_built_then_no_trailing_blank() {
        // Arrange
        let groups = &["Views"];

        // Act
        let lines = help_lines(BINDINGS, groups, &[]);

        // Assert
        assert_eq!(
            lines,
            vec![
                HelpLine::Heading("Views"),
                HelpLine::Key {
                    shown: "?",
                    text: "Show help",
                    panels: "all panels"
                },
            ]
        );
    }

    #[test]
    fn given_hinted_bindings_when_footer_is_built_then_hints_follow_their_order() {
        // Arrange
        // BINDINGS lists the order 0, 5, 6 already; reverse to prove sorting.
        let mut table = BINDINGS.to_vec();
        table.reverse();

        // Act
        let hints = footer_hints(&table);

        // Assert
        assert_eq!(
            hints,
            vec![
                Hint::new("Tab", "panel", 0),
                Hint::new("?", "help", 5),
                Hint::new("q", "quit", 6),
            ]
        );
    }

    #[test]
    fn given_a_plain_and_a_ctrl_binding_for_one_key_when_looked_up_then_ctrl_picks_the_ctrl_one() {
        // Arrange
        const TABLE: &[Binding<Cmd>] = &[
            Binding::new(
                Cmd::Clear,
                &[KeyCode::Char('c')],
                "c",
                "Filter",
                "Clear the filter",
            ),
            Binding::new(Cmd::Quit, &[KeyCode::Char('c')], "Ctrl-C", "Quit", "Quit").ctrl(),
        ];

        // Act
        let with_ctrl = lookup(TABLE, KeyCode::Char('c'), true);
        let plain = lookup(TABLE, KeyCode::Char('c'), false);

        // Assert
        assert_eq!(with_ctrl, Some(Cmd::Quit));
        assert_eq!(plain, Some(Cmd::Clear));
    }
}
