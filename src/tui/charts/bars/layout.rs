// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The geometry of a bar chart: points in, columns and rows out.

use std::collections::BTreeMap;
use std::ops::Range;

use ratatui::layout::Rect;

use super::{BarChart, BarPoint, Stack};
use crate::tui::charts::Axis;

/// The shortest plot worth drawing, in rows.
const MIN_PLOT: u16 = 3;
/// The shortest plot that shares its panel with a row of sub labels.
const MIN_SUB_PLOT: u16 = 5;
/// The narrowest cell that holds a three letter sub label and a gap.
const SUB_LABEL_CELL: u16 = 4;
/// A bar is never drawn wider than this, so a few days do not become slabs.
const MAX_BAR: usize = 15;
/// The gap between two bars, in columns, when the bars are wider than one.
/// Bars of one column may touch.
const MIN_GAP: usize = 1;
/// The narrowest inner width that keeps a y axis.
const MIN_AXIS_WIDTH: u16 = 16;
/// The gutter of the y axis holds a blank column on each side of its labels.
const GUTTER_PADDING: u16 = 2;
/// The y labels and the bars depend on each other, so the layout is built up
/// to this many times until the label width stops changing.
const PASSES: usize = 3;
/// The label width the first pass starts from.
const FIRST_LABEL_WIDTH: u16 = 2;
/// The days of a bar cells apart that its number may repeat at, smallest
/// first: every bar, then every second, third or seventh.
const NUMBER_STEPS: [usize; 4] = [1, 2, 3, 7];

/// A label under the plot.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct XLabel {
    /// The first column of the label, counted from the left edge of the plot.
    pub column: u16,
    /// The text.
    pub text: String,
    /// The bar the label belongs to, so a cursor or today can mark it.
    pub bar: Option<usize>,
}

impl XLabel {
    /// A label at `column` that belongs to no bar.
    pub fn new(column: u16, text: impl Into<String>) -> Self {
        Self {
            column,
            text: text.into(),
            bar: None,
        }
    }

    /// Marks the label as the one of `bar`.
    #[must_use]
    pub fn of_bar(mut self, bar: usize) -> Self {
        self.bar = Some(bar);
        self
    }
}

/// Which rows the chart shows, for an inner height.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Rows {
    sub: bool,
    x: bool,
    foot: bool,
    plot: u16,
}

impl Rows {
    /// Keeps as many wanted rows as fit while the plot stays at least
    /// `MIN_PLOT` tall. The sub label row needs room for a plot of five. Rows
    /// go in this order: sub labels, foot, x labels.
    fn for_height(height: u16, sub: bool, x: bool, foot: bool) -> Rows {
        let (mut sub, mut x, mut foot) = (sub, x, foot);
        let used = |s: bool, x: bool, f: bool| u16::from(s) + u16::from(x) + u16::from(f);
        if sub && height < used(true, x, foot) + MIN_SUB_PLOT {
            sub = false;
        }
        if height < used(sub, x, foot) + MIN_PLOT {
            foot = false;
        }
        if height < used(sub, x, foot) + MIN_PLOT {
            x = false;
        }
        Rows {
            sub,
            x,
            foot,
            plot: height.saturating_sub(used(sub, x, foot)),
        }
    }
}

/// The width of every bar and of every gap for `bars` bars in `width`
/// columns. Of all the pairs that fit, the one that leaves the fewest columns
/// over wins, and the wider bar when two tie. A gap is never wider than a
/// bar, so a bar does not shrink to a stick.
fn bar_and_gap(bars: usize, width: usize) -> (usize, usize) {
    let mut best: Option<(usize, usize, usize)> = None;
    for bar in 1..=MAX_BAR {
        let min_gap = if bar == 1 { 0 } else { MIN_GAP };
        for gap in min_gap..=bar {
            let used = bars * bar + (bars - 1) * gap;
            if used > width {
                break;
            }
            let left = width - used;
            let better = best.is_none_or(|(b, _, l)| left < l || (left == l && bar > b));
            if better {
                best = Some((bar, gap, left));
            }
        }
    }
    best.map_or((1, 0), |(bar, gap, _)| (bar, gap))
}

/// The points of one bar, added up.
#[derive(Debug, Clone, PartialEq)]
struct Bucket {
    range: Range<usize>,
    value: f64,
    stacks: Vec<Stack>,
}

/// The points in groups of `per`, each added up into a bucket. Layers add up
/// by rank, in rank order.
fn buckets(points: &[BarPoint], per: usize) -> Vec<Bucket> {
    points
        .chunks(per.max(1))
        .enumerate()
        .map(|(i, group)| {
            let mut layers: BTreeMap<usize, (usize, f64)> = BTreeMap::new();
            for stack in group.iter().flat_map(|p| &p.stacks) {
                let layer = layers.entry(stack.rank).or_insert((stack.color_slot, 0.0));
                layer.1 += stack.value;
            }
            let start = i * per.max(1);
            Bucket {
                range: start..start + group.len(),
                value: group.iter().map(|p| p.value).sum(),
                stacks: layers
                    .into_iter()
                    .map(|(rank, (color_slot, value))| Stack {
                        rank,
                        color_slot,
                        value,
                    })
                    .collect(),
            }
        })
        .collect()
}

/// Which rows a chart asks for.
#[derive(Debug, Clone, Copy)]
struct Wanted {
    sub: bool,
    x: bool,
    foot: bool,
}

/// A chart laid out in an area: where each bar goes, what each one holds and
/// the scale. It is what a chart is drawn from, so a cursor lands on the bar
/// it points at. Columns and rows are in the coordinates of the buffer unless
/// a method says they count from the plot.
#[derive(Debug, Clone)]
pub struct BarLayout {
    inner: Rect,
    plot: Rect,
    sub_y: Option<u16>,
    x_y: Option<u16>,
    foot_y: Option<u16>,
    gutter: u16,
    per: usize,
    points: usize,
    bar: u16,
    gap: u16,
    margin: u16,
    buckets: Vec<Bucket>,
    axis: Axis,
    today: Option<usize>,
    cursor: Option<usize>,
    stacked: bool,
}

