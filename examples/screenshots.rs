// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Draws the pictures in `docs/images` from the real widgets, in the `dark`
//! and `light` themes, so the README shows what the code does. Run
//! `cargo run --example screenshots --all-features` to rewrite them. The test
//! draws them again into a temporary folder and compares them with the
//! committed files.

use aekit::theme::{ColorDepth, Palette, Theme};
use aekit::tui::charts::{BarChart, BarPoint, BurnUp, BurnUpData, Curve};
use aekit::tui::glyphs::Glyphs;
use aekit::tui::markdown::{rows, style};
use aekit::tui::ratatui::backend::TestBackend;
use aekit::tui::ratatui::buffer::Buffer;
use aekit::tui::ratatui::layout::Rect;
use aekit::tui::ratatui::style::{Color, Modifier, Style};
use aekit::tui::ratatui::text::{Line, Span};
use aekit::tui::ratatui::widgets::Paragraph;
use aekit::tui::ratatui::{Frame, Terminal};
use aekit::tui::widgets::{dim, Fill, KeyHints, Panel, Progress, Window};
use aekit::tui::PaletteExt;
use std::fmt::Write;
use std::path::{Path, PathBuf};

const CELL_W: f64 = 8.4;
const CELL_H: f64 = 18.0;
const MARGIN: f64 = 14.0;
const BASELINE: f64 = 13.7;
const FONT: &str = "SFMono-Regular,Menlo,Consolas,'DejaVu Sans Mono',monospace";

/// One picture: its file stem, its text for screen readers, its size in
/// cells and the drawing.
struct Scene {
    name: &'static str,
    label: &'static str,
    cols: u16,
    rows: u16,
    draw: fn(&mut Frame, &Palette),
}

const SCENES: [Scene; 6] = [
    Scene {
        name: "panel",
        label: "A panel with a window over it and key hints",
        cols: 64,
        rows: 14,
        draw: panel_scene,
    },
    Scene {
        name: "progress",
        label: "Progress bars that turn from calm to alarming",
        cols: 64,
        rows: 8,
        draw: progress_scene,
    },
    Scene {
        name: "bar-chart",
        label: "A stacked bar chart with today marked",
        cols: 64,
        rows: 14,
        draw: bar_scene,
    },
    Scene {
        name: "burn-up",
        label: "A burn-up chart with a limit and thresholds",
        cols: 64,
        rows: 14,
        draw: burn_scene,
    },
    Scene {
        name: "markdown",
        label: "Markdown rows with a highlighted code block",
        cols: 64,
        rows: 16,
        draw: markdown_scene,
    },
    Scene {
        name: "themes",
        label: "The main color roles of the six themes",
        cols: 64,
        rows: 14,
        draw: themes_scene,
    },
];

/// Paints the page and a panel with `title`, and returns the room inside it.
fn framed(f: &mut Frame, pal: &Palette, area: Rect, title: &str) -> Rect {
    let panel = Panel::new(title)
        .note(dim(pal, "aekit"))
        .focused(true)
        .block(pal, area);
    let inner = panel.inner(area);
    f.render_widget(panel, area);
    inner
}

fn panel_scene(f: &mut Frame, pal: &Palette) {
    let area = f.area();
    let inner = framed(f, pal, area, "Usage");
    let bar = Progress::new(0.62)
        .width(40)
        .fill(Fill::ByLevel)
        .glyphs(Glyphs::Wide)
        .line(pal);
    let hints = KeyHints::new(&[("q", "quit"), ("tab", "next panel")]).line(pal);
    f.render_widget(Paragraph::new(vec![bar, Line::raw(""), hints]), inner);
    let keys = [("Enter", "save"), ("Esc", "close")];
    let window = Window::new("Save report").size(30, 1).keys(&keys);
    let room = window.open(f, area, pal);
    f.render_widget(Paragraph::new("Write the report to disk?"), room);
}

fn progress_scene(f: &mut Frame, pal: &Palette) {
    let area = f.area();
    let inner = framed(f, pal, area, "Progress");
    let lines: Vec<Line> = [0.15, 0.45, 0.75, 0.95]
        .into_iter()
        .map(|part| {
            let bar = Progress::new(part)
                .width(40)
                .fill(Fill::ByLevel)
                .glyphs(Glyphs::Wide)
                .line(pal);
            let mut spans = bar.spans;
            spans.push(Span::raw(format!("  {:>3.0}%", part * 100.0)));
            Line::from(spans)
        })
        .collect();
    f.render_widget(Paragraph::new(lines), inner);
}

