// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The terminal sequences that tell the user the UI needs them while the
//! terminal is out of focus.
//!
//! No terminal code: this builds the bytes and the caller writes them.

const BEL: char = '\u{7}';
const ESC: char = '\u{1b}';
const OSC9_PREFIX: &str = "]9;";
const OSC777_PREFIX: &str = "]777;notify;";
/// Longest title or body sent; terminals cut or refuse long ones.
const MAX_CHARS: usize = 100;

/// How a terminal is asked to tell the user.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Mode {
    /// Not at all.
    #[default]
    Off,
    /// The bell, which carries no text.
    Bell,
    /// The OSC 9 sequence, as in iTerm2.
    Osc9,
    /// The OSC 777 sequence, as in Ghostty and urxvt.
    Osc777,
}

/// The sequence to write for a notification titled `title` with text `body`,
/// or `None` when `mode` is off.
#[must_use]
pub fn sequence(mode: Mode, title: &str, body: &str) -> Option<String> {
    match mode {
        Mode::Off => None,
        Mode::Bell => Some(BEL.to_string()),
        Mode::Osc9 => Some(format!(
            "{ESC}{OSC9_PREFIX}{}{BEL}",
            clean(&format!("{title}: {body}"))
        )),
        Mode::Osc777 => Some(format!(
            "{ESC}{OSC777_PREFIX}{};{}{BEL}",
            clean(title),
            clean(body)
        )),
    }
}

/// Text that is safe inside a sequence: no control character, which would end
/// it early or start another, and no `;`, which splits the fields of OSC 777.
fn clean(text: &str) -> String {
    text.chars()
        .map(|c| if c.is_control() || c == ';' { ' ' } else { c })
        .take(MAX_CHARS)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_mode_writes_its_own_sequence_and_off_writes_nothing() {
        // Act
        let off = sequence(Mode::Off, "tool", "done");
        let bell = sequence(Mode::Bell, "tool", "done");
        let osc9 = sequence(Mode::Osc9, "tool", "done");
        let osc777 = sequence(Mode::Osc777, "tool", "done");

        // Assert
        assert_eq!(off, None);
        assert_eq!(bell.as_deref(), Some("\u{7}"));
        assert_eq!(osc9.as_deref(), Some("\u{1b}]9;tool: done\u{7}"));
        assert_eq!(osc777.as_deref(), Some("\u{1b}]777;notify;tool;done\u{7}"));
    }

    #[test]
    fn text_cannot_end_a_sequence_early_or_start_another() {
        // Arrange
        let hostile = "x\u{7}\u{1b}]0;owned\u{7};y\n";

        // Act
        let osc9 = sequence(Mode::Osc9, "tool", hostile).unwrap();
        let osc777 = sequence(Mode::Osc777, "tool", hostile).unwrap();

        // Assert
        for written in [&osc9, &osc777] {
            let inner = written
                .trim_start_matches('\u{1b}')
                .trim_end_matches('\u{7}');
            assert!(
                !inner.contains('\u{1b}') && !inner.contains('\u{7}'),
                "{written:?}"
            );
        }
        assert_eq!(osc777.matches(';').count(), 3);
    }

    #[test]
    fn a_long_body_is_cut() {
        // Arrange
        let body = "w".repeat(MAX_CHARS * 3);

        // Act
        let written = sequence(Mode::Osc777, "tool", &body).unwrap();

        // Assert
        let expected = format!("\u{1b}]777;notify;tool;{}\u{7}", "w".repeat(MAX_CHARS));
        assert_eq!(written, expected);
    }
}