/// Lays `chart` out in `area`.
pub(super) fn lay_out(chart: &BarChart<'_>, area: Rect) -> BarLayout {
    // The label width depends on the scale, which depends on how many points
    // a bar holds, which depends on the label width. It settles in a pass or
    // two.
    let wanted = Wanted {
        sub: chart.sub_label.is_some(),
        x: chart.x_labels.is_some(),
        foot: chart.footer.is_some(),
    };
    let mut width = FIRST_LABEL_WIDTH;
    let mut layout = BarLayout::build(chart, area, width, wanted);
    for _ in 1..PASSES {
        let next = layout.label_width(&chart.axis_label);
        if next == width {
            break;
        }
        width = next;
        layout = BarLayout::build(chart, area, width, wanted);
    }
    layout
}

impl BarLayout {
    fn build(chart: &BarChart<'_>, area: Rect, label_width: u16, wanted: Wanted) -> BarLayout {
        let inner = Rect::new(
            area.x.saturating_add(1),
            area.y.saturating_add(1),
            area.width.saturating_sub(2),
            area.height.saturating_sub(2),
        );
        let wide = inner.width >= MIN_AXIS_WIDTH;
        let gutter = if wide {
            label_width + GUTTER_PADDING
        } else {
            0
        };
        // The blank column at the right mirrors the one before the labels.
        let plot_width = usize::from(inner.width.saturating_sub(gutter + u16::from(wide)));
        let count = chart.points.len();
        let (per, bars) = if count == 0 || plot_width == 0 {
            (1, 0)
        } else if count > plot_width {
            let per = count.div_ceil(plot_width);
            (per, count.div_ceil(per))
        } else {
            (1, count)
        };
        let (bar, gap) = if bars == 0 {
            (1, 0)
        } else {
            bar_and_gap(bars, plot_width)
        };
        let margin = if bars == 0 {
            0
        } else {
            (plot_width - (bars * bar + (bars - 1) * gap)) / 2
        };
        // A month has its dates; only the wide bars of a week get names.
        let roomy = bar + gap >= usize::from(SUB_LABEL_CELL);
        let rows = Rows::for_height(
            inner.height,
            wanted.sub && per == 1 && bars > 0 && roomy,
            wanted.x,
            wanted.foot,
        );
        let mut y = inner.y;
        let mut take = |rows: u16| {
            y = y.saturating_add(rows);
            y - rows
        };
        let plot_y = take(rows.plot);
        let sub_y = rows.sub.then(|| take(1));
        let x_y = rows.x.then(|| take(1));
        let foot_y = rows.foot.then(|| take(1));
        let buckets = buckets(chart.points, per);
        let peak = buckets.iter().map(|b| b.value).fold(0.0, f64::max);
        BarLayout {
            inner,
            plot: Rect::new(
                inner.x.saturating_add(gutter),
                plot_y,
                plot_width as u16,
                rows.plot,
            ),
            sub_y,
            x_y,
            foot_y,
            gutter,
            per,
            points: count,
            bar: bar as u16,
            gap: gap as u16,
            margin: margin as u16,
            axis: Axis::of(peak, rows.plot),
            cursor: chart.cursor.filter(|i| *i < buckets.len()),
            buckets,
            today: chart.today,
            stacked: chart.stacked,
        }
    }

    /// The widest label of the y axis in columns.
    fn label_width(&self, label: &dyn Fn(f64, f64) -> String) -> u16 {
        self.axis
            .ticks()
            .iter()
            .map(|t| label(*t, self.axis.step).chars().count() as u16)
            .max()
            .unwrap_or(FIRST_LABEL_WIDTH)
    }

    /// The inside of the panel: the area less its box.
    pub fn inner(&self) -> Rect {
        self.inner
    }

    /// Where the bars go. Its height is zero when the panel is too short.
    pub fn plot(&self) -> Rect {
        self.plot
    }

    /// The columns of the y axis: its labels and a blank one on each side.
    /// Zero when the panel is too narrow for an axis.
    pub fn gutter(&self) -> u16 {
        self.gutter
    }

    /// The row of sub labels, if the chart has room for one.
    pub fn sub_label_row(&self) -> Option<u16> {
        self.sub_y
    }

    /// The row of x labels, if the chart has room for one.
    pub fn x_label_row(&self) -> Option<u16> {
        self.x_y
    }

    /// Where the footer goes: as wide as the plot and its labels.
    pub fn footer_area(&self) -> Option<Rect> {
        let pad = u16::from(self.gutter > 0);
        self.foot_y.map(|y| {
            Rect::new(
                self.inner.x.saturating_add(pad),
                y,
                self.inner.width.saturating_sub(2 * pad),
                1,
            )
        })
    }

    /// The y axis, scaled to the tallest bar.
    pub fn axis(&self) -> Axis {
        self.axis
    }

    /// How many points one bar adds up.
    pub fn per(&self) -> usize {
        self.per
    }

    /// The number of bars.
    pub fn bar_count(&self) -> usize {
        self.buckets.len()
    }

    /// The columns every bar fills.
    pub fn bar_width(&self) -> u16 {
        self.bar
    }

    /// The columns between two bars, the same for every pair.
    pub fn gap(&self) -> u16 {
        self.gap
    }

    /// The columns of a cell: a bar and the gap after it. Every cell is as
    /// wide as the next.
    pub fn cell_width(&self) -> u16 {
        self.bar + self.gap
    }

    /// The empty columns before the first bar. The same number follows the
    /// last bar, give or take one.
    pub fn margin(&self) -> u16 {
        self.margin
    }

    /// The columns from the left of the plot to the end of the last bar.
    pub fn span(&self) -> usize {
        self.bar_count()
            .checked_sub(1)
            .map_or(0, |last| self.offset(last) + usize::from(self.bar))
    }

    /// The first column of bar `i` from the left of the plot.
    fn offset(&self, i: usize) -> usize {
        usize::from(self.margin) + i * usize::from(self.cell_width())
    }