fn bar_scene(f: &mut Frame, pal: &Palette) {
    let area = f.area();
    let inner = framed(f, pal, area, "Tokens per day");
    let points: Vec<BarPoint> = (0..14)
        .map(|i| {
            let big = 3.0 + f64::from(i % 5);
            let small = 1.0 + f64::from(i % 3);
            BarPoint::new(big + small)
                .stack(0, 0, big)
                .stack(1, 1, small)
        })
        .collect();
    let chart = BarChart::new(&points)
        .stacked(true)
        .today(Some(13))
        .palette(*pal);
    f.render_widget(&chart, inner);
}

fn burn_scene(f: &mut Frame, pal: &Palette) {
    let area = f.area();
    let inner = framed(f, pal, area, "Burn-up");
    let used: Vec<(i64, f64)> = (0..50).map(|i| (i * 20, i as f64 * 1.5)).collect();
    let data = BurnUpData {
        start: 0,
        end: 1_200,
        now: 980,
        points: &used,
        curve: Curve::Line,
        total: 73.5,
        billed: None,
        projected_end: Some(90.0),
        limit: Some(100.0),
        thresholds: &[50.0, 80.0, 100.0],
        crossings: &[],
        marked: &[],
    };
    let chart = BurnUp::new(&data).palette(*pal).braille(true);
    f.render_widget(&chart, inner);
}

const MARKDOWN: &str = "# Release notes\n\nThe **parser** now reads `rust` fences and *keeps* line breaks.\n\n```rust\nfn total(items: &[u32]) -> u32 {\n    // add them up\n    items.iter().sum()\n}\n```\n\n- fast\n- safe\n";

fn markdown_scene(f: &mut Frame, pal: &Palette) {
    let area = f.area();
    let inner = framed(f, pal, area, "Markdown");
    let lines: Vec<Line> = rows(MARKDOWN, usize::from(inner.width))
        .into_iter()
        .map(|row| {
            Line::from(
                row.into_iter()
                    .map(|(kind, text)| Span::styled(text, style(kind, pal)))
                    .collect::<Vec<_>>(),
            )
        })
        .collect();
    f.render_widget(Paragraph::new(lines), inner);
}

fn themes_scene(f: &mut Frame, pal: &Palette) {
    let area = f.area();
    let inner = framed(f, pal, area, "Themes");
    let lines: Vec<Line> = Theme::ALL
        .into_iter()
        .map(|theme| {
            let p = theme.palette(ColorDepth::True);
            let chip = |ink, text: &str| {
                let on = Style::default().fg(p.color(p.on_hi)).bg(p.color(ink));
                Span::styled(format!(" {text:^6} "), on)
            };
            let quiet = |ink, text: &str| {
                let on = Style::default().fg(p.color(p.fg)).bg(p.color(ink));
                Span::styled(format!(" {text:^6} "), on)
            };
            Line::from(vec![
                Span::styled(
                    format!("{:<9}", theme.name()),
                    Style::default().add_modifier(Modifier::BOLD),
                ),
                quiet(p.bg, "bg"),
                quiet(p.panel, "panel"),
                chip(p.hi, "hi"),
                chip(p.live, "live"),
                chip(p.warn, "warn"),
                chip(p.error, "error"),
            ])
        })
        .collect();
    f.render_widget(Paragraph::new(lines), inner);
}

/// The sixteen named ANSI colors as `#rrggbb` on a dark page and on a white
/// one. A picture has no terminal to pick them, so each page has one table.
const ANSI: [(Color, &str, &str); 16] = [
    (Color::Black, "#000000", "#1f2328"),
    (Color::Red, "#e5534b", "#cf222e"),
    (Color::Green, "#57ab5a", "#116329"),
    (Color::Yellow, "#daaa3f", "#7d4e00"),
    (Color::Blue, "#539bf5", "#0969da"),
    (Color::Magenta, "#b083f0", "#8250df"),
    (Color::Cyan, "#39c5cf", "#1b7c83"),
    (Color::Gray, "#adbac7", "#6e7781"),
    (Color::DarkGray, "#768390", "#57606a"),
    (Color::LightRed, "#ff938a", "#a40e26"),
    (Color::LightGreen, "#6bc46d", "#1a7f37"),
    (Color::LightYellow, "#eac55f", "#9a6700"),
    (Color::LightBlue, "#6cb6ff", "#0550ae"),
    (Color::LightMagenta, "#dcbdfb", "#6639ba"),
    (Color::LightCyan, "#56d4dd", "#3192aa"),
    (Color::White, "#ffffff", "#ffffff"),
];

/// The page and text colors of a picture. A role the theme leaves to the
/// terminal takes these.
struct Ground {
    bg: String,
    fg: String,
    light: bool,
}

