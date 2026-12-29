// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Draws a laid out bar chart into a buffer: the y axis and its guide lines,
//! the bars, and the rows of labels under them.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::{Modifier, Style};
use ratatui::widgets::Widget;

use super::{BarChart, BarLayout, Stack};
use crate::fmt;
use crate::theme::{Palette, SERIES};
use crate::tui::charts::ROW_EIGHTHS;
use crate::tui::PaletteExt;

/// Vertical eighth blocks, one to eight eighths of a cell.
const EIGHTHS: [char; 8] = [
    '\u{2581}', '\u{2582}', '\u{2583}', '\u{2584}', '\u{2585}', '\u{2586}', '\u{2587}', '\u{2588}',
];

/// The glyphs that tell stacked layers apart without color, by color slot.
pub const PATTERNS: [char; 8] = [
    '\u{2588}', '\u{2593}', '\u{2592}', '\u{2591}', '\u{259a}', '\u{259e}', '\u{259b}', '\u{259f}',
];

/// The shortest plot that draws guide lines.
const MIN_GUIDE_PLOT: u16 = 3;

impl Widget for &BarChart<'_> {
    /// Draws the chart inside `area`, the box of the panel, which the caller
    /// draws. `area` is cut to the buffer.
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        let layout = self.layout(area);
        let inner = layout.inner();
        if inner.width == 0 || inner.height == 0 {
            return;
        }
        let drawing = Drawing {
            chart: self,
            layout: &layout,
        };
        draw_axis(buf, &drawing);
        if layout.is_stacked() {
            draw_stacked(buf, &drawing);
        } else {
            draw_bars(buf, &drawing);
        }
        draw_sub_labels(buf, &drawing);
        draw_x_labels(buf, &drawing);
        draw_footer(buf, &drawing);
    }
}

/// What every drawing step reads: the chart and where it was laid out.
struct Drawing<'c, 'a> {
    chart: &'c BarChart<'a>,
    layout: &'c BarLayout,
}

impl Drawing<'_, '_> {
    fn pal(&self) -> &Palette {
        &self.chart.palette
    }

    fn dim(&self) -> Style {
        let pal = self.pal();
        Style::default().fg(pal.color(pal.inactive))
    }

    /// The style of a label under a bar: the cursor and today stand out,
    /// with modifiers as well as colors so the mono theme shows them too.
    fn mark_style(&self, bar: usize) -> Style {
        let pal = self.pal();
        if self.layout.cursor() == Some(bar) {
            return if pal.mono {
                Style::default().add_modifier(Modifier::REVERSED)
            } else {
                Style::default()
                    .fg(pal.color(pal.sel_fg))
                    .bg(pal.color(pal.sel_bg))
                    .add_modifier(Modifier::BOLD)
            };
        }
        if self.layout.today_bar() == Some(bar) {
            return self.chart.today_style.unwrap_or_else(|| {
                let style = Style::default()
                    .fg(pal.color(pal.hi))
                    .add_modifier(Modifier::BOLD);
                if pal.mono {
                    style.add_modifier(Modifier::UNDERLINED)
                } else {
                    style
                }
            });
        }
        self.dim()
    }
}

/// Draws labels under the bars at the position the chart gave them.
fn draw_x_labels(buf: &mut Buffer, drawing: &Drawing) {
    let (Some(y), Some(labels)) = (drawing.layout.x_label_row(), &drawing.chart.x_labels) else {
        return;
    };
    let plot = drawing.layout.plot();
    for label in labels(drawing.layout) {
        let style = label
            .bar
            .map_or_else(|| drawing.dim(), |bar| drawing.mark_style(bar));
        let x = plot.x.saturating_add(label.column);
        let room = usize::from(plot.right().saturating_sub(x));
        buf.set_stringn(x, y, &label.text, room, style);
    }
}

/// Draws the sub label of each bar, cut to its cell. The last bar has no gap
/// after it, so its label stops at the plot edge.
fn draw_sub_labels(buf: &mut Buffer, drawing: &Drawing) {
    let (Some(y), Some(label)) = (drawing.layout.sub_label_row(), &drawing.chart.sub_label) else {
        return;
    };
    let layout = drawing.layout;
    for bar in 0..layout.bar_count() {
        let Some(range) = layout.range(bar) else {
            continue;
        };
        let text = label(range.start, range.end - 1, layout.cell_width());
        let x = layout.bar_x(bar);
        let room = usize::from(layout.cell_width())
            .min(usize::from(layout.plot().right().saturating_sub(x)));
        buf.set_stringn(x, y, text, room, drawing.mark_style(bar));
    }
}

fn draw_footer(buf: &mut Buffer, drawing: &Drawing) {
    let (Some(area), Some(footer)) = (drawing.layout.footer_area(), &drawing.chart.footer) else {
        return;
    };
    let line = footer(drawing.layout, area.width);
    buf.set_line(area.x, area.y, &line, area.width);
}

/// The y axis: a label and a faint guide line across the plot at every grid
/// value.
fn draw_axis(buf: &mut Buffer, drawing: &Drawing) {
    let layout = drawing.layout;
    let plot = layout.plot();
    if plot.height == 0 || plot.width == 0 {
        return;
    }
    let axis = layout.axis();
    let pal = drawing.pal();
    let guide = Style::default().fg(pal.color(pal.track));
    // Each label sits on the row where a bar of its value ends, so a bar
    // that equals a label reaches that label.
    let rows: Vec<(u16, f64)> = match plot.height {
        1 => vec![(0, axis.max)],
        2 => vec![(0, axis.max), (1, 0.0)],
        _ => axis
            .ticks()
            .into_iter()
            .rev()
            .map(|v| (axis.row_of(v, plot.height), v))
            .collect(),
    };
    if plot.height >= MIN_GUIDE_PLOT {
        for (row, _) in &rows {
            for x in plot.x..plot.right() {
                buf[(x, plot.y + row)].set_char('\u{2504}').set_style(guide);
            }
        }
    }
    if layout.gutter() == 0 {
        return;
    }
    let axis_x = plot.x.saturating_sub(1);
    for (row, value) in rows {
        let text = (drawing.chart.axis_label)(value, axis.step);
        let label = fmt::fit(&text, usize::from(layout.gutter().saturating_sub(2)));
        let width = label.chars().count() as u16;
        buf.set_string(
            axis_x.saturating_sub(width),
            plot.y + row,
            label,
            drawing.dim(),
        );
    }
}