    /// The first column of bar `i` on screen. Past the last bar it is where
    /// that bar would start.
    pub fn bar_x(&self, i: usize) -> u16 {
        self.plot.x.saturating_add(self.offset(i) as u16)
    }

    /// The bar whose cell, its columns and the gap after it, holds the screen
    /// `column`. The margins and anything outside the plot hold none.
    pub fn bar_at(&self, column: u16) -> Option<usize> {
        let from_plot = usize::from(column.checked_sub(self.plot.x)?);
        let from_first = from_plot.checked_sub(usize::from(self.margin))?;
        let i = from_first / usize::from(self.cell_width());
        (from_plot < usize::from(self.plot.width) && i < self.bar_count()).then_some(i)
    }

    /// The points bar `i` adds up, as indexes into the points of the chart.
    pub fn range(&self, i: usize) -> Option<Range<usize>> {
        self.buckets.get(i).map(|b| b.range.clone())
    }

    /// The bar that holds point `point`.
    pub fn bar_of(&self, point: usize) -> Option<usize> {
        (point < self.points).then(|| point / self.per)
    }

    /// The value of bar `i`, its points added up. Zero past the last bar.
    pub fn value(&self, i: usize) -> f64 {
        self.buckets.get(i).map_or(0.0, |b| b.value)
    }

    /// The layers of bar `i`, its points' layers added up by rank, lowest
    /// first. Empty past the last bar or for points without layers.
    pub fn stacks(&self, i: usize) -> &[Stack] {
        self.buckets.get(i).map_or(&[], |b| &b.stacks)
    }

    /// The value of the tallest bar, zero when there is none.
    pub fn peak(&self) -> f64 {
        self.buckets.iter().map(|b| b.value).fold(0.0, f64::max)
    }

    /// The tallest bar, the first of equals, if any bar has a value.
    pub fn peak_index(&self) -> Option<usize> {
        let mut best: Option<(usize, f64)> = None;
        for (i, b) in self.buckets.iter().enumerate() {
            if b.value > 0.0 && best.is_none_or(|(_, top)| b.value > top) {
                best = Some((i, b.value));
            }
        }
        best.map(|(i, _)| i)
    }

    /// The bar a readout shows before the cursor is moved: the one holding
    /// today, else the newest.
    pub fn default_index(&self) -> Option<usize> {
        self.today_bar().or_else(|| self.bar_count().checked_sub(1))
    }

    /// The bar that holds today, if today is among the points.
    pub fn today_bar(&self) -> Option<usize> {
        self.today.and_then(|point| self.bar_of(point))
    }

    /// The bar the cursor is on, if it is on a bar of this layout.
    pub fn cursor(&self) -> Option<usize> {
        self.cursor
    }

    /// Whether each bar is drawn in its layers.
    pub fn is_stacked(&self) -> bool {
        self.stacked
    }

    /// Whether bar `i` carries a label when every `step` bars do. The first
    /// and the last bar always do.
    fn shows_number(i: usize, last: usize, step: usize) -> bool {
        i.is_multiple_of(step) || i == last
    }

    /// Where the label of bar `i` ends, from the left of the plot.
    fn label_end(&self, i: usize, label: &str) -> usize {
        self.offset(i) + label.chars().count()
    }

    /// How many bars apart the labels are: every bar when each cell holds a
    /// label and a gap, else every second, third or seventh, the smallest
    /// step that keeps the regular labels clear of each other.
    fn number_step(&self, labels: &[String]) -> usize {
        let last = labels.len().saturating_sub(1);
        NUMBER_STEPS
            .into_iter()
            .find(|step| {
                let shown: Vec<usize> = (0..=last).filter(|i| i.is_multiple_of(*step)).collect();
                shown
                    .windows(2)
                    .all(|w| self.label_end(w[0], &labels[w[0]]) < self.offset(w[1]))
            })
            .unwrap_or(usize::MAX)
    }

    /// One label per bar, as many as fit without touching, each under the
    /// start of its bar. `label` is the text of a bar. The first and the last
    /// bar always have one, and when the last is too close to the one before
    /// it the one before is left out. A label wider than the room left ends
    /// at the edge of the plot.
    pub fn tick_labels(&self, label: impl Fn(usize) -> String) -> Vec<XLabel> {
        let labels: Vec<String> = (0..self.bar_count()).map(label).collect();
        let last = labels.len().saturating_sub(1);
        let step = self.number_step(&labels);
        let plot_width = usize::from(self.plot.width);
        (0..labels.len())
            .filter(|i| Self::shows_number(*i, last, step))
            .filter(|i| {
                // The label leaves a column free before the next one shown.
                let end = self.label_end(*i, &labels[*i]);
                match (i + 1..=last).find(|j| Self::shows_number(*j, last, step)) {
                    Some(j) => end < self.offset(j) || *i == last,
                    None => true,
                }
            })
            .map(|i| {
                let width = labels[i].chars().count();
                let column = self.offset(i).min(plot_width.saturating_sub(width));
                XLabel::new(column as u16, labels[i].clone()).of_bar(i)
            })
            .collect()
    }