impl Ground {
    fn of(pal: &Palette) -> Ground {
        let light = matches!(
            pal.color(pal.bg),
            Color::Rgb(r, g, b) if u32::from(r) + u32::from(g) + u32::from(b) > 384
        );
        let (bg, fg) = if light {
            ("#ffffff", "#1f2328")
        } else {
            ("#1e1e1e", "#d4d4d4")
        };
        let mut ground = Ground {
            bg: bg.to_string(),
            fg: fg.to_string(),
            light,
        };
        ground.bg = ground.hex(pal.color(pal.bg), bg);
        ground.fg = ground.hex(pal.color(pal.fg), fg);
        ground
    }

    fn hex(&self, color: Color, fallback: &str) -> String {
        match color {
            Color::Rgb(r, g, b) => format!("#{r:02x}{g:02x}{b:02x}"),
            named => ANSI
                .iter()
                .find(|(c, _, _)| *c == named)
                .map_or(
                    fallback,
                    |(_, dark, light)| if self.light { light } else { dark },
                )
                .to_string(),
        }
    }

    fn fill(&self, color: Color) -> String {
        self.hex(color, &self.fg)
    }

    fn paper(&self, color: Color) -> String {
        self.hex(color, &self.bg)
    }
}

/// A block glyph as the part of its cell it fills, in eighths: left, top,
/// width, height.
fn block(symbol: &str) -> Option<(u8, u8, u8, u8)> {
    let c = symbol.chars().next()?;
    match c {
        '█' => Some((0, 0, 8, 8)),
        '▀' => Some((0, 0, 8, 4)),
        '▌' => Some((0, 0, 4, 8)),
        '▐' => Some((4, 0, 4, 8)),
        '▁'..='▇' => {
            let eighths = (c as u32 - 0x2580) as u8;
            Some((0, 8 - eighths, 8, eighths))
        }
        _ => None,
    }
}

fn escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// One run of same-styled text on a row.
struct TextRun {
    x: u16,
    cells: u16,
    fill: String,
    body: String,
    bold: bool,
    italic: bool,
    underline: bool,
    strike: bool,
}

type Run = Option<TextRun>;

fn flush(run: &mut Run, top: f64, out: &mut String) {
    if let Some(r) = run.take() {
        let mut style = String::new();
        if r.bold {
            style.push_str(" font-weight=\"700\"");
        }
        if r.italic {
            style.push_str(" font-style=\"italic\"");
        }
        let lines = [(r.underline, "underline"), (r.strike, "line-through")];
        let decor: Vec<&str> = lines.iter().filter(|l| l.0).map(|l| l.1).collect();
        if !decor.is_empty() {
            let _ = write!(style, " text-decoration=\"{}\"", decor.join(" "));
        }
        let _ = write!(
            out,
            "<text x=\"{:.1}\" y=\"{:.1}\" fill=\"{}\" textLength=\"{:.1}\" \
             lengthAdjust=\"spacingAndGlyphs\"{style}>{}</text>",
            MARGIN + f64::from(r.x) * CELL_W,
            top + BASELINE,
            r.fill,
            f64::from(r.cells) * CELL_W,
            escape(&r.body)
        );
    }
}

fn rect(out: &mut String, x: u16, top: f64, part: (u8, u8, u8, u8), fill: &str) {
    let (l, t, w, h) = part;
    let (unit_w, unit_h) = (CELL_W / 8.0, CELL_H / 8.0);
    let _ = write!(
        out,
        "<rect x=\"{:.1}\" y=\"{:.1}\" width=\"{:.1}\" height=\"{:.1}\" fill=\"{fill}\"/>",
        MARGIN + f64::from(x) * CELL_W + f64::from(l) * unit_w,
        top + f64::from(t) * unit_h,
        f64::from(w) * unit_w,
        f64::from(h) * unit_h,
    );
}

