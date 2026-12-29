// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Colours for a code block: comments, strings, numbers, keywords and the
//! changed lines of a diff. It reads one line at a time and is no parser, so an
//! unusual construct stays plain.

const TAB: &str = "    ";
/// Bidirectional format characters, which can reorder the text around them.
const BIDI: [char; 12] = [
    '\u{61c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}',
    '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
];

/// `text` with each tab as four spaces, and without control characters
/// (category Cc, escape sequences included) and without the bidirectional
/// format characters U+061C, U+200E, U+200F, U+202A to U+202E and U+2066 to
/// U+2069. A transcript may hold the raw output of a program, and none of
/// these may reach the terminal.
pub(crate) fn printable(text: &str) -> String {
    text.replace('\t', TAB)
        .chars()
        .filter(|c| !c.is_control() && !BIDI.contains(c))
        .collect()
}

/// What a piece of text is, which decides how it is drawn.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// Plain text.
    Text,
    /// Bold text.
    Strong,
    /// Italic text.
    Emphasis,
    /// Crossed out text.
    Struck,
    /// Inline code.
    Code,
    /// A heading.
    Heading,
    /// Marks around the text: list bullets, quote bars, table rules, addresses.
    Quiet,
    /// A keyword of code.
    Keyword,
    /// A quoted string of code.
    Str,
    /// A number of code.
    Number,
    /// A comment of code.
    Comment,
    /// A line a diff adds.
    Added,
    /// A line a diff removes.
    Removed,
}

/// A run of text of one kind.
pub type Piece = (Kind, String);

const SLASH_LANGS: &[&str] = &[
    "rust",
    "rs",
    "js",
    "jsx",
    "javascript",
    "ts",
    "tsx",
    "typescript",
    "go",
    "java",
    "c",
    "cpp",
    "c++",
    "h",
    "cs",
    "swift",
    "kotlin",
    "scala",
    "php",
    "jsonc",
    "proto",
];
const HASH_LANGS: &[&str] = &[
    "sh",
    "bash",
    "zsh",
    "shell",
    "python",
    "py",
    "ruby",
    "rb",
    "toml",
    "yaml",
    "yml",
    "nix",
    "dockerfile",
    "make",
    "makefile",
    "r",
    "perl",
];
const DASH_LANGS: &[&str] = &["sql", "lua", "haskell", "hs"];
const DATA_LANGS: &[&str] = &["json"];
const DIFF_LANGS: &[&str] = &["diff", "patch"];
const RUST_LANGS: &[&str] = &["rust", "rs"];

const SLASH_WORDS: &str = "as async await break case catch chan class const continue crate \
    default defer do dyn else enum export extends false final finally fn for from func \
    function go if impl implements import in interface let loop match mod move mut new nil \
    null override package private protected pub public ref return self Self static struct \
    super switch this throw trait true try type typeof undefined unsafe use var void where \
    while yield";
const HASH_WORDS: &str = "and as assert async await break case class continue def del do done \
    elif else end esac except export false False fi finally for from function global if import \
    in is lambda let local module None not null or pass raise return then true True try while \
    with yield";
const DASH_WORDS: &str = "and as by case create delete desc distinct drop else end from group \
    having in insert into is join left like limit local not null on or order outer return \
    select set table then union update values when where with";

const BLOCK_OPEN: &str = "/*";
const BLOCK_CLOSE: &str = "*/";
/// The longest quoted text in Rust that is a character and not a lifetime.
const RUST_CHAR: usize = 4;

/// The highlighter of one code block, which remembers an open block comment.
pub struct Highlighter {
    lang: String,
    in_comment: bool,
}

impl Highlighter {
    /// Starts a block in `lang`, the first word of a fence info string such as
    /// `rust,ignore`. An unknown language leaves every line plain.
    pub fn new(lang: &str) -> Highlighter {
        let lang = lang
            .split(|c: char| c.is_whitespace() || c == ',')
            .next()
            .unwrap_or_default();
        Highlighter {
            lang: lang.to_ascii_lowercase(),
            in_comment: false,
        }
    }