    /// Up to three labels under the plot, the first, the middle and the last
    /// bar, as many as fit without touching. `long` and `short` word the
    /// first point of a bar, or the last point of the last bar; the long form
    /// is tried first, then the short one, then the short one without the
    /// middle label. Only the first label is left when none fit.
    pub fn spread_labels(
        &self,
        long: impl Fn(usize) -> String,
        short: impl Fn(usize) -> String,
    ) -> Vec<XLabel> {
        let (Some(first), Some(last)) = (self.buckets.first(), self.buckets.last()) else {
            return Vec::new();
        };
        let bars = self.buckets.len();
        let span = self.span();
        let width = usize::from(self.plot.width);
        let pick = |word: &dyn Fn(usize) -> String| -> Vec<(usize, String)> {
            let last_label = word(last.range.end - 1);
            let mut out = vec![(0, word(first.range.start))];
            if bars > 1 {
                out.push((span.saturating_sub(last_label.chars().count()), last_label));
            }
            if bars > 2 {
                let label = word(self.buckets[bars / 2].range.start);
                let at = self
                    .offset(bars / 2)
                    .min(span.saturating_sub(label.chars().count()));
                out.push((at, label));
            }
            out.sort_by_key(|(at, _)| *at);
            out
        };
        let fits = |labels: &[(usize, String)]| {
            labels
                .windows(2)
                .all(|w| w[0].0 + w[0].1.chars().count() < w[1].0)
                && labels
                    .last()
                    .is_some_and(|(at, l)| at + l.chars().count() <= width)
        };
        let drop_middle = |mut labels: Vec<(usize, String)>| {
            if labels.len() == 3 {
                labels.remove(1);
            }
            labels
        };
        let chosen = [pick(&long), pick(&short), drop_middle(pick(&short))]
            .into_iter()
            .find(|labels| fits(labels))
            .unwrap_or_else(|| vec![(0, short(first.range.start))]);
        chosen
            .into_iter()
            .map(|(at, text)| XLabel::new(at as u16, text))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::super::{BarChart, BarPoint};
    use super::*;
    use ratatui::layout::Rect;
    use ratatui::text::Line;

    /// A chart with every optional row wanted and a four column axis label.
    fn chart(points: &[BarPoint]) -> BarChart<'_> {
        BarChart::new(points)
            .axis_label(|_, _| "abcd".to_string())
            .x_labels(|_| Vec::new())
            .sub_label(|_, _, _| String::new())
            .footer(|_, _| Line::default())
    }

    fn points(values: &[f64]) -> Vec<BarPoint> {
        values.iter().map(|v| BarPoint::new(*v)).collect()
    }

    fn layout_of(values: &[f64], area: Rect) -> BarLayout {
        chart(&points(values)).layout(area)
    }

    /// The label of an axis in dollars, as a tool would word it.
    fn dollars(value: f64, _step: f64) -> String {
        format!("${value}")
    }

    #[test]
    fn rows_keep_the_plot_at_least_three_tall_and_drop_rows_in_order() {
        // (height, weekdays wanted, [weekdays, foot, dates], plot rows)
        for (height, wanted, [weekdays, foot, dates], plot) in [
            (9, true, [true, true, true], 6),
            (8, true, [true, true, true], 5),
            (7, true, [false, true, true], 5),
            (5, false, [false, true, true], 3),
            (4, false, [false, false, true], 3),
            (3, false, [false, false, false], 3),
            (1, false, [false, false, false], 1),
            (0, true, [false, false, false], 0),
        ] {
            // Arrange
            let want = Rows {
                sub: weekdays,
                x: dates,
                foot,
                plot,
            };

            // Act
            let rows = Rows::for_height(height, wanted, true, true);

            // Assert
            assert_eq!(rows, want, "height {height}");
        }
    }

    #[test]
    fn given_rows_that_are_not_wanted_when_the_height_is_ample_then_they_stay_out() {
        // Arrange
        let height = 12;

        // Act
        let rows = Rows::for_height(height, false, false, true);

        // Assert
        let want = Rows {
            sub: false,
            x: false,
            foot: true,
            plot: 11,
        };
        assert_eq!(rows, want);
    }

    #[test]
    fn the_pair_that_wastes_the_fewest_columns_wins_and_wider_bars_win_ties() {
        // (bars, width, bar, gap)
        for (bars, width, want) in [
            // 3 and 1 leave 5; 2 and 3 would leave none but a gap wider than
            // a bar is not tried, and 4 and 1 (34) does not fit.
            (7, 32, (3, 1)),
            // 10 and 7 fill 112 columns exactly.
            (7, 112, (10, 7)),
            (30, 100, (2, 1)),
            // One bar takes the widest it may.
            (1, 100, (MAX_BAR, 0)),
            // Bars of one column may touch.
            (30, 30, (1, 0)),
            // 2 and 1 fill 11 columns; 1 and 2 would leave one.
            (4, 11, (2, 1)),
        ] {
            // Act
            let got = bar_and_gap(bars, width);

            // Assert
            assert_eq!(got.0, want.0, "{bars} bars in {width}");
            if bars > 1 {
                assert_eq!(got.1, want.1, "{bars} bars in {width}");
            }
        }
    }

    #[test]
    fn given_bars_that_do_not_fit_when_pairing_then_one_column_and_no_gap() {
        // Arrange
        let (bars, width) = (10, 5);

        // Act
        let got = bar_and_gap(bars, width);

        // Assert
        assert_eq!(got, (1, 0));
    }

    #[test]
    fn every_bar_and_every_gap_is_equal_whatever_the_panel_width() {
        for panel_width in 30..=140 {
            for days in 1..=31 {
                // Arrange
                let values = vec![1.0; days];
                let at = format!("{panel_width} wide, {days} days");

                // Act
                let l = layout_of(&values, Rect::new(0, 0, panel_width, 10));

                // Assert
                let plot_width = usize::from(l.plot().width);
                assert_eq!(l.bar_count(), days.div_ceil(l.per()), "{at}");
                let bar = l.bar_width();
                assert!(bar >= 1, "{at}");
                for i in 1..l.bar_count() {
                    let step = l.bar_x(i) - l.bar_x(i - 1);
                    assert_eq!(step, bar + l.gap(), "{at}: bar {i}");
                }
                assert!(l.gap() >= u16::from(bar > 1), "{at}");
                // The margin is even on both sides, within one column.
                let right = plot_width - l.span();
                let left = usize::from(l.margin());
                assert_eq!(l.bar_x(0) - l.plot().x, l.margin(), "{at}");
                assert!(right >= left && right - left <= 1, "{at}: {left} {right}");
            }
        }
    }

    #[test]
    fn given_a_month_in_a_hundred_columns_then_bars_are_equal_and_the_margin_even() {
        // Arrange
        let area = Rect::new(0, 0, 109, 10);

        // Act
        let l = layout_of(&[1.0; 30], area);

        // Assert
        assert_eq!(l.plot().width, 100);
        assert_eq!((l.bar_width(), l.gap()), (2, 1));
        assert_eq!(l.margin(), 5);
        assert_eq!(l.cell_width(), 3);
    }

