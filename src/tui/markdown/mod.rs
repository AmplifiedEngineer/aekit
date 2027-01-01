// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The Markdown of a message, cut into rows of styled pieces that fit a width.
//! A line break stays a line break, and HTML tags stay on the screen as text.

use pulldown_cmark::{CodeBlockKind, Event, Options, Parser, Tag, TagEnd};

use crate::highlight::{Highlighter, Kind, Piece};
use crate::text::printable;

mod style;
mod table;
mod wrap;

pub use style::style;
pub use wrap::wrap;

use table::{table, RULE};
use wrap::{cut, push, row_width, width_of};

/// One row of the screen.
pub type Row = Vec<Piece>;

const CODE_INDENT: &str = "  ";
const QUOTE_BAR: &str = "\u{2502} ";
const BULLET: &str = "\u{2022} ";
/// The language of a fenced block that is drawn as a chart.
const MERMAID: &str = "mermaid";

#[derive(Default)]
struct Builder {
    width: usize,
    out: Vec<Row>,
    /// The inline text of the block being read.
    text: Row,
    styles: Vec<Kind>,
    quotes: usize,
    /// The number of the next item of each open list, `None` for bullets.
    lists: Vec<Option<u64>>,
    /// The mark of an item whose first row is still to come.
    marker: Option<String>,
    /// The columns of the marks of the open items.
    indents: Vec<usize>,
    code: Option<Highlighter>,
    /// The source of a Mermaid block that is being read.
    chart: Option<String>,
    table: Option<Vec<Vec<Row>>>,
    link: Option<(String, String)>,
}

impl Builder {
    /// The quote bars and the indent in front of a row.
    fn prefix(&self, marker: Option<&str>) -> Row {
        let mut row = Vec::new();
        push(&mut row, Kind::Quiet, &QUOTE_BAR.repeat(self.quotes));
        let indent: usize = self.indents.iter().sum();
        match marker {
            Some(mark) => {
                let outer = indent.saturating_sub(width_of(mark));
                push(&mut row, Kind::Text, &" ".repeat(outer));
                push(&mut row, Kind::Quiet, mark);
            }
            None => push(&mut row, Kind::Text, &" ".repeat(indent)),
        }
        row
    }

    fn flush(&mut self) {
        if self.table.is_some() || (self.text.is_empty() && self.marker.is_none()) {
            return;
        }
        let marker = self.marker.take();
        let first = self.prefix(marker.as_deref());
        let rest = self.prefix(None);
        let text = std::mem::take(&mut self.text);
        self.out.extend(wrap(&text, &first, &rest, self.width));
    }

    /// Ends the text before a new block and leaves a blank row between blocks
    /// outside a list.
    fn block(&mut self) {
        self.flush();
        if self.lists.is_empty() && self.out.last().is_some_and(|r| !r.is_empty()) {
            self.out.push(Vec::new());
        }
    }

    fn add(&mut self, kind: Option<Kind>, text: &str) {
        if let Some((_, shown)) = &mut self.link {
            shown.push_str(text);
        }
        let kind = kind
            .or_else(|| self.styles.last().copied())
            .unwrap_or(Kind::Text);
        push(&mut self.text, kind, text);
    }

    fn code_line(&mut self, line: &str) {
        let Some(highlighter) = &mut self.code else {
            return;
        };
        let pieces = highlighter.line(&printable(line));
        let mut prefix = self.prefix(None);
        push(&mut prefix, Kind::Text, CODE_INDENT);
        self.out.extend(cut(&pieces, &prefix, self.width));
    }

    /// Draws a Mermaid chart, or shows its source when it cannot be drawn or
    /// does not fit.
    fn chart(&mut self, source: &str) {
        let mut prefix = self.prefix(None);
        push(&mut prefix, Kind::Text, CODE_INDENT);
        let room = self.width.saturating_sub(row_width(&prefix));
        let drawn = draw_chart(source, room);
        for line in drawn.as_deref().unwrap_or(source).trim_end().lines() {
            let text = printable(line.trim_end());
            self.out
                .extend(cut(&[(Kind::Text, text)], &prefix, self.width));
        }
    }