/// The bars in the accent, with the cursor bar in the title color.
fn draw_bars(buf: &mut Buffer, drawing: &Drawing) {
    let layout = drawing.layout;
    let plot = layout.plot();
    let pal = drawing.pal();
    for bar in 0..layout.bar_count() {
        let levels = layout.axis().levels(layout.value(bar), plot.height);
        let color = if layout.cursor() == Some(bar) && !pal.mono {
            pal.color(pal.title)
        } else {
            pal.color(pal.hi)
        };
        let x0 = layout.bar_x(bar);
        for col in 0..layout.bar_width() {
            let x = x0 + col;
            if x >= plot.right() {
                break;
            }
            for r in 0..plot.height {
                let eighths = levels
                    .saturating_sub(usize::from(r) * ROW_EIGHTHS)
                    .min(ROW_EIGHTHS);
                if eighths == 0 {
                    break;
                }
                let y = plot.y + plot.height - 1 - r;
                buf[(x, y)]
                    .set_char(EIGHTHS[eighths - 1])
                    .set_style(Style::default().fg(color));
            }
        }
    }
}

/// A bar's layers as runs of eighths, bottom up: the color slot and where the
/// run ends. A layer without value has no run, and the last run ends at
/// `levels`.
fn runs(stacks: &[Stack], total: f64, levels: usize) -> Vec<(usize, usize)> {
    let mut out: Vec<(usize, usize)> = Vec::new();
    let mut sum = 0.0;
    let mut prev = 0;
    for stack in stacks {
        if stack.value <= 0.0 {
            continue;
        }
        sum += stack.value;
        let end = ((levels as f64 * sum / total).round() as usize).min(levels);
        if end > prev {
            out.push((stack.color_slot, end));
            prev = end;
        }
    }
    // Rounding can stop short of the top: the last layer takes the rest.
    match out.last_mut() {
        Some(last) => last.1 = levels,
        None if levels > 0 => out.push((0, levels)),
        None => {}
    }
    out
}