    #[test]
    fn given_a_week_in_a_wide_panel_then_the_last_bar_reaches_the_plot_edge() {
        // Arrange
        // 119 inner columns less a 6 column gutter and the blank one at the
        // right leave 112 for seven bars.
        let area = Rect::new(0, 0, 121, 12);

        // Act
        let l = layout_of(&[1.0; 7], area);

        // Assert
        assert_eq!(l.plot().width, 112);
        assert_eq!((l.bar_width(), l.gap(), l.margin()), (10, 7, 0));
        assert_eq!(l.span(), 112);
    }

    #[test]
    fn given_one_to_two_hundred_days_then_bars_never_overlap_or_leave_the_plot() {
        for days in 1..200 {
            // Arrange
            let values = vec![1.0; days];

            // Act
            let l = layout_of(&values, Rect::new(0, 0, 40, 10));

            // Assert
            let mut end = 0;
            for i in 0..l.bar_count() {
                let from = l.bar_x(i) - l.plot().x;
                assert!(from >= end, "{days}");
                assert!(from + l.bar_width() <= l.plot().width, "{days}");
                end = from + l.cell_width();
            }
        }
    }

    #[test]
    fn given_thirty_days_in_forty_columns_then_one_column_bars_touch() {
        // Arrange
        let area = Rect::new(0, 0, 40, 10);

        // Act
        let l = layout_of(&[1.0; 30], area);

        // Assert
        assert_eq!((l.per(), l.bar_count()), (1, 30));
        assert_eq!((l.bar_width(), l.gap(), l.cell_width()), (1, 0, 1));
    }

    #[test]
    fn given_seven_days_in_forty_columns_then_every_cell_is_a_bar_and_a_gap() {
        // Arrange
        let area = Rect::new(0, 0, 40, 10);

        // Act
        let l = layout_of(&[1.0; 7], area);

        // Assert
        assert_eq!(l.plot().width, 31);
        assert_eq!((l.bar_width(), l.gap()), (3, 1));
        assert_eq!(l.cell_width(), 4);
    }

    #[test]
    fn given_one_day_then_the_bar_takes_the_widest_it_may() {
        // Arrange
        let area = Rect::new(0, 0, 40, 10);

        // Act
        let l = layout_of(&[1.0], area);

        // Assert
        assert_eq!(l.bar_width(), 15);
        assert_eq!(l.bar_count(), 1);
    }

    #[test]
    fn given_more_points_than_columns_then_points_are_added_up_per_bar() {
        // (points, per, bars) in a 31 column plot
        for (days, per, bars) in [
            (90, 3, 30),
            (400, 13, 31),
            (33, 2, 17),
            (31, 1, 31),
            (32, 2, 16),
        ] {
            // Arrange
            let values = vec![1.0; days];

            // Act
            let l = layout_of(&values, Rect::new(0, 0, 40, 10));

            // Assert
            assert_eq!((l.per(), l.bar_count()), (per, bars), "{days} points");
            assert_eq!(l.value(0), per as f64, "{days} points");
        }
    }

    #[test]
    fn given_no_points_then_there_are_no_bars_and_the_scale_still_exists() {
        // Arrange
        let area = Rect::new(0, 0, 40, 12);

        // Act
        let l = layout_of(&[], area);

        // Assert
        assert_eq!(l.bar_count(), 0);
        assert_eq!(l.peak(), 0.0);
        assert_eq!(l.peak_index(), None);
        assert_eq!(l.default_index(), None);
        assert_eq!(l.bar_at(10), None);
        assert_eq!(l.span(), 0);
        assert_eq!(l.axis().max, 1.0);
        assert_eq!(l.sub_label_row(), None);
    }

    #[test]
    fn given_one_point_then_one_bar_holds_it_and_is_the_default() {
        // Arrange
        let area = Rect::new(0, 0, 40, 12);

        // Act
        let l = layout_of(&[2.5], area);

        // Assert
        assert_eq!(l.bar_count(), 1);
        assert_eq!(l.range(0), Some(0..1));
        assert_eq!(l.value(0), 2.5);
        assert_eq!(l.peak(), 2.5);
        assert_eq!(l.peak_index(), Some(0));
        assert_eq!(l.default_index(), Some(0));
    }

    #[test]
    fn given_all_zero_points_then_no_bar_is_the_peak_and_the_axis_is_unit() {
        // Arrange
        let area = Rect::new(0, 0, 40, 12);

        // Act
        let l = layout_of(&[0.0, 0.0, 0.0], area);

        // Assert
        assert_eq!(l.peak(), 0.0);
        assert_eq!(l.peak_index(), None);
        assert_eq!(l.axis().max, 1.0);
        assert_eq!(l.default_index(), Some(2));
    }

    #[test]
    fn given_nan_negative_or_infinite_points_then_they_count_as_zero() {
        // Arrange
        let values = [f64::NAN, -3.0, f64::INFINITY, f64::NEG_INFINITY, 2.0];

        // Act
        let l = layout_of(&values, Rect::new(0, 0, 40, 12));

        // Assert
        let got: Vec<f64> = (0..l.bar_count()).map(|i| l.value(i)).collect();
        assert_eq!(got, [0.0, 0.0, 0.0, 0.0, 2.0]);
        assert_eq!(l.peak(), 2.0);
        assert_eq!(l.peak_index(), Some(4));
    }

    #[test]
    fn given_nan_and_negative_stack_values_then_they_count_as_zero() {
        // Arrange
        let pts = [BarPoint::new(1.0)
            .stack(0, 3, f64::NAN)
            .stack(1, 4, -2.0)
            .stack(2, 5, 1.0)];

        // Act
        let l = BarChart::new(&pts).layout(Rect::new(0, 0, 40, 12));

        // Assert
        let got: Vec<(usize, usize, f64)> = l
            .stacks(0)
            .iter()
            .map(|s| (s.rank, s.color_slot, s.value))
            .collect();
        assert_eq!(got, [(0, 3, 0.0), (1, 4, 0.0), (2, 5, 1.0)]);
    }