    fn start(&mut self, tag: Tag<'_>) {
        match tag {
            Tag::Paragraph => {
                // The first paragraph of an item goes on the row of its mark.
                if self.marker.is_none() {
                    self.block();
                }
            }
            Tag::Heading { .. } => {
                self.block();
                self.styles.push(Kind::Heading);
            }
            Tag::CodeBlock(kind) => {
                self.block();
                let lang = match &kind {
                    CodeBlockKind::Fenced(lang) => lang.as_ref(),
                    CodeBlockKind::Indented => "",
                };
                if lang.trim() == MERMAID {
                    self.chart = Some(String::new());
                } else {
                    self.code = Some(Highlighter::new(lang));
                }
            }
            Tag::BlockQuote(_) => {
                self.block();
                self.quotes += 1;
            }
            Tag::List(from) => {
                self.block();
                self.lists.push(from);
            }
            Tag::Item => {
                self.flush();
                let mark = match self.lists.last_mut() {
                    Some(Some(n)) => {
                        let mark = format!("{n}. ");
                        *n += 1;
                        mark
                    }
                    _ => BULLET.to_string(),
                };
                self.indents.push(width_of(&mark));
                self.marker = Some(mark);
            }
            Tag::Table(_) => {
                self.block();
                self.table = Some(Vec::new());
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some(table) = &mut self.table {
                    table.push(Vec::new());
                }
            }
            Tag::Emphasis => self.styles.push(Kind::Emphasis),
            Tag::Strong => self.styles.push(Kind::Strong),
            Tag::Strikethrough => self.styles.push(Kind::Struck),
            Tag::Link { dest_url, .. } | Tag::Image { dest_url, .. } => {
                self.link = Some((dest_url.to_string(), String::new()));
            }
            Tag::HtmlBlock => self.block(),
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph => self.flush(),
            TagEnd::Heading(_) => {
                self.flush();
                self.styles.pop();
            }
            TagEnd::CodeBlock => {
                self.code = None;
                if let Some(source) = self.chart.take() {
                    self.chart(&source);
                }
            }
            TagEnd::BlockQuote(_) => {
                self.flush();
                self.quotes = self.quotes.saturating_sub(1);
            }
            TagEnd::List(_) => {
                self.flush();
                self.lists.pop();
            }
            TagEnd::Item => {
                self.flush();
                self.indents.pop();
            }
            TagEnd::TableCell => {
                let cell = std::mem::take(&mut self.text);
                if let Some(row) = self.table.as_mut().and_then(|t| t.last_mut()) {
                    row.push(cell);
                }
            }
            TagEnd::Table => {
                if let Some(cells) = self.table.take() {
                    let prefix = self.prefix(None);
                    self.out.extend(table(&cells, &prefix, self.width));
                }
            }
            TagEnd::Emphasis | TagEnd::Strong | TagEnd::Strikethrough => {
                self.styles.pop();
            }
            TagEnd::Link | TagEnd::Image => {
                if let Some((url, shown)) = self.link.take() {
                    if url != shown && !url.is_empty() {
                        self.add(Some(Kind::Quiet), &format!(" ({url})"));
                    }
                }
            }
            _ => {}
        }
    }

    fn event(&mut self, event: Event<'_>) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) if self.chart.is_some() => {
                if let Some(chart) = &mut self.chart {
                    chart.push_str(&text);
                }
            }
            Event::Text(text) if self.code.is_some() => {
                for line in text.lines() {
                    self.code_line(line);
                }
            }
            Event::Text(text) | Event::InlineHtml(text) => self.add(None, &text),
            Event::Code(text) => self.add(Some(Kind::Code), &text),
            Event::Html(html) => {
                for line in html.lines() {
                    self.add(None, line);
                    self.flush();
                }
            }
            Event::SoftBreak | Event::HardBreak => {
                if self.table.is_none() {
                    self.flush();
                }
            }
            Event::Rule => {
                self.block();
                let line = RULE.to_string().repeat(self.width);
                self.out.push(vec![(Kind::Quiet, line)]);
            }
            Event::TaskListMarker(done) => {
                self.add(Some(Kind::Quiet), if done { "[x] " } else { "[ ] " });
            }
            _ => {}
        }
    }
}

