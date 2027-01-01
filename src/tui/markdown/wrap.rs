// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Cutting styled text into rows that fit a width, with escape sequences
//! and other control characters removed.

use ratatui::text::Span;

use super::Row;
use crate::highlight::{Kind, Piece};
use crate::text::printable;

pub(super) fn width_of(text: &str) -> usize {
    Span::raw(text).width()
}

pub(super) fn row_width(row: &[Piece]) -> usize {
    row.iter().map(|(_, t)| width_of(t)).sum()
}

pub(super) fn push(row: &mut Row, kind: Kind, text: &str) {
    match row.last_mut() {
        Some((last, t)) if *last == kind => t.push_str(text),
        _ if text.is_empty() => {}
        _ => row.push((kind, text.to_string())),
    }
}

pub(super) fn trim_end(mut row: Row) -> Row {
    while let Some((_, text)) = row.last_mut() {
        text.truncate(text.trim_end().len());
        if !text.is_empty() {
            break;
        }
        row.pop();
    }
    row
}

/// Cuts `pieces` into rows of at most `width` columns, between words where it
/// can. The first row starts with `first` and the others with `rest`, unless a
/// prefix takes half the width or more. A width of 0 counts as 1. Text and
/// prefixes lose what [`printable`] removes: control characters, escape
/// sequences included, and bidirectional format characters.
pub fn wrap(pieces: &[Piece], first: &[Piece], rest: &[Piece], width: usize) -> Vec<Row> {
    let width = width.max(1);
    let fits = |prefix: &[Piece]| {
        let clean: Vec<Piece> = prefix.iter().map(|(k, t)| (*k, printable(t))).collect();
        if row_width(&clean) * 2 < width {
            clean
        } else {
            Vec::new()
        }
    };
    let (first, rest) = (fits(first), fits(rest));
    // A word may change style inside, such as `code` before a full stop.
    let mut words: Vec<Row> = vec![Vec::new()];
    for (kind, text) in pieces {
        for part in text.split_inclusive(' ') {
            if let Some(word) = words.last_mut() {
                push(word, *kind, &printable(part));
            }
            if part.ends_with(' ') {
                words.push(Vec::new());
            }
        }
    }
    let mut out = Vec::new();
    let mut used = row_width(&first);
    let mut row = first;
    let mut start = used;
    for word in words {
        let cells = row_width(&trim_end(word.clone()));
        if used + cells > width && used > start {
            out.push(trim_end(std::mem::replace(&mut row, rest.clone())));
            used = row_width(&rest);
            start = used;
        }
        if used + cells <= width {
            used += row_width(&word);
            for (kind, text) in word {
                push(&mut row, kind, &text);
            }
            continue;
        }
        // A word longer than a row, such as a path or an address.
        for (kind, text) in word {
            for c in text.chars() {
                let mut bytes = [0; 4];
                let c = c.encode_utf8(&mut bytes);
                if used + width_of(c) > width && used > start {
                    out.push(std::mem::replace(&mut row, rest.clone()));
                    used = row_width(&rest);
                    start = used;
                }
                push(&mut row, kind, c);
                used += width_of(c);
            }
        }
    }
    out.push(trim_end(row));
    out
}