fn render_row(buf: &Buffer, y: u16, ground: &Ground, out: &mut String) {
    let top = MARGIN + f64::from(y) * CELL_H;
    let mut run: Run = None;
    let mut x = 0;
    while x < buf.area.width {
        let cell = &buf[(x, y)];
        let (fill, paper) = if cell.modifier.contains(Modifier::REVERSED) {
            (ground.paper(cell.bg), ground.fill(cell.fg))
        } else {
            (ground.fill(cell.fg), ground.paper(cell.bg))
        };
        let symbol = cell.symbol();
        // A wide glyph covers the cells after it, which hold no text of their own.
        let width = u16::try_from(Span::raw(symbol).width().max(1)).unwrap_or(1);
        if paper != ground.bg {
            flush(&mut run, top, out);
            for dx in 0..width {
                rect(out, x + dx, top, (0, 0, 8, 8), &paper);
            }
        }
        if let Some(part) = block(symbol) {
            flush(&mut run, top, out);
            rect(out, x, top, part, &fill);
        } else if symbol.trim().is_empty() {
            flush(&mut run, top, out);
        } else {
            let has = |m| cell.modifier.contains(m);
            let (bold, italic) = (has(Modifier::BOLD), has(Modifier::ITALIC));
            let (underline, strike) = (has(Modifier::UNDERLINED), has(Modifier::CROSSED_OUT));
            match &mut run {
                Some(r)
                    if r.fill == fill
                        && (r.bold, r.italic, r.underline, r.strike)
                            == (bold, italic, underline, strike)
                        && r.x + r.cells == x =>
                {
                    r.body.push_str(symbol);
                    r.cells += width;
                }
                _ => {
                    flush(&mut run, top, out);
                    run = Some(TextRun {
                        x,
                        cells: width,
                        fill,
                        body: symbol.to_string(),
                        bold,
                        italic,
                        underline,
                        strike,
                    });
                }
            }
        }
        x += width;
    }
    flush(&mut run, top, out);
}

fn render_svg(buf: &Buffer, ground: &Ground, label: &str) -> String {
    let (cols, rows) = (buf.area.width, buf.area.height);
    let width = f64::from(cols) * CELL_W + 2.0 * MARGIN;
    let height = f64::from(rows) * CELL_H + 2.0 * MARGIN;
    let mut out = String::new();
    let _ = writeln!(
        out,
        "<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"{width}\" height=\"{height}\" \
         viewBox=\"0 0 {width} {height}\" role=\"img\" aria-label=\"{}\">",
        escape(label)
    );
    let _ = writeln!(
        out,
        "<rect width=\"100%\" height=\"100%\" rx=\"10\" fill=\"{}\"/>",
        ground.bg
    );
    let _ = writeln!(
        out,
        "<g shape-rendering=\"crispEdges\" font-family=\"{FONT}\" font-size=\"13.5\" \
         xml:space=\"preserve\">"
    );
    for y in 0..rows {
        let start = out.len();
        render_row(buf, y, ground, &mut out);
        if out.len() > start {
            out.push('\n');
        }
    }
    out.push_str("</g>\n</svg>\n");
    out
}

fn draw(scene: &Scene, theme: Theme) -> String {
    let pal = theme.palette(ColorDepth::True);
    let ground = Ground::of(&pal);
    let mut terminal = Terminal::new(TestBackend::new(scene.cols, scene.rows)).expect("backend");
    terminal
        .draw(|f| {
            let page = Style::default().bg(pal.color(pal.bg)).fg(pal.color(pal.fg));
            let area = f.area();
            f.buffer_mut().set_style(area, page);
            (scene.draw)(f, &pal);
        })
        .expect("draw");
    render_svg(terminal.backend().buffer(), &ground, scene.label)
}

/// Writes every picture into `dir`.
fn write_all(dir: &Path) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    for scene in &SCENES {
        for theme in [Theme::Dark, Theme::Light] {
            let file = dir.join(format!("{}-{}.svg", scene.name, theme.name()));
            std::fs::write(file, draw(scene, theme))?;
        }
    }
    Ok(())
}

fn images_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("docs/images")
}

fn main() -> std::io::Result<()> {
    write_all(&images_dir())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_the_widgets_when_drawn_again_then_the_committed_pictures_match() {
        // Arrange
        let temp = std::env::temp_dir().join(format!("aekit-shots-{}", std::process::id()));

        // Act
        write_all(&temp).expect("write pictures");

        // Assert
        for scene in &SCENES {
            for theme in [Theme::Dark, Theme::Light] {
                let file = format!("{}-{}.svg", scene.name, theme.name());
                let fresh = std::fs::read_to_string(temp.join(&file)).expect("fresh picture");
                let committed = std::fs::read_to_string(images_dir().join(&file))
                    .unwrap_or_else(|e| panic!("missing docs/images/{file}: {e}"));
                assert_eq!(
                    fresh, committed,
                    "docs/images/{file} is out of date; run `cargo run --example screenshots --all-features`"
                );
            }
        }
        let names = |dir: &Path| -> std::collections::BTreeSet<String> {
            std::fs::read_dir(dir)
                .expect("read pictures dir")
                .filter_map(|e| e.ok()?.file_name().into_string().ok())
                .filter(|n| n.ends_with(".svg"))
                .collect()
        };
        assert_eq!(
            names(&temp),
            names(&images_dir()),
            "docs/images holds a stale or missing picture; run `cargo run --example screenshots --all-features`"
        );
        let _ = std::fs::remove_dir_all(&temp);
    }
}
