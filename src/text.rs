// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Text made safe to draw, and measured in the columns a terminal gives it.

use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

const TAB: &str = "    ";
const CUT_MARK: char = '~';
const REPLACEMENT: char = '\u{fffd}';
const ZERO_WIDTH_NON_JOINER: char = '\u{200c}';
const ZERO_WIDTH_JOINER: char = '\u{200d}';

/// Non-ASCII punctuation and symbols that are safe to draw.
const SAFE_RANGES: [(char, char); 5] = [
    ('\u{00A1}', '\u{00AC}'),
    ('\u{00AE}', '\u{00BF}'),
    ('\u{2010}', '\u{2027}'),
    ('\u{2030}', '\u{205E}'),
    ('\u{2190}', '\u{27BF}'),
];

/// Only printable text is drawn. Everything else, including control, format,
/// bidi, zero width and tag characters, becomes a visible replacement.
fn is_printable(c: char) -> bool {
    c.is_ascii_graphic()
        || c == ' '
        || (!c.is_ascii()
            && (c.is_alphanumeric() || SAFE_RANGES.iter().any(|(a, b)| (*a..=*b).contains(&c))))
}

/// What a paste holds once it is safe to show and send.
#[derive(Debug, PartialEq, Eq)]
pub struct Cleaned {
    /// The text that is left.
    pub text: String,
    /// How many characters that draw nothing were taken out.
    pub invisible: usize,
}

/// Whether `ch` draws nothing but changes what a reader or a model sees: zero
/// width space and direction marks and overrides, the byte order mark, the soft
/// hyphen, the fillers and the tag characters. The joiners are judged by what
/// surrounds them, see [`is_joiner`].
fn is_invisible(ch: char) -> bool {
    matches!(
        ch,
        '\u{ad}'
            | '\u{61c}'
            | '\u{115f}'
            | '\u{1160}'
            | '\u{180e}'
            | '\u{200b}'
            | '\u{200e}'..='\u{200f}'
            | '\u{202a}'..='\u{202e}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{2069}'
            | '\u{3164}'
            | '\u{feff}'
            | '\u{ffa0}'
            | '\u{e0000}'..='\u{e007f}'
    )
}

/// The zero width joiner and non-joiner, which emoji sequences and some scripts need.
fn is_joiner(ch: char) -> bool {
    ch == ZERO_WIDTH_JOINER || ch == ZERO_WIDTH_NON_JOINER
}

/// Whether `ch` shows as itself, so a joiner next to it has something to join.
fn is_shown(ch: char) -> bool {
    !(ch.is_whitespace() || ch.is_control() || is_invisible(ch) || is_joiner(ch))
}

fn scrub(text: &str, tab: &str, newline: &str) -> Cleaned {
    let unified = text.replace("\r\n", "\n").replace('\r', "\n");
    let chars: Vec<char> = unified.chars().collect();
    let mut text = String::with_capacity(unified.len());
    let mut invisible = 0;
    for (at, &ch) in chars.iter().enumerate() {
        match ch {
            '\n' | '\u{2028}' | '\u{2029}' => text.push_str(newline),
            '\t' => text.push_str(tab),
            ch if is_joiner(ch) => {
                let between = at > 0
                    && chars.get(at + 1).is_some_and(|next| is_shown(*next))
                    && is_shown(chars[at - 1]);
                if between {
                    text.push(ch);
                } else {
                    invisible += 1;
                }
            }
            ch if is_invisible(ch) => invisible += 1,
            ch if ch.is_control() => {}
            ch => text.push(ch),
        }
    }
    Cleaned { text, invisible }
}

fn without_end(mut cleaned: Cleaned) -> Cleaned {
    let end = cleaned.text.trim_end_matches('\n').len();
    cleaned.text.truncate(end);
    cleaned
}

/// Makes pasted text fit a text field: every line break becomes a newline, tabs
/// become spaces, other control characters and invisible ones are dropped, and
/// the newlines at the end go, so the paste cannot submit by itself. A joiner
/// stays when it sits between two shown characters, as in an emoji sequence or
/// a Persian word, and goes anywhere else.
#[must_use]
pub fn clean_paste(pasted: &str) -> Cleaned {
    without_end(scrub(pasted, TAB, "\n"))
}