    #[test]
    fn given_a_zero_width_or_height_area_then_the_layout_is_empty_without_panic() {
        for (w, h) in [(0, 0), (0, 12), (40, 0), (1, 1), (2, 2), (2, 12), (40, 2)] {
            // Arrange
            let area = Rect::new(3, 4, w, h);

            // Act
            let l = layout_of(&[1.0, 2.0, 3.0], area);

            // Assert
            assert_eq!(l.plot().area(), 0, "{w}x{h}");
            assert_eq!(l.sub_label_row(), None, "{w}x{h}");
            assert_eq!(l.peak_index(), Some(2), "{w}x{h}");
        }
    }

    #[test]
    fn given_a_chart_at_every_size_then_the_plot_stays_inside_the_panel() {
        // Arrange
        let values = vec![1.0; 45];
        let pts = points(&values);

        for w in 0..70 {
            for h in 0..22 {
                let area = Rect::new(0, 0, w, h);

                // Act
                let l = chart(&pts).cursor(Some(3)).layout(area);
                let empty = chart(&[]).layout(area);

                // Assert
                if w >= 3 && h >= 3 {
                    assert!(l.plot().height + 2 <= h, "{w}x{h}");
                }
                assert!(l.plot().right() <= area.right().max(l.plot().x), "{w}x{h}");
                assert_eq!(empty.bar_count(), 0, "{w}x{h}");
            }
        }
    }

    #[test]
    fn given_a_week_then_the_rows_stack_under_the_plot_in_order() {
        // Arrange
        let area = Rect::new(0, 0, 40, 14);

        // Act
        let l = layout_of(&[1.0; 7], area);

        // Assert
        assert_eq!(l.inner(), Rect::new(1, 1, 38, 12));
        assert_eq!(l.plot().y, 1);
        assert_eq!(l.plot().height, 9);
        assert_eq!(l.sub_label_row(), Some(10));
        assert_eq!(l.x_label_row(), Some(11));
        assert_eq!(l.footer_area(), Some(Rect::new(2, 12, 36, 1)));
    }

    #[test]
    fn given_a_month_or_a_short_panel_then_there_is_no_sub_label_row() {
        for (days, height) in [(30, 14), (7, 9)] {
            // Arrange
            let values = vec![1.0; days];

            // Act
            let l = layout_of(&values, Rect::new(0, 0, 40, height));

            // Assert
            assert_eq!(l.sub_label_row(), None, "{days} days, height {height}");
        }
    }

    #[test]
    fn given_no_sub_label_closure_then_the_row_is_never_reserved() {
        // Arrange
        let pts = points(&[1.0; 7]);
        let chart = BarChart::new(&pts)
            .x_labels(|_| Vec::new())
            .footer(|_, _| Line::default());

        // Act
        let l = chart.layout(Rect::new(0, 0, 40, 14));

        // Assert
        assert_eq!(l.sub_label_row(), None);
        assert_eq!(l.plot().height, 10);
    }

    #[test]
    fn given_bars_that_hold_several_points_then_there_is_no_sub_label_row() {
        // Arrange
        let values = vec![1.0; 90];

        // Act
        let l = layout_of(&values, Rect::new(0, 0, 60, 14));

        // Assert
        assert!(l.per() > 1);
        assert_eq!(l.sub_label_row(), None);
    }

    #[test]
    fn given_a_narrow_panel_then_the_axis_gutter_is_dropped_but_the_bars_stay() {
        // Arrange
        let area = Rect::new(0, 0, 14, 10);

        // Act
        let l = layout_of(&[1.0, 2.0, 3.0], area);

        // Assert
        assert_eq!(l.gutter(), 0);
        assert_eq!(l.plot().x, 1);
        assert_eq!(l.bar_count(), 3);
    }

    #[test]
    fn given_a_wide_enough_panel_then_the_gutter_is_the_label_width_and_two_blanks() {
        // Arrange
        let area = Rect::new(0, 0, 40, 12);

        // Act
        let l = layout_of(&[1.0, 2.0, 3.0], area);

        // Assert
        assert_eq!(l.gutter(), 6);
        assert_eq!(l.plot().x, 7);
        assert_eq!(l.plot().width, 31);
    }

    #[test]
    fn given_axis_labels_of_other_widths_then_the_gutter_settles_on_the_widest() {
        // Arrange
        let pts = points(&[1.0, 4.1, 0.5]);
        let chart = chart(&pts).axis_label(dollars);

        // Act
        let l = chart.layout(Rect::new(0, 0, 40, 18));

        // Assert
        // The ticks run $0, $1 ... $6, so no label is wider than two columns.
        assert_eq!(l.axis().max, 6.0);
        assert_eq!(l.gutter(), 4);
    }

    #[test]
    fn given_a_range_wider_than_the_plot_then_the_axis_follows_the_added_up_bars() {
        // Arrange
        let pts = points(&[1.0; 90]);
        let chart = chart(&pts).axis_label(dollars);

        // Act
        let l = chart.layout(Rect::new(0, 0, 40, 12));

        // Assert
        assert_eq!(l.per(), 3);
        assert_eq!(l.bar_count(), 30);
        assert_eq!(l.axis().max, 4.0);
        assert_eq!(l.bar_of(7), Some(2));
        assert_eq!(l.bar_of(900), None);
        assert_eq!(l.range(2), Some(6..9));
        assert_eq!(l.range(29), Some(87..90));
        assert_eq!(l.range(30), None);
    }

    #[test]
    fn given_a_last_bar_that_is_short_then_its_range_ends_at_the_last_point() {
        // Arrange
        let values = vec![1.0; 100];

        // Act
        let l = layout_of(&values, Rect::new(0, 0, 40, 12));

        // Assert
        assert_eq!(l.per(), 4);
        assert_eq!(l.bar_count(), 25);
        assert_eq!(l.range(24), Some(96..100));
        assert_eq!(l.bar_of(99), Some(24));
    }

