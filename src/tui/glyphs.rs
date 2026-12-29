// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! How state marks are drawn, by what the terminal supports.

/// What a state mark says. A mark is a second cue next to color, so the state
/// reads the same in mono and for color blind viewers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cue {
    /// A limit is or will be exceeded, or something failed.
    Alert,
    /// A limit is on track to be reached.
    Watch,
    /// All is well.
    Fine,
    /// Not enough data to say.
    Unknown,
}

/// Which glyph set the terminal can draw.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Glyphs {
    /// Plain ASCII, for non-UTF-8, `NO_COLOR` or dumb terminals.
    #[default]
    Off,
    /// UTF-8, and the terminal draws wide symbols one cell wide.
    Narrow,
    /// UTF-8, and the terminal draws wide symbols two cells wide.
    Wide,
}

impl Glyphs {
    /// Picks the mode from the environment values. `width` is an optional
    /// override (`1` or `2`); anything but `1` means two.
    pub fn detect(
        no_color: bool,
        term: Option<&str>,
        locale: [Option<&str>; 3],
        width: Option<&str>,
    ) -> Self {
        let dumb = term.is_some_and(|t| t.eq_ignore_ascii_case("dumb"));
        if no_color || dumb || !utf8(locale) {
            return Self::Off;
        }
        match width.map(str::trim) {
            Some("1") => Self::Narrow,
            _ => Self::Wide,
        }
    }

    /// The mark and a space for `cue`: a symbol on a UTF-8 terminal, an ASCII
    /// character where glyphs are off.
    pub fn mark(self, cue: Cue) -> &'static str {
        match (self, cue) {
            (Self::Off, Cue::Alert) => "! ",
            (Self::Off, Cue::Watch) => "~ ",
            (Self::Off, Cue::Fine) => "+ ",
            (Self::Off, Cue::Unknown) => "? ",
            (_, Cue::Alert) => "\u{25b2} ",
            (_, Cue::Watch) => "\u{25c6} ",
            (_, Cue::Fine) => "\u{25cf} ",
            (_, Cue::Unknown) => "\u{25cb} ",
        }
    }
}

/// The first of `LC_ALL`, `LC_CTYPE`, `LANG` that is set and not empty names
/// the locale; it must say UTF-8.
fn utf8(locale: [Option<&str>; 3]) -> bool {
    locale
        .into_iter()
        .flatten()
        .find(|v| !v.is_empty())
        .is_some_and(|v| {
            let v = v.to_ascii_lowercase();
            v.contains("utf-8") || v.contains("utf8")
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    const UTF8: [Option<&str>; 3] = [None, None, Some("en_US.UTF-8")];
    const CUES: [Cue; 4] = [Cue::Alert, Cue::Watch, Cue::Fine, Cue::Unknown];

    #[test]
    fn given_each_alphabet_when_marking_every_cue_then_the_marks_differ() {
        for glyphs in [Glyphs::Off, Glyphs::Wide] {
            // Arrange
            let marks_of = |g: Glyphs| CUES.map(|c| g.mark(c));

            // Act
            let marks = marks_of(glyphs);

            // Assert
            let unique: std::collections::HashSet<&str> = marks.into_iter().collect();
            assert_eq!(unique.len(), CUES.len(), "{glyphs:?}");
        }
    }

    #[test]
    fn given_the_exact_marks_when_asked_then_off_is_ascii_and_the_others_are_symbols() {
        // Arrange
        let cases = [
            (Cue::Alert, "! ", "\u{25b2} "),
            (Cue::Watch, "~ ", "\u{25c6} "),
            (Cue::Fine, "+ ", "\u{25cf} "),
            (Cue::Unknown, "? ", "\u{25cb} "),
        ];

        for (cue, off, symbol) in cases {
            // Act
            let marks = [
                Glyphs::Off.mark(cue),
                Glyphs::Narrow.mark(cue),
                Glyphs::Wide.mark(cue),
            ];

            // Assert
            assert_eq!(marks, [off, symbol, symbol], "{cue:?}");
        }
    }

    #[test]
    fn given_a_utf8_terminal_when_detected_then_width_picks_narrow_or_wide() {
        // Arrange
        let cases = [
            (None, Glyphs::Wide),
            (Some("1"), Glyphs::Narrow),
            (Some(" 1 "), Glyphs::Narrow),
            (Some("2"), Glyphs::Wide),
        ];

        for (width, want) in cases {
            // Act
            let glyphs = Glyphs::detect(false, Some("xterm"), UTF8, width);

            // Assert
            assert_eq!(glyphs, want, "{width:?}");
        }
    }

    #[test]
    fn given_no_utf8_or_no_color_or_a_dumb_term_when_detected_then_glyphs_are_off() {
        // Arrange
        let latin = [None, None, Some("en_US.ISO-8859-1")];
        let cases = [
            (true, None, UTF8),
            (false, Some("dumb"), UTF8),
            (false, Some("DUMB"), UTF8),
            (false, None, latin),
            (false, None, [None; 3]),
        ];

        for (no_color, term, locale) in cases {
            // Act
            let glyphs = Glyphs::detect(no_color, term, locale, None);

            // Assert
            assert_eq!(glyphs, Glyphs::Off, "{no_color} {term:?} {locale:?}");
        }
    }

    #[test]
    fn given_several_locale_variables_when_detected_then_all_beats_ctype_beats_lang() {
        // Arrange
        let cases = [
            ([Some("C"), None, Some("en_US.UTF-8")], Glyphs::Off),
            ([Some(""), None, Some("en_US.utf8")], Glyphs::Wide),
            ([None, Some("C"), Some("en_US.UTF-8")], Glyphs::Off),
            ([None, Some("en_US.UTF-8"), Some("C")], Glyphs::Wide),
        ];

        for (locale, want) in cases {
            // Act
            let glyphs = Glyphs::detect(false, None, locale, None);

            // Assert
            assert_eq!(glyphs, want, "{locale:?}");
        }
    }

    #[test]
    fn given_no_detection_when_defaulted_then_glyphs_are_off() {
        // Arrange / Act
        let glyphs = Glyphs::default();

        // Assert
        assert_eq!(glyphs, Glyphs::Off);
    }
}