/// [`clean_paste`] for the text of a file, where a tab stays a tab.
#[must_use]
pub fn clean_paste_for_file(pasted: &str) -> Cleaned {
    without_end(scrub(pasted, "\t", "\n"))
}

/// `text` as one line that is safe to draw: each tab becomes four spaces, and
/// line breaks, other control characters (escape sequences included) and
/// characters that draw nothing go. A transcript may hold the raw output of a
/// program, and none of these may reach the terminal.
#[must_use]
pub fn printable(text: &str) -> String {
    if text.bytes().all(|byte| matches!(byte, b' '..=b'~')) {
        return text.to_owned();
    }
    scrub(text, TAB, "").text
}

/// `text` with every character that is not plainly visible shown as U+FFFD, for
/// text a user decides on, where a removed character must leave a trace. It
/// stops after `max` characters; the flag says whether it did.
#[must_use]
pub fn mark_unprintable(text: &str, max: usize) -> (String, bool) {
    let shown = text
        .chars()
        .take(max)
        .map(|c| if is_printable(c) { c } else { REPLACEMENT })
        .collect();
    (shown, text.chars().nth(max).is_some())
}

/// The columns `text` takes on screen.
#[must_use]
pub fn columns(text: &str) -> usize {
    text.width()
}

/// Cuts `text` to `width` columns, ending with `~` when it was cut. A wide
/// character that does not fit whole goes.
#[must_use]
pub fn fit(text: &str, width: usize) -> String {
    if columns(text) <= width {
        return text.to_owned();
    }
    if width == 0 {
        return String::new();
    }
    let mut used = 0;
    let mut out: String = text
        .graphemes(true)
        .take_while(|cluster| {
            used += cluster.width();
            used < width
        })
        .collect();
    out.push(CUT_MARK);
    out
}