    fn is(&self, langs: &[&str]) -> bool {
        langs.contains(&self.lang.as_str())
    }

    /// The pieces of the next line of the block, each of one [`Kind`]. The
    /// line first loses what [`printable`] removes: control characters and
    /// bidirectional format characters, and its tabs become spaces.
    pub fn line(&mut self, line: &str) -> Vec<Piece> {
        let clean = printable(line);
        let line = clean.as_str();
        if self.is(DIFF_LANGS) {
            let kind = match line.chars().next() {
                Some('+') => Kind::Added,
                Some('-') => Kind::Removed,
                Some('@') => Kind::Comment,
                _ => Kind::Text,
            };
            return vec![(kind, line.to_string())];
        }
        let (comment, words, block) = if self.is(SLASH_LANGS) {
            (Some("//"), SLASH_WORDS, true)
        } else if self.is(HASH_LANGS) {
            (Some("#"), HASH_WORDS, false)
        } else if self.is(DASH_LANGS) {
            (Some("--"), DASH_WORDS, false)
        } else if self.is(DATA_LANGS) {
            (None, HASH_WORDS, false)
        } else {
            return vec![(Kind::Text, line.to_string())];
        };
        let mut out: Vec<Piece> = Vec::new();
        let mut rest = line;
        while let Some(first) = rest.chars().next() {
            let (kind, len) = if self.in_comment {
                let end = rest.find(BLOCK_CLOSE).map(|at| at + BLOCK_CLOSE.len());
                self.in_comment = end.is_none();
                (Kind::Comment, end.unwrap_or(rest.len()))
            } else if block && rest.starts_with(BLOCK_OPEN) {
                self.in_comment = true;
                (Kind::Comment, BLOCK_OPEN.len())
            } else if comment.is_some_and(|c| rest.starts_with(c))
                // A `#` inside a word, as in `${#name}`, starts no comment.
                && (first != '#' || line[..line.len() - rest.len()].ends_with([' ', '\t'])
                    || rest.len() == line.len())
            {
                (Kind::Comment, rest.len())
            } else if let Some(len) = self.quoted(rest) {
                (Kind::Str, len)
            } else if first.is_alphanumeric() || first == '_' {
                let len = rest
                    .find(|c: char| !(c.is_alphanumeric() || c == '_'))
                    .unwrap_or(rest.len());
                let word = &rest[..len];
                let lower = word.to_ascii_lowercase();
                let keyword = words
                    .split_whitespace()
                    .any(|w| w == word || (self.is(DASH_LANGS) && w == lower));
                let kind = if first.is_ascii_digit() {
                    Kind::Number
                } else if keyword {
                    Kind::Keyword
                } else {
                    Kind::Text
                };
                (kind, len)
            } else {
                (Kind::Text, first.len_utf8())
            };
            let (part, tail) = rest.split_at(len);
            match out.last_mut() {
                Some((last, text)) if *last == kind => text.push_str(part),
                _ => out.push((kind, part.to_string())),
            }
            rest = tail;
        }
        out
    }