/// Bars stacked by layer: each run of eighths in its layer's color. A cell
/// that holds the edge between two layers goes whole to the layer with the
/// larger part of it, so a column never has an empty eighth between its
/// bottom and its top and is as tall as the plain bar. Without color the
/// layers are told apart by pattern.
fn draw_stacked(buf: &mut Buffer, drawing: &Drawing) {
    let layout = drawing.layout;
    let plot = layout.plot();
    let pal = drawing.pal();
    for bar in 0..layout.bar_count() {
        let levels = layout.axis().levels(layout.value(bar), plot.height);
        let runs = runs(layout.stacks(bar), layout.value(bar), levels);
        let start_of = |k: usize| if k == 0 { 0 } else { runs[k - 1].1 };
        for r in 0..plot.height {
            let lo = usize::from(r) * ROW_EIGHTHS;
            if lo >= levels {
                break;
            }
            let hi = (lo + ROW_EIGHTHS).min(levels);
            // How much of this cell each run fills.
            let overlap = |k: usize| hi.min(runs[k].1).saturating_sub(lo.max(start_of(k)));
            let main = (0..runs.len())
                .filter(|k| overlap(*k) > 0)
                .max_by_key(|k| (overlap(*k), *k))
                .unwrap_or(0);
            let eighths = hi - lo;
            let (glyph, style) = if pal.mono {
                let glyph = if eighths == ROW_EIGHTHS {
                    PATTERNS[runs[main].0 % PATTERNS.len()]
                } else {
                    EIGHTHS[eighths - 1]
                };
                (glyph, Style::default())
            } else {
                let color = pal.color(pal.series[runs[main].0 % SERIES]);
                (EIGHTHS[eighths - 1], Style::default().fg(color))
            };
            let y = plot.y + plot.height - 1 - r;
            for col in 0..layout.bar_width() {
                let x = layout.bar_x(bar) + col;
                if x < plot.right() {
                    buf[(x, y)].set_char(glyph).set_style(style);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use ratatui::style::Color;
    use ratatui::text::Line;

    use super::*;
    use crate::theme::{ColorDepth, Theme};
    use crate::tui::charts::BarPoint;

    fn pal() -> Palette {
        Theme::Standard.palette(ColorDepth::True)
    }

    fn mono() -> Palette {
        Theme::Mono.palette(ColorDepth::True)
    }

    /// One bar of 4.0 in two layers: 2.5 in color slot 0 under 1.5 in slot 1.
    fn two_layers() -> Vec<BarPoint> {
        vec![BarPoint::new(4.0).stack(0, 0, 2.5).stack(1, 1, 1.5)]
    }

    fn plain(costs: &[f64]) -> Vec<BarPoint> {
        costs.iter().map(|c| BarPoint::new(*c)).collect()
    }

    fn money(value: f64, _step: f64) -> String {
        format!("${value}")
    }

    fn draw(chart: &BarChart, area: Rect) -> Buffer {
        let mut buf = Buffer::empty(area);
        chart.render(area, &mut buf);
        buf
    }

    fn row(buf: &Buffer, y: u16) -> String {
        (buf.area.x..buf.area.right())
            .map(|x| buf[(x, y)].symbol())
            .collect()
    }

    fn screen(buf: &Buffer) -> String {
        (buf.area.y..buf.area.bottom())
            .map(|y| row(buf, y))
            .collect::<Vec<_>>()
            .join("\n")
    }

    /// A style as a cell holds it, with the unset parts reset.
    fn as_cell(style: Style) -> Style {
        let mut cell = ratatui::buffer::Cell::default();
        cell.set_style(style);
        cell.style()
    }

    fn fg(color: Color) -> Style {
        Style::default().fg(color)
    }

    #[derive(Clone, Copy, Debug)]
    enum Mark {
        None,
        Cursor,
        Today,
    }

    /// The chart of the cases below: one bar of two layers in a 24 by 12
    /// panel, with a sub label, an x label and a footer.
    fn chart(points: &[BarPoint], stacked: bool, mark: Mark, pal: Palette) -> BarChart<'_> {
        let chart = BarChart::new(points)
            .palette(pal)
            .stacked(stacked)
            .x_labels(|layout| layout.tick_labels(|bar| (bar + 1).to_string()))
            .sub_label(|_, _, _| "Wed".to_string())
            .footer(|_, _| Line::from("foot"));
        match mark {
            Mark::None => chart,
            Mark::Cursor => chart.cursor(Some(0)),
            Mark::Today => chart.today(Some(0)),
        }
    }

    /// The panel the cases draw: the axis labels and guide lines at 4, 2 and
    /// 0, a bar of 15 columns from column 5, then the labels.
    fn expected(stacked: bool, mark: Mark, pal: &Palette) -> Buffer {
        let mono = pal.mono;
        let area = Rect::new(0, 0, 24, 12);
        let (low, mid, high) = match (stacked, mono) {
            (true, true) => ('\u{2588}', '\u{2593}', '\u{2584}'),
            _ => ('\u{2588}', '\u{2588}', '\u{2584}'),
        };
        let blank = " ".repeat(24);
        let bar_row = |glyph: char| format!("     {}    ", glyph.to_string().repeat(15));
        let guide_row = |label: char, glyph: char| {
            format!(
                "  {label} \u{2504}{}\u{2504}\u{2504}  ",
                glyph.to_string().repeat(15)
            )
        };
        let lines = [
            blank.clone(),
            guide_row('4', high),
            bar_row(mid),
            bar_row(mid),
            guide_row('2', low),
            bar_row(low),
            bar_row(low),
            guide_row('0', low),
            "     Wed                ".to_string(),
            "     1                  ".to_string(),
            "  foot                  ".to_string(),
            blank,
        ];
        let mut buf = Buffer::with_lines(lines);
        assert_eq!(buf.area, area);
        let guide_style = fg(pal.color(pal.track));
        for y in [1, 4, 7] {
            buf.set_style(Rect::new(4, y, 18, 1), guide_style);
        }
        let dim = fg(pal.color(pal.inactive));
        for y in [1, 4, 7] {
            buf.set_style(Rect::new(2, y, 1, 1), dim);
        }
        let bar = Rect::new(5, 1, 15, 7);
        let paint = |buf: &mut Buffer, rows: std::ops::Range<u16>, color: Color| {
            for y in rows {
                buf.set_style(Rect::new(5, y, 15, 1), fg(color));
            }
        };
        if stacked {
            // 52 eighths: the first layer ends at 33, so four full rows
            // go to the first, and the edge row and the rest to the second.
            paint(&mut buf, 4..8, pal.color(pal.series[0]));
            paint(&mut buf, 1..4, pal.color(pal.series[1]));
        } else {
            let color = match mark {
                Mark::Cursor if !mono => pal.color(pal.title),
                _ => pal.color(pal.hi),
            };
            paint(&mut buf, bar.y..bar.bottom(), color);
        }
        let label_style = match mark {
            Mark::None => dim,
            Mark::Cursor if mono => Style::default().add_modifier(Modifier::REVERSED),
            Mark::Cursor => fg(pal.color(pal.sel_fg))
                .bg(pal.color(pal.sel_bg))
                .add_modifier(Modifier::BOLD),
            Mark::Today if mono => fg(pal.color(pal.hi))
                .add_modifier(Modifier::BOLD)
                .add_modifier(Modifier::UNDERLINED),
            Mark::Today => fg(pal.color(pal.hi)).add_modifier(Modifier::BOLD),
        };
        buf.set_style(Rect::new(5, 8, 3, 1), label_style);
        buf.set_style(Rect::new(5, 9, 1, 1), label_style);
        buf
    }

    #[test]
    fn given_one_bar_of_two_layers_when_drawn_then_every_cell_matches() {
        for (stacked, mark, mono) in [
            (true, Mark::None, false),
            (true, Mark::Cursor, false),
            (true, Mark::Today, false),
            (true, Mark::None, true),
            (true, Mark::Cursor, true),
            (true, Mark::Today, true),
            (false, Mark::None, false),
            (false, Mark::Cursor, false),
            (false, Mark::Today, false),
            (false, Mark::Cursor, true),
        ] {
            // Arrange
            let pal = if mono { self::mono() } else { pal() };
            let points = two_layers();
            let chart = chart(&points, stacked, mark, pal);

            // Act
            let buf = draw(&chart, Rect::new(0, 0, 24, 12));

            // Assert
            assert_eq!(
                buf,
                expected(stacked, mark, &pal),
                "stacked {stacked}, {mark:?}, mono {mono}\n{}",
                screen(&buf)
            );
        }
    }

    /// Rows written with `·` for a blank, so they can be counted by eye.
    fn dotted(rows: &[&str]) -> String {
        rows.join("\n").replace('·', " ")
    }

    /// Every cell is blank, or a guide, a bar or a label in its own ink.
    fn assert_inks(buf: &Buffer, pal: &Palette) {
        for y in buf.area.y..buf.area.bottom() {
            for x in buf.area.x..buf.area.right() {
                let cell = &buf[(x, y)];
                let symbol = cell.symbol();
                let want = match symbol.chars().next() {
                    Some(' ') => Style::default(),
                    Some('\u{2504}') => fg(pal.color(pal.track)),
                    Some(c) if EIGHTHS.contains(&c) => fg(pal.color(pal.hi)),
                    _ => fg(pal.color(pal.inactive)),
                };
                assert_eq!(cell.style(), as_cell(want), "{symbol:?} at {x},{y}");
            }
        }
    }

    #[test]
    fn given_edge_series_when_drawn_then_every_cell_matches() {
        let many: Vec<BarPoint> = (1..=40).map(|v| BarPoint::new(f64::from(v))).collect();
        let cases: [(&str, Vec<BarPoint>, [&str; 8]); 6] = [
            (
                "no points",
                vec![],
                [
                    "························",
                    "····$1·┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄··",
                    "························",
                    "························",
                    "··$0.5·┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄··",
                    "························",
                    "····$0·┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄··",
                    "························",
                ],
            ),
            (
                "one point",
                plain(&[3.0]),
                [
                    "························",
                    "··$4·┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄··",
                    "······▁▁▁▁▁▁▁▁▁▁▁▁▁▁▁···",
                    "······███████████████···",
                    "··$2·┄███████████████┄··",
                    "······███████████████···",
                    "··$0·┄███████████████┄··",
                    "························",
                ],
            ),
            (
                "all zero",
                plain(&[0.0, 0.0, 0.0]),
                [
                    "························",
                    "····$1·┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄··",
                    "························",
                    "························",
                    "··$0.5·┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄··",
                    "························",
                    "····$0·┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄··",
                    "························",
                ],
            ),
            (
                "more points than columns",
                many,
                [
                    "························",
                    "··$200·┄┄┄┄┄┄┄┄┄┄┄┄┄┄┄··",
                    "························",
                    "···················▁····",
                    "··$100·┄┄┄┄┄┄┄┄▁▃▅▇█┄┄··",
                    "···········▁▃▅▇█████▁···",
                    "····$0·▁▃▅▇██████████┄··",
                    "························",
                ],
            ),
            (
                "NaN and negative",
                vec![
                    BarPoint::new(f64::NAN),
                    BarPoint::new(-2.0),
                    BarPoint::new(2.0),
                ],
                [
                    "························",
                    "··$2·┄┄┄┄┄┄┄┄┄┄┄┄▄▄▄▄▄··",
                    "·················█████··",
                    "·················█████··",
                    "··$1·┄┄┄┄┄┄┄┄┄┄┄┄█████··",
                    "·················█████··",
                    "··$0·┄┄┄┄┄┄┄┄┄┄┄┄█████··",
                    "························",
                ],
            ),
            (
                "a bar equal to the peak",
                plain(&[400.0, 200.0]),
                [
                    "························",
                    "··$400·▄▄▄▄▄▄▄┄┄┄┄┄┄┄┄··",
                    "·······███████··········",
                    "·······███████··········",
                    "··$200·███████┄▆▆▆▆▆▆▆··",
                    "·······███████·███████··",
                    "····$0·███████┄███████··",
                    "························",
                ],
            ),
        ];
        for (name, points, rows) in cases {
            // Arrange
            let chart = BarChart::new(&points).axis_label(money);

            // Act
            let buf = draw(&chart, Rect::new(0, 0, 24, 8));

            // Assert
            assert_eq!(screen(&buf), dotted(&rows), "{name}");
            assert_inks(&buf, &pal());
        }
    }

    #[test]
    fn given_a_zero_size_or_outside_area_when_drawn_then_nothing_is_drawn() {
        let points = two_layers();
        let chart = chart(&points, true, Mark::Cursor, pal());
        for area in [
            Rect::new(0, 0, 0, 12),
            Rect::new(0, 0, 24, 0),
            Rect::new(0, 0, 0, 0),
            Rect::new(0, 0, 1, 1),
            Rect::new(0, 0, 2, 12),
            Rect::new(0, 0, 24, 2),
            Rect::new(30, 30, 24, 12),
        ] {
            // Arrange
            let mut buf = Buffer::empty(Rect::new(0, 0, 24, 12));

            // Act
            chart.render(area, &mut buf);

            // Assert
            assert_eq!(buf, Buffer::empty(Rect::new(0, 0, 24, 12)), "{area:?}");
        }
    }

    #[test]
    fn given_an_area_past_the_buffer_when_drawn_then_it_is_cut_to_the_buffer() {
        // Arrange
        let points = plain(&[1.0, 2.0]);
        let chart = BarChart::new(&points);
        let mut buf = Buffer::empty(Rect::new(0, 0, 30, 10));

        // Act
        chart.render(Rect::new(10, 2, 60, 40), &mut buf);

        // Assert
        let cut = Rect::new(10, 2, 20, 8);
        let mut want = Buffer::empty(Rect::new(0, 0, 30, 10));
        chart.render(cut, &mut want);
        assert_eq!(buf, want);
        assert!(screen(&buf).contains('\u{2588}'));
    }

    #[test]
    fn given_any_panel_size_when_drawn_then_nothing_panics_and_the_buffer_keeps_its_area() {
        let points = plain(&vec![1.0; 45]);
        let layered: Vec<BarPoint> = (0..40)
            .map(|d| {
                BarPoint::new(1.5 + f64::from(d % 5))
                    .stack(0, 0, 1.0 + f64::from(d % 5))
                    .stack(1, 1, 0.5)
            })
            .collect();
        for w in 0..70 {
            for h in 0..22 {
                let area = Rect::new(0, 0, w, h);
                for (points, stacked) in [(&points, false), (&layered, true), (&layered, false)] {
                    // Arrange
                    let chart = chart(points, stacked, Mark::Cursor, pal()).today(Some(2));

                    // Act
                    let buf = draw(&chart, area);

                    // Assert
                    assert_eq!(buf.area, area);
                }
                let empty = chart(&[], false, Mark::Cursor, pal());
                assert_eq!(draw(&empty, area).area, area);
            }
        }
    }

    #[test]
    fn given_a_bar_equal_to_an_axis_label_when_drawn_then_it_ends_on_that_labels_row() {
        for height in [1u16, 2, 3, 4, 5, 6, 7, 8, 9, 12] {
            // Peak 400 gives the axis 0, 200, 400.
            for (value, label) in [(400.0, "$400"), (200.0, "$200")] {
                // Arrange
                let points = plain(&[value, 400.0]);
                let chart = BarChart::new(&points).axis_label(money);
                let area = Rect::new(0, 0, 40, height + 2);
                let plot = chart.layout(area).plot();
                if plot.height < 6 && value < 400.0 {
                    continue; // a plot under six rows carries no middle line
                }

                // Act
                let buf = draw(&chart, area);

                // Assert
                let label_row = (plot.y..plot.bottom())
                    .find(|y| row(&buf, *y).contains(label))
                    .unwrap_or_else(|| panic!("no {label} at plot height {}", plot.height));
                let x = chart.layout(area).bar_x(0);
                let top = (plot.y..plot.bottom())
                    .find(|y| buf[(x, *y)].symbol() != " " && buf[(x, *y)].symbol() != "\u{2504}")
                    .expect("a bar");
                assert_eq!(top, label_row, "{label} at plot height {}", plot.height);
                if value == 400.0 {
                    // The top label sits in the middle of its row, so the bar
                    // that equals it ends in the middle of that row.
                    assert_eq!(
                        buf[(x, top)].symbol(),
                        "\u{2584}",
                        "plot height {}",
                        plot.height
                    );
                }
            }
        }
    }

    #[test]
    fn given_the_peak_bar_when_drawn_then_it_reaches_the_scale_proportionally() {
        // Arrange: the top of the axis is 5, so 2.5 fills half of the scale.
        let points = plain(&[2.5, 5.0]);
        let chart = BarChart::new(&points);
        let area = Rect::new(0, 0, 40, 10);
        let layout = chart.layout(area);
        let plot = layout.plot();

        // Act
        let buf = draw(&chart, area);

        // Assert
        let filled = |x: u16| {
            (0..plot.height)
                .filter(|r| buf[(x, plot.y + plot.height - 1 - r)].symbol() == "\u{2588}")
                .count()
        };
        let scale = usize::from(plot.height) * ROW_EIGHTHS - 4;
        assert_eq!(filled(layout.bar_x(1)), usize::from(plot.height) - 1);
        assert_eq!(buf[(layout.bar_x(1), plot.y)].symbol(), "\u{2584}");
        assert_eq!(filled(layout.bar_x(0)), scale / 2 / ROW_EIGHTHS);
    }

    #[test]
    fn given_any_plot_height_when_drawn_then_a_bar_is_as_tall_as_its_value_on_the_axis() {
        let costs = [0.4, 1.0, 2.2, 3.7, 4.1, 0.05, 0.0];
        let points = plain(&costs);
        for height in 8..40u16 {
            // Arrange
            let chart = BarChart::new(&points);
            let area = Rect::new(0, 0, 60, height);
            let layout = chart.layout(area);
            let plot = layout.plot();
            let total = usize::from(plot.height) * ROW_EIGHTHS - 4;

            // Act
            let buf = draw(&chart, area);

            // Assert
            for (i, cost) in costs.iter().enumerate() {
                let x = layout.bar_x(i);
                let drawn: usize = (plot.y..plot.bottom())
                    .map(|y| {
                        EIGHTHS
                            .iter()
                            .position(|g| g.to_string() == buf[(x, y)].symbol())
                            .map_or(0, |e| e + 1)
                    })
                    .sum();
                let want = (cost / layout.axis().max * total as f64).round();
                let want = if *cost > 0.0 { want.max(1.0) } else { 0.0 };
                assert_eq!(drawn, want as usize, "height {height}, bar {i}");
            }
        }
    }

    #[test]
    fn given_a_tiny_value_beside_a_big_one_when_drawn_then_it_still_shows_a_sliver() {
        // Arrange
        let points = plain(&[0.001, 100.0]);
        let chart = BarChart::new(&points);
        let area = Rect::new(0, 0, 40, 10);
        let plot = chart.layout(area).plot();

        // Act
        let buf = draw(&chart, area);

        // Assert
        assert_eq!(
            buf[(chart.layout(area).bar_x(0), plot.bottom() - 1)].symbol(),
            "\u{2581}"
        );
    }

    #[test]
    fn given_a_cursor_when_drawn_then_its_bar_is_in_the_title_color_and_others_are_not() {
        // Arrange
        let points = plain(&[1.0, 2.0, 3.0]);
        let pal = pal();
        let chart = BarChart::new(&points).palette(pal).cursor(Some(1));
        let area = Rect::new(0, 0, 40, 12);
        let layout = chart.layout(area);
        let bottom = layout.plot().bottom() - 1;

        // Act
        let buf = draw(&chart, area);

        // Assert
        assert_eq!(buf[(layout.bar_x(1), bottom)].fg, pal.color(pal.title));
        assert_eq!(buf[(layout.bar_x(0), bottom)].fg, pal.color(pal.hi));
        assert_eq!(buf[(layout.bar_x(2), bottom)].fg, pal.color(pal.hi));
    }

    #[test]
    fn given_a_cursor_past_the_last_bar_when_drawn_then_it_is_ignored() {
        // Arrange
        let points = plain(&[1.0, 2.0]);
        let with = BarChart::new(&points).cursor(Some(9));
        let without = BarChart::new(&points);
        let area = Rect::new(0, 0, 40, 12);

        // Act
        let buf = draw(&with, area);

        // Assert
        assert_eq!(buf, draw(&without, area));
    }

    #[test]
    fn given_a_today_style_when_drawn_then_the_label_of_today_wears_it() {
        // Arrange
        let points = two_layers();
        let style = Style::default()
            .fg(Color::Magenta)
            .add_modifier(Modifier::ITALIC);
        let chart = chart(&points, false, Mark::Today, pal()).today_style(style);

        // Act
        let buf = draw(&chart, Rect::new(0, 0, 24, 12));

        // Assert
        for (x, y) in [(5, 8), (6, 8), (7, 8), (5, 9)] {
            assert_eq!(buf[(x, y)].style(), as_cell(style), "{x},{y}");
        }
    }

    #[test]
    fn given_a_footer_when_drawn_then_it_gets_the_width_of_its_area_and_keeps_its_styles() {
        // Arrange
        let points = plain(&[1.0, 2.0]);
        let red = Style::default().fg(Color::Red);
        let chart = BarChart::new(&points).footer(|_, width| {
            Line::from(vec![
                ratatui::text::Span::styled("total", red),
                ratatui::text::Span::raw(" ".repeat(usize::from(width) - 8)),
                ratatui::text::Span::raw("end"),
            ])
        });
        let area = Rect::new(0, 0, 40, 12);
        let foot = chart.layout(area).footer_area().expect("a footer row");

        // Act
        let buf = draw(&chart, area);

        // Assert
        let line = row(&buf, foot.y);
        assert_eq!(line.trim_end().len(), usize::from(foot.right()));
        assert_eq!(&line[usize::from(foot.x)..usize::from(foot.x) + 5], "total");
        assert!(line.trim_end().ends_with("end"));
        assert_eq!(buf[(foot.x, foot.y)].style(), as_cell(red));
        assert_eq!(
            buf[(foot.right() - 1, foot.y)].style(),
            as_cell(Style::default())
        );
    }

    #[test]
    fn given_a_footer_longer_than_its_area_when_drawn_then_it_is_cut_at_the_right_edge() {
        // Arrange
        let points = plain(&[1.0, 2.0]);
        let chart = BarChart::new(&points)
            .footer(|_, width| Line::raw("x".repeat(usize::from(width) + 10)));
        let area = Rect::new(0, 0, 40, 12);
        let foot = chart.layout(area).footer_area().expect("a footer row");
        assert!(
            foot.right() < area.right(),
            "room to the right of the footer"
        );

        // Act
        let buf = draw(&chart, area);

        // Assert
        assert_eq!(buf[(foot.right() - 1, foot.y)].symbol(), "x");
        assert_eq!(buf[(foot.right(), foot.y)].symbol(), " ");
        assert_eq!(
            buf[(foot.right(), foot.y)].style(),
            as_cell(Style::default())
        );
    }

    #[test]
    fn given_seven_bars_and_a_cursor_when_drawn_then_each_sub_label_sits_under_its_bar() {
        // Arrange
        let points = plain(&[1.0; 7]);
        let pal = pal();
        let chart = BarChart::new(&points)
            .palette(pal)
            .cursor(Some(3))
            .sub_label(|first, _, _| format!("d{first}"));
        let area = Rect::new(0, 0, 60, 14);
        let layout = chart.layout(area);
        let y = layout.sub_label_row().expect("a sub label row");
        let dim = as_cell(fg(pal.color(pal.inactive)));
        let selected = as_cell(
            Style::default()
                .fg(pal.color(pal.sel_fg))
                .bg(pal.color(pal.sel_bg))
                .add_modifier(Modifier::BOLD),
        );

        // Act
        let buf = draw(&chart, area);

        // Assert
        assert_eq!(layout.bar_count(), 7);
        let mut expected = vec![" "; usize::from(area.width)];
        for bar in 0..7 {
            let x = layout.bar_x(bar);
            let text = format!("d{bar}");
            let style = if bar == 3 { selected } else { dim };
            for (i, ch) in text.chars().enumerate() {
                let cell = &buf[(x + i as u16, y)];
                assert_eq!(cell.symbol(), ch.to_string(), "bar {bar}");
                assert_eq!(cell.style(), style, "bar {bar}");
            }
            expected[usize::from(x)] = "d";
            expected[usize::from(x) + 1] = match bar {
                0 => "0",
                1 => "1",
                2 => "2",
                3 => "3",
                4 => "4",
                5 => "5",
                _ => "6",
            };
        }
        assert_eq!(row(&buf, y), expected.concat());
    }

    #[test]
    fn given_the_cursor_on_today_when_drawn_then_the_selection_style_wins() {
        // Arrange
        let points = plain(&[1.0, 2.0, 3.0]);
        let pal = pal();
        let chart = BarChart::new(&points)
            .palette(pal)
            .cursor(Some(0))
            .today(Some(0))
            .sub_label(|first, _, _| format!("d{first}"));
        let area = Rect::new(0, 0, 40, 12);
        let layout = chart.layout(area);
        let y = layout.sub_label_row().expect("a sub label row");

        // Act
        let buf = draw(&chart, area);

        // Assert
        let selected = as_cell(
            Style::default()
                .fg(pal.color(pal.sel_fg))
                .bg(pal.color(pal.sel_bg))
                .add_modifier(Modifier::BOLD),
        );
        assert_eq!(buf[(layout.bar_x(0), y)].style(), selected);
    }

    #[test]
    fn given_a_chart_when_drawn_then_the_y_axis_labels_every_grid_line_with_round_values() {
        // Arrange
        let points = plain(&[1.0, 4.1, 0.5]);
        let step_money = |value: f64, step: f64| {
            let decimals = if step.is_finite() && step > 0.0 {
                (-step.log10().floor()).max(0.0) as usize
            } else {
                0
            };
            let text = format!("{value:.decimals$}");
            let text = if text.contains('.') {
                text.trim_end_matches('0').trim_end_matches('.').to_string()
            } else {
                text
            };
            format!("${text}")
        };
        let chart = BarChart::new(&points)
            .axis_label(step_money)
            .x_labels(|layout| layout.tick_labels(|bar| (bar + 1).to_string()))
            .sub_label(|_, _, _| "Wed".to_string())
            .footer(|_, _| Line::from("foot"));
        let area = Rect::new(0, 0, 40, 18);
        let layout = chart.layout(area);
        let plot = layout.plot();
        let axis = layout.axis();
        let label = |buf: &Buffer, y: u16| -> String {
            (1..plot.x - 1).map(|x| buf[(x, y)].symbol()).collect()
        };

        // Act
        let buf = draw(&chart, area);

        // Assert
        assert_eq!(axis.max, 6.0);
        let ticks = axis.ticks();
        assert!(ticks.len() >= 4, "{ticks:?}");
        let mut rows = Vec::new();
        for value in &ticks {
            let y = plot.y + axis.row_of(*value, plot.height);
            assert_eq!(
                label(&buf, y).trim(),
                step_money(*value, axis.step),
                "{value}"
            );
            assert!(row(&buf, y).contains('\u{2504}'), "{value}");
            rows.push(y);
        }
        rows.dedup();
        assert_eq!(rows.len(), ticks.len(), "no two lines share a row");
        assert_eq!(label(&buf, plot.y).trim(), "$6");
        assert_eq!(label(&buf, plot.bottom() - 1).trim(), "$0");
    }

    #[test]
    fn given_a_narrow_panel_when_drawn_then_the_axis_is_dropped_and_the_bars_stay() {
        // Arrange
        let points = plain(&[1.0, 2.0, 3.0]);
        let chart = BarChart::new(&points);

        // Act
        let buf = draw(&chart, Rect::new(0, 0, 14, 10));

        // Assert
        assert!(screen(&buf).contains('\u{2588}'));
        assert!(screen(&buf).chars().all(|c| !c.is_ascii_digit()));
    }

    #[test]
    fn given_labels_and_sub_labels_when_drawn_then_none_passes_the_right_edge_of_the_plot() {
        for panel_width in 30..=140 {
            for days in 1..=31 {
                // Arrange
                let points = plain(&vec![1.0; days]);
                let chart = BarChart::new(&points)
                    .x_labels(|l| l.tick_labels(|bar| format!("{}", bar + 1)))
                    .sub_label(|_, _, cell| {
                        "Wednesday".chars().take(usize::from(cell) - 1).collect()
                    });
                let area = Rect::new(0, 0, panel_width, 14);
                let layout = chart.layout(area);

                // Act
                let buf = draw(&chart, area);

                // Assert
                for y in [layout.sub_label_row(), layout.x_label_row()]
                    .into_iter()
                    .flatten()
                {
                    for x in layout.plot().right()..panel_width {
                        assert_eq!(
                            buf[(x, y)].symbol(),
                            " ",
                            "{panel_width} wide, {days} days, row {y}"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn given_spread_labels_when_drawn_then_they_are_dim_at_their_columns() {
        // Arrange
        let points = plain(&vec![1.0; 90]);
        let pal = pal();
        let chart = BarChart::new(&points)
            .palette(pal)
            .cursor(Some(0))
            .x_labels(|l| l.spread_labels(|p| format!("long {p}"), |p| p.to_string()));
        let area = Rect::new(0, 0, 40, 12);
        let layout = chart.layout(area);
        let y = layout.x_label_row().expect("an x label row");

        // Act
        let buf = draw(&chart, area);

        // Assert
        let at = layout.plot().x;
        assert_eq!(
            &row(&buf, y)[usize::from(at)..usize::from(at) + 6],
            "long 0"
        );
        assert_eq!(buf[(at, y)].style(), as_cell(fg(pal.color(pal.inactive))));
    }

    /// One bar of `opus` and `sonnet`, layer 0 and 1.
    fn two_models(opus: f64, sonnet: f64) -> Vec<BarPoint> {
        vec![BarPoint::new(opus + sonnet)
            .stack(0, 0, opus)
            .stack(1, 1, sonnet)]
    }

    fn stack(rank: usize, color_slot: usize, value: f64) -> Stack {
        BarPoint::new(0.0).stack(rank, color_slot, value).stacks[0]
    }

    #[test]
    fn given_layers_when_run_then_the_height_is_split_by_value_and_ends_at_the_top() {
        // Arrange
        let layers = [stack(0, 3, 2.5), stack(1, 5, 1.5)];

        // Act
        let split = runs(&layers, 4.0, 32);

        // Assert
        assert_eq!(split, vec![(3, 20), (5, 32)]);
    }

    #[test]
    fn given_edge_layers_when_run_then_empty_layers_have_no_run_and_the_last_reaches_the_top() {
        // Arrange
        let (empty, one) = (
            [stack(0, 3, 0.0), stack(1, 5, 3.0)],
            [stack(0, 2, 1.0), stack(1, 4, 1.0)],
        );

        // Act
        let skipped = runs(&empty, 3.0, 9);
        let thirds = runs(&one, 2.0, 7);
        let none = runs(&one, 2.0, 0);
        let bare = runs(&[], 2.0, 6);

        // Assert
        assert_eq!(skipped, vec![(5, 9)]);
        assert_eq!(thirds.last(), Some(&(4, 7)));
        assert!(none.is_empty());
        assert_eq!(bare, vec![(0, 6)]);
    }

    #[test]
    fn given_a_stacked_bar_when_drawn_then_the_edge_cell_goes_to_the_larger_layer() {
        // Arrange
        let pal = pal();
        let points = two_models(2.5, 1.5);
        let chart = BarChart::new(&points).palette(pal).stacked(true);
        let area = Rect::new(0, 0, 40, 12);
        let layout = chart.layout(area);
        let plot = layout.plot();

        // Act
        let buf = draw(&chart, area);

        // Assert
        let x = layout.bar_x(0);
        let h = plot.height;
        let cell = |r: u16| &buf[(x, plot.y + h - 1 - r)];
        assert_eq!(layout.axis().max, 4.0, "the bar fills the plot");
        assert_eq!(cell(0).fg, pal.color(pal.series[0]));
        assert_eq!(cell(h - 1).fg, pal.color(pal.series[1]));
        assert_eq!(cell(h - 1).symbol(), "\u{2584}");
        assert_eq!(cell(h - 2).symbol(), "\u{2588}");
        let colors: Vec<_> = (0..h).map(|r| cell(r).fg).collect();
        assert_eq!(colors.windows(2).filter(|w| w[0] != w[1]).count(), 1);
        assert!((0..h).all(|r| cell(r).bg == Color::Reset));
    }

    #[test]
    fn given_a_stacked_bar_when_drawn_then_it_has_no_empty_eighth_and_is_as_tall_as_the_plain_bar()
    {
        for (opus, sonnet) in [(2.5, 1.0), (0.3, 0.2), (1.0, 1.0), (3.3, 0.1), (0.05, 0.04)] {
            for height in 8..40u16 {
                // Arrange
                let points = two_models(opus, sonnet);
                let area = Rect::new(0, 0, 40, height);
                let flat = BarChart::new(&points);
                let stacked = BarChart::new(&points).stacked(true);
                let layout = flat.layout(area);
                let plot = layout.plot();
                let x = layout.bar_x(0);
                let column = |buf: &Buffer| -> Vec<String> {
                    (plot.y..plot.bottom())
                        .map(|y| buf[(x, y)].symbol().to_string())
                        .filter(|s| s != "\u{2504}")
                        .collect()
                };

                // Act
                let (a, b) = (draw(&flat, area), draw(&stacked, area));

                // Assert
                let (plain_col, stacked_col) = (column(&a), column(&b));
                assert_eq!(plain_col, stacked_col, "{opus}+{sonnet} at {height}");
                let filled: Vec<&String> = stacked_col.iter().filter(|s| *s != " ").collect();
                let (top, below) = filled.split_first().expect("a bar");
                assert!(below.iter().all(|s| *s == "\u{2588}"), "{filled:?}");
                assert!(EIGHTHS.iter().any(|g| g.to_string() == **top));
                assert_eq!(stacked.layout(area).plot(), plot);
            }
        }
    }

    #[test]
    fn given_no_color_when_a_bar_is_stacked_then_layers_are_told_apart_by_pattern() {
        // Arrange
        let points = two_models(2.0, 2.0);
        let chart = BarChart::new(&points).palette(mono()).stacked(true);
        let area = Rect::new(0, 0, 40, 12);
        let layout = chart.layout(area);
        let plot = layout.plot();

        // Act
        let buf = draw(&chart, area);

        // Assert
        let x = layout.bar_x(0);
        let low = buf[(x, plot.bottom() - 1)].symbol().to_string();
        // The top row is a half block, so the pattern shows one row below.
        let high = buf[(x, plot.y + 1)].symbol().to_string();
        assert_eq!(low, PATTERNS[0].to_string());
        assert_eq!(high, PATTERNS[1].to_string());
        assert!(buf.content().iter().all(|c| c.fg == Color::Reset));
    }

    #[test]
    fn given_a_stacked_point_without_layers_when_drawn_then_it_takes_the_first_color() {
        // Arrange
        let pal = pal();
        let points = plain(&[4.0]);
        let chart = BarChart::new(&points).palette(pal).stacked(true);
        let area = Rect::new(0, 0, 24, 8);
        let layout = chart.layout(area);

        // Act
        let buf = draw(&chart, area);

        // Assert
        let bottom = layout.plot().bottom() - 1;
        assert_eq!(buf[(layout.bar_x(0), bottom)].symbol(), "\u{2588}");
        assert_eq!(buf[(layout.bar_x(0), bottom)].fg, pal.color(pal.series[0]));
    }

    #[test]
    fn given_points_added_up_into_one_bar_when_stacked_then_layers_are_summed_by_rank() {
        // Arrange: 60 points of one 1.0 layer each in 20 columns, three a bar.
        let points: Vec<BarPoint> = (0..60)
            .map(|_| BarPoint::new(1.5).stack(0, 0, 1.0).stack(1, 1, 0.5))
            .collect();
        let pal = pal();
        let chart = BarChart::new(&points).palette(pal).stacked(true);
        let area = Rect::new(0, 0, 24, 12);
        let layout = chart.layout(area);
        assert_eq!(layout.per(), 4);

        // Act
        let buf = draw(&chart, area);

        // Assert: each bar is two thirds layer 0 under one third layer 1.
        let plot = layout.plot();
        let x = layout.bar_x(0);
        assert_eq!(buf[(x, plot.bottom() - 1)].fg, pal.color(pal.series[0]));
        assert_eq!(buf[(x, plot.y)].fg, pal.color(pal.series[1]));
    }
}
