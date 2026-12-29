// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Timings of the hot paths: Markdown rows, one highlighted line, a bar chart
//! and a burn-up chart.

use std::fmt::Write as _;
use std::hint::black_box;

use aekit::highlight::Highlighter;
use aekit::theme::{ColorDepth, Theme};
use aekit::tui::charts::{BarChart, BarPoint, BurnUp, BurnUpData, Curve, UnderLine};
use aekit::tui::markdown::rows;
use aekit::tui::widgets::{dim, Panel};
use aekit::tui::PaletteExt;
use criterion::{criterion_group, criterion_main, Criterion};
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;
use ratatui::widgets::Widget;
use ratatui::Terminal;

const WEEKDAYS: [&str; 7] = ["M", "T", "W", "T", "F", "S", "S"];

const RUST_LINE: &str = "    let value: Option<u64> = items.iter().filter(|x| x.is_ready()).map(|x| x.count * 42).max(); // pick it";

/// A 224-line document of headings, lists, a table, a Rust fence, a quote and
/// inline marks.
fn markdown_doc() -> String {
    let mut s = String::new();
    let mut section = 0;
    while s.lines().count() < 200 {
        section += 1;
        let _ = write!(s, "## Section {section}\n\n");
        s.push_str("A paragraph with **bold**, *italic*, `code` and a [link](https://example.com) that is long enough to wrap across the full width of the one hundred column viewport at least once.\n\n");
        s.push_str("- first item with some words\n- second item with `inline code`\n  - nested item\n- third item\n\n");
        s.push_str("1. one\n2. two\n3. three\n\n");
        s.push_str("| Name | Count | Notes |\n|------|-------|-------|\n| alpha | 1 | first row of the table |\n| beta | 22 | second row, a little longer than the first |\n| gamma | 333 | third |\n\n");
        s.push_str("```rust\nfn main() {\n    let x: u32 = 42; // answer\n    println!(\"hello {x}\");\n}\n```\n\n");
        s.push_str("> A quoted remark that goes on for a while so that it has to wrap onto a second line in the viewport.\n\n");
    }
    s
}

fn markdown_rows(c: &mut Criterion) {
    let doc = markdown_doc();
    c.bench_function("markdown_rows", |b| {
        b.iter(|| black_box(rows(black_box(&doc), 100)));
    });
}

fn highlight_line_x10k(c: &mut Criterion) {
    let line = &RUST_LINE[..RUST_LINE.len().min(120)];
    c.bench_function("highlight_line_x10k", |b| {
        b.iter(|| {
            let mut highlighter = Highlighter::new("rust");
            for _ in 0..10_000 {
                black_box(highlighter.line(black_box(line)));
            }
        });
    });
}

fn chart_render(c: &mut Criterion) {
    let palette = Theme::Standard.palette(ColorDepth::True);
    let points: Vec<BarPoint> = (0..30)
        .map(|i| {
            let opus = 3.0 + f64::from(i % 7);
            let sonnet = 1.0 + f64::from(i % 5);
            BarPoint::new(opus + sonnet)
                .stack(0, 0, opus)
                .stack(1, 1, sonnet)
        })
        .collect();
    let chart = BarChart::new(&points)
        .stacked(true)
        .today(Some(29))
        .sub_label(|first, _, _| WEEKDAYS[first % 7].to_string())
        .x_labels(|layout| layout.tick_labels(|bar| format!("12-{:02}", bar % 28 + 1)))
        .palette(palette);
    let area = Rect::new(0, 0, 120, 30);
    c.bench_function("chart_render", |b| {
        b.iter(|| {
            let mut buf = Buffer::empty(area);
            (&chart).render(area, &mut buf);
            black_box(&buf);
        });
    });
}

fn burnup_render(c: &mut Criterion) {
    let palette = Theme::Standard.palette(ColorDepth::True);
    let points: Vec<(i64, f64)> = (0..200).map(|i| (i * 5, i as f64 * 0.45)).collect();
    let data = BurnUpData {
        start: 0,
        end: 1_200,
        now: 995,
        points: &points,
        curve: Curve::Line,
        total: 89.55,
        billed: None,
        projected_end: Some(100.0),
        limit: Some(100.0),
        thresholds: &[50.0, 80.0, 100.0],
        crossings: &[],
        marked: &[],
    };
    let chart = BurnUp::new(&data)
        .palette(palette)
        .braille(true)
        .time_label(|second| format!("12-{:02}", second / 86_400 % 28 + 1))
        .under_lines([UnderLine::new(0, 4, move |_| {
            Line::styled(
                "no limit known",
                Style::new().fg(palette.color(palette.inactive)),
            )
        })]);
    let panel = Panel::new("Burn-up").note(dim(&palette, "no limit known"));
    let mut terminal = Terminal::new(TestBackend::new(120, 30)).expect("test backend");
    c.bench_function("burnup_render", |b| {
        b.iter(|| {
            terminal
                .draw(|frame| {
                    let area = frame.area();
                    let block = panel.block(&palette, area);
                    let inner = block.inner(area);
                    frame.render_widget(block, area);
                    frame.render_widget(&chart, inner);
                })
                .expect("draw");
        });
    });
}

criterion_group!(
    benches,
    markdown_rows,
    highlight_line_x10k,
    chart_render,
    burnup_render
);
criterion_main!(benches);