    #[test]
    fn given_three_points_then_the_peak_index_is_the_tallest_bar() {
        // Arrange
        let area = Rect::new(0, 0, 40, 12);

        // Act
        let l = layout_of(&[1.0, 9.0, 2.0], area);

        // Assert
        assert_eq!(l.peak(), 9.0);
        assert_eq!(l.peak_index(), Some(1));
    }

    #[test]
    fn given_two_equal_peaks_then_the_first_is_the_peak_index() {
        // Arrange
        let area = Rect::new(0, 0, 40, 12);

        // Act
        let l = layout_of(&[4.0, 4.0], area);

        // Assert
        assert_eq!(l.peak_index(), Some(0));
    }

    #[test]
    fn given_today_when_asking_the_default_then_the_bar_holding_it_wins() {
        // (today point, default bar)
        for (today, want) in [(Some(1), Some(1)), (Some(99), Some(3)), (None, Some(3))] {
            // Arrange
            let pts = points(&[2.0, 4.0, 0.0, 0.0]);
            let chart = chart(&pts).today(today);

            // Act
            let l = chart.layout(Rect::new(0, 0, 40, 12));

            // Assert
            assert_eq!(l.default_index(), want, "today {today:?}");
            assert_eq!(l.today_bar(), today.filter(|t| *t < 4), "today {today:?}");
        }
    }

    #[test]
    fn given_a_cursor_past_the_last_bar_then_the_layout_drops_it() {
        for (cursor, want) in [(Some(1), Some(1)), (Some(2), None), (None, None)] {
            // Arrange
            let pts = points(&[1.0, 2.0]);
            let chart = chart(&pts).cursor(cursor);

            // Act
            let l = chart.layout(Rect::new(0, 0, 40, 12));

            // Assert
            assert_eq!(l.cursor(), want, "cursor {cursor:?}");
        }
    }

    #[test]
    fn given_the_stacked_flag_then_the_layout_reports_it() {
        // Arrange
        let pts = points(&[1.0]);

        // Act
        let plain = chart(&pts).layout(Rect::new(0, 0, 40, 12));
        let stacked = chart(&pts).stacked(true).layout(Rect::new(0, 0, 40, 12));

        // Assert
        assert!(!plain.is_stacked());
        assert!(stacked.is_stacked());
    }

    #[test]
    fn given_stacks_in_several_points_then_a_bar_adds_them_up_by_rank() {
        // Arrange
        let pts = [
            BarPoint::new(3.0).stack(1, 5, 1.0).stack(0, 2, 2.0),
            BarPoint::new(2.0).stack(0, 2, 1.5).stack(2, 7, 0.5),
            BarPoint::new(1.0).stack(1, 5, 1.0),
        ];

        // Act
        let l = BarChart::new(&pts).layout(Rect::new(0, 0, 3, 12));

        // Assert
        assert_eq!(l.per(), 3);
        assert_eq!(l.value(0), 6.0);
        let got: Vec<(usize, usize, f64)> = l
            .stacks(0)
            .iter()
            .map(|s| (s.rank, s.color_slot, s.value))
            .collect();
        assert_eq!(got, [(0, 2, 3.5), (1, 5, 2.0), (2, 7, 0.5)]);
        assert!(l.stacks(1).is_empty());
    }

    #[test]
    fn given_a_column_when_asking_the_bar_then_a_cell_covers_its_bar_and_gap() {
        // Arrange
        // Seven bars of 3 columns and 1 gap in a 31 column plot at x 7 leave
        // a margin of 2 and start the first bar at column 9.
        let l = layout_of(&[1.0; 7], Rect::new(0, 0, 40, 12));
        assert_eq!(l.bar_x(0), 9);

        for (column, want) in [
            (0, None),
            (6, None),
            (7, None),
            (8, None),
            (9, Some(0)),
            (11, Some(0)),
            (12, Some(0)),
            (13, Some(1)),
            (33, Some(6)),
            (36, Some(6)),
            (37, None),
            (38, None),
            (200, None),
        ] {
            // Act
            let got = l.bar_at(column);

            // Assert
            assert_eq!(got, want, "column {column}");
        }
    }

    #[test]
    fn given_a_panel_away_from_the_origin_then_columns_are_absolute() {
        // Arrange
        let l = layout_of(&[1.0; 7], Rect::new(10, 5, 40, 12));

        // Act
        let first = l.bar_at(l.bar_x(0));
        let before = l.bar_at(l.plot().x - 1);

        // Assert
        assert_eq!(l.plot().x, 17);
        assert_eq!(first, Some(0));
        assert_eq!(before, None);
    }

    /// The day of the month of a series that starts on the 5th and runs on
    /// into the next month at 31.
    fn day_number(point: usize) -> String {
        ((4 + point) % 31 + 1).to_string()
    }

    fn numbers(labels: &[XLabel]) -> Vec<(u16, String)> {
        labels
            .iter()
            .map(|l| (l.column, l.text.clone()))
            .collect::<Vec<_>>()
    }

    #[test]
    fn given_a_wide_panel_when_numbering_a_month_then_every_bar_has_a_number() {
        // Arrange
        let l = layout_of(&[1.0; 31], Rect::new(0, 0, 120, 12));

        // Act
        let labels = l.tick_labels(|bar| day_number(l.range(bar).unwrap().start));

        // Assert
        assert_eq!(labels.len(), 31);
        assert_eq!(labels[0].text, "5");
        assert_eq!(labels[30].text, "4");
        assert!(labels.iter().enumerate().all(|(i, x)| x.bar == Some(i)));
    }

    fn pairs(list: &[(u16, &str)]) -> Vec<(u16, String)> {
        list.iter().map(|&(c, t)| (c, t.to_string())).collect()
    }