/// Splits `text` into rows of at most `width` columns, in the middle of a word
/// where it has to, so no character is hidden. A character wider than `width`
/// gets a row of its own.
#[must_use]
pub fn break_rows(text: &str, width: usize) -> Vec<String> {
    let mut rows = Vec::new();
    for line in text.split('\n') {
        let (mut row, mut used) = (String::new(), 0);
        for cluster in line.graphemes(true) {
            let wide = cluster.width();
            if used + wide > width && !row.is_empty() {
                rows.push(std::mem::take(&mut row));
                used = 0;
            }
            row.push_str(cluster);
            used += wide;
        }
        rows.push(row);
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn line_breaks_become_newlines_and_tabs_become_spaces() {
        // Arrange
        let pasted = "one\ntwo\r\nthree\rfour\tfive";

        // Act
        let cleaned = clean_paste(pasted);

        // Assert
        assert_eq!(cleaned.text, "one\ntwo\nthree\nfour    five");
        assert_eq!(cleaned.invisible, 0);
    }

    #[test]
    fn newlines_at_the_end_are_dropped_so_a_paste_never_submits() {
        // Arrange / Act
        let cleaned = clean_paste("first\nsecond\n\r\n");

        // Assert
        assert_eq!(cleaned.text, "first\nsecond");
    }

    #[test]
    fn control_characters_are_dropped() {
        // Arrange / Act
        let cleaned = clean_paste("a\x1b[31mb\x07\u{9b}c\x7f");

        // Assert
        assert_eq!(cleaned.text, "a[31mbc");
        assert_eq!(cleaned.invisible, 0);
    }

    #[test]
    fn invisible_characters_are_dropped_and_counted() {
        // Arrange
        let pasted = "ig\u{200b}nore\u{202e} this\u{feff}\u{e0041}\u{ad}";

        // Act
        let cleaned = clean_paste(pasted);

        // Assert
        assert_eq!(cleaned.text, "ignore this");
        assert_eq!(cleaned.invisible, 5);
    }

    #[test]
    fn visible_non_ascii_text_stays() {
        // Arrange
        let pasted = "caf\u{e9} \u{4e2d}\u{6587} \u{1f600}";

        // Act
        let cleaned = clean_paste(pasted);

        // Assert
        assert_eq!(cleaned.text, pasted);
        assert_eq!(cleaned.invisible, 0);
    }

    #[test]
    fn a_joiner_between_letters_or_emoji_stays_and_a_hidden_run_goes() {
        // Arrange
        let family = "\u{1f468}\u{200d}\u{1f469}\u{200d}\u{1f467}";
        let persian = "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}";
        let hidden = "a\u{200d}\u{200c}\u{200d}b";
        let edges = " \u{200d}x\u{200c} y";

        // Act
        let (family, persian, hidden, edges) = (
            clean_paste(family),
            clean_paste(persian),
            clean_paste(hidden),
            clean_paste(edges),
        );

        // Assert
        assert_eq!(family.invisible, 0);
        assert_eq!(persian.invisible, 0);
        assert_eq!(
            persian.text,
            "\u{645}\u{6cc}\u{200c}\u{62e}\u{648}\u{627}\u{647}\u{645}"
        );
        assert_eq!((hidden.text.as_str(), hidden.invisible), ("ab", 3));
        assert_eq!((edges.text.as_str(), edges.invisible), (" x y", 2));
    }

    #[test]
    fn fillers_and_the_arabic_letter_mark_are_invisible_and_line_separators_are_newlines() {
        // Arrange
        let pasted = "a\u{61c}b\u{3164}c\u{ffa0}d\u{115f}e\u{1160}f\u{180e}g\u{2028}h\u{2029}i";

        // Act
        let cleaned = clean_paste(pasted);

        // Assert
        assert_eq!(cleaned.text, "abcdefg\nh\ni");
        assert_eq!(cleaned.invisible, 6);
    }

    #[test]
    fn the_file_text_keeps_its_tabs() {
        // Arrange
        let pasted = "all:\r\n\tcc -o x\u{200b} x.c\r\n";

        // Act
        let cleaned = clean_paste_for_file(pasted);

        // Assert
        assert_eq!(cleaned.text, "all:\n\tcc -o x x.c");
        assert_eq!(cleaned.invisible, 1);
    }

    #[test]
    fn a_line_to_draw_loses_breaks_escapes_and_hidden_characters() {
        // Act / Assert
        assert_eq!(printable("plain ~ text"), "plain ~ text");
        assert_eq!(printable("a\tb\r\nc\u{2028}d"), "a    bcd");
        assert_eq!(printable("x\u{1b}[2J\u{200b}y\u{202e}\u{feff}"), "x[2Jy");
        let family = "\u{1f468}\u{200d}\u{1f469}";
        assert_eq!(printable(family), family);
    }

    #[test]
    fn text_to_decide_on_shows_a_mark_for_each_hidden_character() {
        // Act
        let (shown, cut) = mark_unprintable("rm\u{200b} \u{202e}x\n\u{e9}\u{4e2d}", 100);

        // Assert
        assert_eq!(shown, "rm\u{fffd} \u{fffd}x\u{fffd}\u{e9}\u{4e2d}");
        assert!(!cut);
        assert_eq!(mark_unprintable("abc", 2), ("ab".to_owned(), true));
        assert_eq!(mark_unprintable("abc", 3), ("abc".to_owned(), false));
    }

    #[test]
    fn a_cut_text_never_takes_more_columns_than_it_got() {
        // (text, width, want)
        let cases = [
            ("abc", 3, "abc"),
            ("abcd", 3, "ab~"),
            ("\u{4e2d}\u{6587}\u{5b57}", 6, "\u{4e2d}\u{6587}\u{5b57}"),
            ("\u{4e2d}\u{6587}\u{5b57}", 5, "\u{4e2d}\u{6587}~"),
            ("\u{4e2d}\u{6587}\u{5b57}", 4, "\u{4e2d}~"),
            ("\u{4e2d}\u{6587}", 1, "~"),
            ("abc", 0, ""),
        ];
        for (text, width, want) in cases {
            // Act
            let got = fit(text, width);

            // Assert
            assert_eq!(got, want, "{text} in {width}");
            assert!(columns(&got) <= width, "{text} in {width}");
        }
    }

    #[test]
    fn broken_rows_hold_every_character_and_keep_line_breaks() {
        // Act / Assert
        assert_eq!(break_rows("abcde", 2), ["ab", "cd", "e"]);
        assert_eq!(break_rows("a\u{4e2d}b", 2), ["a", "\u{4e2d}", "b"]);
        assert_eq!(break_rows("ab\n\nc", 9), ["ab", "", "c"]);
        assert_eq!(break_rows("\u{4e2d}x", 0), ["\u{4e2d}", "x"]);
    }
}