    /// The bytes of the quoted text `rest` starts with, when it closes on this line.
    fn quoted(&self, rest: &str) -> Option<usize> {
        let quote = rest
            .chars()
            .next()
            .filter(|c| matches!(c, '"' | '\'' | '`'))?;
        let mut escaped = false;
        let (at, _) = rest.char_indices().skip(1).find(|(_, c)| {
            let closes = *c == quote && !escaped;
            escaped = *c == '\\' && !escaped;
            closes
        })?;
        let len = at + quote.len_utf8();
        let lifetime = quote == '\'' && self.is(RUST_LANGS) && len > RUST_CHAR;
        (!lifetime).then_some(len)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kinds(lang: &str, line: &str) -> Vec<Piece> {
        Highlighter::new(lang)
            .line(line)
            .into_iter()
            .filter(|(kind, _)| *kind != Kind::Text)
            .collect()
    }

    fn found(kind: Kind, text: &str) -> Piece {
        (kind, text.to_string())
    }

    #[test]
    fn given_a_rust_line_when_highlighted_then_words_strings_numbers_and_comment_are_coloured() {
        // Arrange
        let line = r#"let a: &'a str = f("x\"y", 42); // why"#;

        // Act
        let pieces = kinds("rust", line);

        // Assert
        assert_eq!(
            pieces,
            [
                found(Kind::Keyword, "let"),
                found(Kind::Str, r#""x\"y""#),
                found(Kind::Number, "42"),
                found(Kind::Comment, "// why"),
            ]
        );
    }

    #[test]
    fn given_a_hash_inside_a_shell_word_when_highlighted_then_it_starts_no_comment() {
        // Arrange
        let line = "echo ${#name} # count";

        // Act
        let pieces = kinds("bash", line);

        // Assert
        assert_eq!(pieces, [found(Kind::Comment, "# count")]);
    }

    #[test]
    fn given_an_upper_case_language_and_keyword_when_highlighted_then_sql_matches() {
        // Arrange
        let (lang, line) = ("SQL", "SELECT 1 -- one");

        // Act
        let pieces = kinds(lang, line);

        // Assert
        assert_eq!(
            pieces,
            [
                found(Kind::Keyword, "SELECT"),
                found(Kind::Number, "1"),
                found(Kind::Comment, "-- one"),
            ]
        );
    }

    #[test]
    fn given_a_block_comment_when_it_spans_lines_then_the_next_line_continues_it() {
        // Arrange
        let mut c = Highlighter::new("c");
        c.line("/* open");

        // Act
        let pieces = c.line("still */ return");

        // Assert
        assert_eq!(
            pieces,
            [
                found(Kind::Comment, "still */"),
                found(Kind::Text, " "),
                found(Kind::Keyword, "return"),
            ]
        );
    }

    #[test]
    fn given_diff_lines_when_highlighted_then_whole_lines_take_one_kind() {
        // Arrange
        let cases = [
            ("+a", Kind::Added),
            ("-a", Kind::Removed),
            ("@@ -1 +1 @@", Kind::Comment),
            (" a", Kind::Text),
        ];

        for (line, kind) in cases {
            // Act
            let pieces = Highlighter::new("diff").line(line);

            // Assert
            assert_eq!(pieces, [found(kind, line)], "{line}");
        }
    }

    #[test]
    fn given_an_unknown_language_when_highlighted_then_the_line_stays_text() {
        // Arrange
        let mut plain = Highlighter::new("");

        // Act
        let pieces = plain.line("let x = 1");

        // Assert
        assert_eq!(pieces, [found(Kind::Text, "let x = 1")]);
    }

    #[test]
    fn given_an_empty_line_when_highlighted_then_a_known_language_gives_no_pieces() {
        // Arrange
        let mut rust = Highlighter::new("rust");
        let mut plain = Highlighter::new("");

        // Act
        let (known, unknown) = (rust.line(""), plain.line(""));

        // Assert
        assert_eq!(known, []);
        assert_eq!(unknown, [found(Kind::Text, "")]);
    }

    #[test]
    fn given_a_language_with_attributes_when_created_then_only_the_first_word_counts() {
        // Arrange
        let mut rust = Highlighter::new("Rust,ignore");

        // Act
        let pieces = rust.line("fn");

        // Assert
        assert_eq!(pieces, [found(Kind::Keyword, "fn")]);
    }

    #[test]
    fn given_controls_in_a_line_when_highlighted_then_none_stays() {
        for lang in ["rust", "diff", ""] {
            // Arrange
            let mut highlighter = Highlighter::new(lang);

            // Act
            let pieces = highlighter.line("\u{1b}[31mx\u{202E}y");

            // Assert
            let shown: String = pieces.iter().map(|(_, t)| t.as_str()).collect();
            assert!(!shown.contains(['\u{1b}', '\u{202E}']), "{lang}: {shown:?}");
        }
    }
}