/// Cuts a line of code at `width`, keeping every space.
pub(super) fn cut(pieces: &[Piece], prefix: &[Piece], width: usize) -> Vec<Row> {
    let mut out = Vec::new();
    let mut row = prefix.to_vec();
    let mut used = row_width(prefix);
    let start = used;
    for (kind, text) in pieces {
        for c in text.chars() {
            let mut bytes = [0; 4];
            let c = c.encode_utf8(&mut bytes);
            if used + width_of(c) > width && used > start {
                out.push(std::mem::replace(&mut row, prefix.to_vec()));
                used = start;
            }
            push(&mut row, *kind, c);
            used += width_of(c);
        }
    }
    out.push(row);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(line: &str, width: usize) -> Vec<String> {
        wrap(&[(Kind::Text, line.to_string())], &[], &[], width)
            .iter()
            .map(|r| r.iter().map(|(_, t)| t.as_str()).collect())
            .collect()
    }

    #[test]
    fn given_words_when_wrapped_then_rows_break_between_words() {
        // Arrange
        let line = "one two three";

        // Act
        let out = plain(line, 8);

        // Assert
        assert_eq!(out, ["one two", "three"]);
    }

    #[test]
    fn given_a_word_longer_than_the_width_when_wrapped_then_it_is_cut() {
        // Arrange
        let line = "abcdefghij";

        // Act
        let out = plain(line, 4);

        // Assert
        assert_eq!(out, ["abcd", "efgh", "ij"]);
    }

    #[test]
    fn given_empty_text_when_wrapped_then_one_empty_row_comes_back() {
        // Arrange
        let line = "";

        // Act
        let out = wrap(&[(Kind::Text, line.to_string())], &[], &[], 4);

        // Assert
        assert_eq!(out, [Vec::<Piece>::new()]);
    }

    #[test]
    fn given_a_width_of_zero_or_one_when_wrapped_then_one_column_is_used() {
        for width in [0, 1] {
            // Arrange
            let line = "ab c";

            // Act
            let out = plain(line, width);

            // Assert
            assert_eq!(out, ["a", "b", "", "c"], "{width}");
        }
    }

    #[test]
    fn given_wide_characters_when_wrapped_then_no_row_passes_the_width() {
        for width in 1..12 {
            // Arrange
            let line = "ab \u{4f60}\u{597d}\u{4f60} a/very/long/path x";

            // Act
            let out = plain(line, width);

            // Assert
            for row in out {
                assert!(width_of(&row) <= width.max(2), "{width}: {row:?}");
            }
        }
    }

    #[test]
    fn given_a_first_and_a_rest_prefix_when_wrapped_then_each_row_starts_with_its_own() {
        // Arrange
        let text = [(Kind::Text, "aa bb cc".to_string())];
        let first = [(Kind::Quiet, "- ".to_string())];
        let rest = [(Kind::Text, "  ".to_string())];

        // Act
        let out = wrap(&text, &first, &rest, 8);

        // Assert
        assert_eq!(
            out,
            [
                vec![
                    (Kind::Quiet, "- ".to_string()),
                    (Kind::Text, "aa bb".to_string())
                ],
                vec![(Kind::Text, "  cc".to_string())],
            ]
        );
    }

    #[test]
    fn given_escape_and_control_characters_when_wrapped_then_none_reaches_a_row() {
        // Arrange
        let cases = [
            ("\u{1b}[31mred\u{1b}[0m", "[31mred[0m"),
            ("\u{1b}]8;;http://x\u{7}", "]8;;http://x"),
            ("\u{1b}[31mred\u{7}\tx", "[31mred    x"),
            ("a\u{9b}b\u{0}c\r", "abc"),
        ];

        for (input, expected) in cases {
            // Act
            let out = plain(input, 40);

            // Assert
            assert_eq!(out, [expected], "{input:?}");
            assert!(!out[0].chars().any(char::is_control), "{input:?}");
        }
    }

    #[test]
    fn given_prefixes_with_controls_when_wrapped_then_rows_hold_none() {
        // Arrange
        let text = [(Kind::Text, "aa".to_string())];
        let first = [(Kind::Quiet, "\u{1b}[31m-\u{202E} ".to_string())];
        let rest = [(Kind::Quiet, "\u{1b}\u{2067}  ".to_string())];

        // Act
        let out = wrap(&text, &first, &rest, 20);

        // Assert
        let shown: String = out.iter().flatten().flat_map(|(_, t)| t.chars()).collect();
        assert!(
            !shown.contains(['\u{1b}', '\u{202E}', '\u{2067}']),
            "{shown:?}"
        );
        assert!(shown.starts_with("[31m- aa"), "{shown:?}");
    }
}