/// The rows of one message at `width` columns. A width of 0 counts as 1. Text,
/// code and chart source lose what [`printable`] removes: control characters,
/// escape sequences included, and bidirectional format characters.
pub fn rows(markdown: &str, width: usize) -> Vec<Row> {
    let options =
        Options::ENABLE_TABLES | Options::ENABLE_STRIKETHROUGH | Options::ENABLE_TASKLISTS;
    let mut builder = Builder {
        width: width.max(1),
        ..Builder::default()
    };
    for event in Parser::new_ext(markdown, options) {
        builder.event(event);
    }
    builder.flush();
    builder.out
}

/// A longer chart stays as its source, since drawing it takes too long.
#[cfg(feature = "mermaid")]
const MAX_CHART_BYTES: usize = 4096;

#[cfg(feature = "mermaid")]
fn draw_chart(source: &str, room: usize) -> Option<String> {
    (source.len() <= MAX_CHART_BYTES)
        .then(|| mermaid_text::render_with_width(source, Some(room)).ok())
        .flatten()
        .filter(|chart| chart.lines().all(|l| width_of(l.trim_end()) <= room))
}

#[cfg(not(feature = "mermaid"))]
fn draw_chart(_source: &str, _room: usize) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(markdown: &str, width: usize) -> Vec<String> {
        rows(markdown, width)
            .iter()
            .map(|r| r.iter().map(|(_, t)| t.as_str()).collect())
            .collect()
    }

    fn piece(kind: Kind, text: &str) -> Piece {
        (kind, text.to_string())
    }

    #[test]
    fn given_empty_input_when_rows_then_nothing_comes_back() {
        // Arrange
        let markdown = "";

        // Act
        let out = rows(markdown, 20);

        // Assert
        assert_eq!(out, Vec::<Row>::new());
    }

    #[test]
    fn given_a_width_of_zero_or_one_when_rows_then_one_column_is_used() {
        for width in [0, 1] {
            // Arrange
            let markdown = "ab c";

            // Act
            let out = rows(markdown, width);

            // Assert
            assert_eq!(
                out,
                [
                    vec![piece(Kind::Text, "a")],
                    vec![piece(Kind::Text, "b")],
                    vec![],
                    vec![piece(Kind::Text, "c")],
                ],
                "{width}"
            );
        }
    }

    #[test]
    fn given_marks_when_rows_then_they_become_kinds_and_line_breaks_stay() {
        // Arrange
        let markdown = "# Title\n**bold** and `code`.\nnext";

        // Act
        let out = rows(markdown, 40);

        // Assert
        assert_eq!(
            out,
            [
                vec![piece(Kind::Heading, "Title")],
                vec![],
                vec![
                    piece(Kind::Strong, "bold"),
                    piece(Kind::Text, " and "),
                    piece(Kind::Code, "code"),
                    piece(Kind::Text, "."),
                ],
                vec![piece(Kind::Text, "next")],
            ]
        );
    }

    #[test]
    fn given_a_quote_when_rows_then_the_bar_is_quiet() {
        // Arrange
        let markdown = "> said";

        // Act
        let out = rows(markdown, 20);

        // Assert
        assert_eq!(
            out,
            [vec![
                piece(Kind::Quiet, "\u{2502} "),
                piece(Kind::Text, "said")
            ]]
        );
    }

    #[test]
    fn given_lists_and_links_when_rows_then_they_keep_their_shape() {
        // Arrange
        let list = "- one two three\n  1. in\n- [x] done";

        // Act
        let (items, link) = (text(list, 12), text("[a](http://b)", 30));

        // Assert
        assert_eq!(
            items,
            [
                "\u{2022} one two",
                "  three",
                "  1. in",
                "\u{2022} [x] done"
            ]
        );
        assert_eq!(link, ["a (http://b)"]);
    }

    #[test]
    fn given_a_rule_when_rows_then_it_fills_the_width() {
        // Arrange
        let markdown = "a\n\n---\n\nb";

        // Act
        let out = rows(markdown, 5);

        // Assert
        assert_eq!(
            out,
            [
                vec![piece(Kind::Text, "a")],
                vec![],
                vec![piece(
                    Kind::Quiet,
                    "\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}"
                )],
                vec![],
                vec![piece(Kind::Text, "b")],
            ]
        );
    }

    #[test]
    fn given_tags_in_a_prompt_when_rows_then_they_stay_on_the_screen() {
        // Arrange
        let (block, inline) = ("<note>\nkeep me\n</note>", "use Vec<String> here");

        // Act
        let (block, inline) = (text(block, 30), text(inline, 30));

        // Assert
        assert_eq!(block, ["<note>", "keep me", "</note>"]);
        assert_eq!(inline, ["use Vec<String> here"]);
    }

    #[test]
    fn given_a_code_block_when_rows_then_it_is_indented_and_highlighted() {
        // Arrange
        let markdown = "```rust\nlet x = 1; // y\n```";

        // Act
        let out = rows(markdown, 40);

        // Assert
        assert_eq!(
            out,
            [vec![
                piece(Kind::Text, "  "),
                piece(Kind::Keyword, "let"),
                piece(Kind::Text, " x = "),
                piece(Kind::Number, "1"),
                piece(Kind::Text, "; "),
                piece(Kind::Comment, "// y"),
            ]]
        );
    }

    #[test]
    fn given_a_long_code_line_when_rows_then_it_is_cut_and_keeps_its_spaces() {
        // Arrange
        let markdown = "```\na  b  c\n```";

        // Act
        let out = text(markdown, 5);

        // Assert
        assert_eq!(out, ["  a  ", "  b  ", "  c"]);
    }

    #[test]
    fn given_a_table_when_rows_then_columns_line_up_with_exact_kinds() {
        // Arrange
        let markdown = "| S | Content |\n|---|---|\n| 1 | alpha |";

        // Act
        let out = rows(markdown, 40);

        // Assert
        assert_eq!(
            out,
            [
                vec![
                    piece(Kind::Text, "S"),
                    piece(Kind::Quiet, " \u{2502} "),
                    piece(Kind::Text, "Content"),
                ],
                vec![piece(Kind::Quiet, "\u{2500}\u{2500}\u{253c}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}")],
                vec![
                    piece(Kind::Text, "1"),
                    piece(Kind::Quiet, " \u{2502} "),
                    piece(Kind::Text, "alpha"),
                ],
            ]
        );
    }

    #[test]
    fn given_a_table_when_the_width_shrinks_then_the_widest_column_wraps() {
        // Arrange
        let table = "| S | Content |\n|---|---|\n| 1 | alpha beta gamma |";

        // Act
        let (wide, narrow) = (text(table, 40), text(table, 14));

        // Assert
        assert_eq!(
            wide,
            [
                "S \u{2502} Content",
                "\u{2500}\u{2500}\u{253c}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}",
                "1 \u{2502} alpha beta gamma",
            ]
        );
        assert_eq!(narrow[3], "  \u{2502} gamma");
    }

    #[test]
    fn given_any_width_when_a_table_is_drawn_then_no_row_passes_it() {
        // Arrange
        let table = "| S | Content |\n|---|---|\n| 1 | alpha beta gamma |";

        for width in 1..20 {
            // Act
            let out = text(table, width);

            // Assert
            for row in out {
                assert!(wrap::width_of(&row) <= width.max(2), "{width}: {row:?}");
            }
        }
    }

    #[test]
    fn given_escape_sequences_when_rows_then_none_reaches_a_row() {
        // Arrange
        let inputs = [
            "\u{1b}[31mred\u{1b}[0m",
            "\u{1b}]8;;http://x\u{7}link",
            "```\n\u{1b}[31mred\u{1b}[0m\n```",
            "```mermaid\n\u{1b}]8;;http://x\u{7}\n```",
            "| a |\n|---|\n| \u{1b}[31mb |",
            "[\u{1b}]8;;http://x\u{7}a](http://b)",
            "`\u{1b}[31mx`",
        ];

        for input in inputs {
            // Act
            let out = rows(input, 40);

            // Assert
            let chars = out.iter().flatten().flat_map(|(_, t)| t.chars());
            assert!(chars.clone().all(|c| !c.is_control()), "{input:?}");
            assert!(chars.count() > 0, "{input:?}");
        }
    }

    const BIDI: [char; 12] = [
        '\u{61c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}',
        '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}', '\u{2069}',
    ];

    #[test]
    fn given_bidi_controls_when_rows_then_none_reaches_a_row_in_any_block() {
        // Arrange
        let blocks = [
            "a{}b",
            "# a{}b",
            "| a{}b |\n|---|\n| c{}d |",
            "[a{}b](http://x)",
            "```rust\nlet a{}b = 1;\n```",
            "```\na{}b\n```",
            "```mermaid\na{}b\n```",
        ];

        for bidi in BIDI {
            for block in blocks {
                let input = block.replace("{}", &bidi.to_string());

                // Act
                let out = rows(&input, 40);

                // Assert
                let shown: String = out.iter().flatten().flat_map(|(_, t)| t.chars()).collect();
                assert!(!shown.contains(bidi), "{bidi:?} in {input:?}");
                assert!(shown.contains('a'), "{input:?}");
            }
        }
        assert_eq!(text("a\u{202E}cba", 40), ["acba"]);
    }

    #[cfg(feature = "mermaid")]
    #[test]
    fn given_a_chart_with_an_escape_in_a_label_when_rows_then_no_row_holds_it() {
        // Arrange
        let markdown = "```mermaid\ngraph TD\nA[\u{1b}[31mX] --> B\n```";

        // Act
        let out = rows(markdown, 60);

        // Assert
        let shown: String = out.iter().flatten().flat_map(|(_, t)| t.chars()).collect();
        assert!(!shown.contains('\u{1b}'));
        assert!(shown.contains('X'));
    }

    #[test]
    fn given_a_code_block_with_an_escape_when_rows_then_the_sequence_is_defanged() {
        // Arrange
        let markdown = "```\n\u{1b}[31mred\n```";

        // Act
        let out = text(markdown, 40);

        // Assert
        assert_eq!(out, ["  [31mred"]);
    }

    #[cfg(not(feature = "mermaid"))]
    #[test]
    fn given_a_mermaid_block_without_the_feature_when_rows_then_the_source_stays() {
        // Arrange
        let markdown = "```mermaid\nflowchart TD\n  A[Start] --> B[Stop]\n```";

        // Act
        let out = rows(markdown, 60);

        // Assert
        assert_eq!(
            out,
            [
                vec![piece(Kind::Text, "  flowchart TD")],
                vec![piece(Kind::Text, "    A[Start] --> B[Stop]")],
            ]
        );
    }

    #[cfg(feature = "mermaid")]
    #[test]
    fn given_a_mermaid_block_with_the_feature_when_rows_then_the_chart_is_drawn() {
        // Arrange
        let markdown = "```mermaid\nflowchart TD\n  A[Start] --> B[Stop]\n```";

        // Act
        let out = text(markdown, 60);

        // Assert
        assert_eq!(
            out,
            [
                "    \u{250c}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2510}",
                "    \u{2502} Start \u{2502}",
                "    \u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}",
                "        \u{2502}",
                "        \u{2502}",
                "        \u{2502}",
                "        \u{2502}",
                "        \u{2502}",
                "    \u{250c}\u{2500}\u{2500}\u{2500}\u{25be}\u{2500}\u{2500}\u{2510}",
                "    \u{2502} Stop \u{2502}",
                "    \u{2514}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2500}\u{2518}",
            ]
        );
    }

    #[cfg(feature = "mermaid")]
    #[test]
    fn given_a_mermaid_block_that_is_not_a_chart_when_rows_then_the_source_stays() {
        // Arrange
        let markdown = "```mermaid\nnot a chart\n```";

        // Act
        let out = text(markdown, 60);

        // Assert
        assert_eq!(out, ["  not a chart"]);
    }

    #[cfg(feature = "mermaid")]
    #[test]
    fn given_a_mermaid_block_over_the_size_limit_when_rows_then_the_source_stays() {
        // Arrange
        let body = "A --> B\n".repeat(600);
        let markdown = format!("```mermaid\nflowchart TD\n{body}```");

        // Act
        let out = text(&markdown, 60);

        // Assert
        assert_eq!(out[0], "  flowchart TD");
        assert_eq!(out.len(), 601);
    }
}