    #[test]
    fn given_a_narrow_panel_when_numbering_a_month_then_fewer_numbers_keep_a_column_free() {
        let want = |width: u16| match width {
            40 => pairs(&[
                (0, "5"),
                (3, "8"),
                (6, "11"),
                (9, "14"),
                (12, "17"),
                (15, "20"),
                (18, "23"),
                (21, "26"),
                (24, "29"),
                (27, "1"),
                (30, "4"),
            ]),
            50 => pairs(&[
                (5, "5"),
                (8, "8"),
                (11, "11"),
                (14, "14"),
                (17, "17"),
                (20, "20"),
                (23, "23"),
                (26, "26"),
                (29, "29"),
                (32, "1"),
                (35, "4"),
            ]),
            60 => pairs(&[
                (10, "5"),
                (13, "8"),
                (16, "11"),
                (19, "14"),
                (22, "17"),
                (25, "20"),
                (28, "23"),
                (31, "26"),
                (34, "29"),
                (37, "1"),
                (40, "4"),
            ]),
            _ => pairs(&[
                (15, "5"),
                (19, "7"),
                (23, "9"),
                (27, "11"),
                (31, "13"),
                (35, "15"),
                (39, "17"),
                (43, "19"),
                (47, "21"),
                (51, "23"),
                (55, "25"),
                (59, "27"),
                (63, "29"),
                (67, "31"),
                (71, "2"),
                (75, "4"),
            ]),
        };
        for width in [40, 50, 60, 100] {
            // Arrange
            let l = layout_of(&[1.0; 31], Rect::new(0, 0, width, 12));

            // Act
            let labels = l.tick_labels(day_number);

            // Assert
            assert_eq!(l.per(), 1, "{width}");
            assert_eq!(numbers(&labels), want(width), "{width}");
        }
    }

    #[test]
    fn given_a_month_in_forty_columns_when_numbering_then_every_third_bar_is_shown() {
        // Arrange
        // 31 one column bars: a two digit number does not fit before the next
        // bar, so only every third number is clear of its neighbour.
        let l = layout_of(&[1.0; 31], Rect::new(0, 0, 40, 12));

        // Act
        let labels = l.tick_labels(day_number);

        // Assert
        let text: Vec<String> = numbers(&labels).into_iter().map(|(_, t)| t).collect();
        assert_eq!(
            text,
            ["5", "8", "11", "14", "17", "20", "23", "26", "29", "1", "4"]
        );
    }

    #[test]
    fn given_the_last_bar_is_wider_than_its_cell_then_its_number_ends_at_the_plot_edge() {
        // Arrange
        let l = layout_of(&[1.0; 31], Rect::new(0, 0, 40, 12));

        // Act
        let labels = l.tick_labels(|bar| format!("{}", 1000 + bar));

        // Assert
        let last = labels.last().expect("a label");
        assert_eq!(last.bar, Some(30));
        assert_eq!(last.column + 4, l.plot().width);
    }

    #[test]
    fn given_no_bars_when_numbering_then_there_are_no_labels() {
        // Arrange
        let l = layout_of(&[], Rect::new(0, 0, 40, 12));

        // Act
        let labels = l.tick_labels(|bar| bar.to_string());

        // Assert
        assert!(labels.is_empty());
    }

    #[test]
    fn given_a_week_when_numbering_then_each_number_sits_on_its_bar() {
        // Arrange
        let l = layout_of(&[1.0; 7], Rect::new(0, 0, 60, 14));

        // Act
        let labels = l.tick_labels(day_number);

        // Assert
        let want: Vec<(u16, String)> = (0..7)
            .map(|i| (l.bar_x(i) - l.plot().x, (5 + i).to_string()))
            .collect();
        assert_eq!(numbers(&labels), want);
    }

    fn long(point: usize) -> String {
        format!("2026-08-{:02}", point + 5)
    }

    fn short(point: usize) -> String {
        format!("08-{:02}", point + 5)
    }

    #[test]
    fn given_one_bar_per_day_when_spreading_labels_then_first_middle_and_last_with_years_fit() {
        // Arrange
        let l = layout_of(&[1.0; 90], Rect::new(0, 0, 100, 12));

        // Act
        let labels = l.spread_labels(long, short);

        // Assert
        assert_eq!(l.per(), 1, "ninety days fit a hundred columns as bars");
        assert_eq!(
            numbers(&labels),
            pairs(&[(0, "2026-08-05"), (45, "2026-08-50"), (80, "2026-08-94")])
        );
    }

    #[test]
    fn given_a_three_column_panel_when_numbering_then_the_label_sits_on_the_plot_column_not_over_the_border(
    ) {
        // Arrange
        // The original drew this label one column left, over the border.
        let l = layout_of(&[1.0; 3], Rect::new(0, 0, 3, 12));

        // Act
        let labels = l.tick_labels(|bar| bar.to_string());

        // Assert
        assert_eq!(l.plot().x, 1);
        assert_eq!(l.plot().width, 1);
        assert_eq!(numbers(&labels), pairs(&[(0, "0")]));
    }

    #[test]
    fn given_bars_of_several_days_when_spreading_labels_then_the_forms_shrink_to_fit() {
        // (panel width, points, expected (column, text))
        let cases: [(u16, &[(u16, &str)]); 3] = [
            (
                70,
                &[(0, "2026-08-05"), (30, "2026-08-105"), (44, "2026-08-204")],
            ),
            (40, &[(0, "08-05"), (15, "08-103"), (24, "08-204")]),
            (20, &[(0, "08-05")]),
        ];
        for (width, want) in cases {
            // Arrange
            let l = layout_of(&[1.0; 200], Rect::new(0, 0, width, 12));

            // Act
            let labels = l.spread_labels(long, short);

            // Assert
            let got: Vec<(u16, &str)> =
                labels.iter().map(|x| (x.column, x.text.as_str())).collect();
            assert_eq!(got, want, "{width} wide");
            assert!(labels.iter().all(|x| x.bar.is_none()));
        }
    }

    #[test]
    fn given_no_bars_when_spreading_labels_then_there_are_none() {
        // Arrange
        let l = layout_of(&[], Rect::new(0, 0, 40, 12));

        // Act
        let labels = l.spread_labels(long, short);

        // Assert
        assert!(labels.is_empty());
    }
}
