// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! A burn-up chart: how much of one limit is used over its period, as filled
//! columns, a dotted projection to the period end, horizontal lines at the
//! chosen shares of the limit, and markers where those are crossed. Every line
//! has its own glyph, so the chart reads the same without color. Where the
//! terminal can show Braille the plot is drawn as dots, four times as fine
//! vertically; the solid glyphs stay as the fallback. The chart is a chart at
//! every size and with no data, when only the scale and the limit lines show.
//! In a short panel the lines under the plot go first, by their priority,
//! then the dates.
//!
//! The caller hands over the numbers ([`BurnUpData`]) and the wording: the
//! labels of the scale and of the dates, and the lines under the plot.

use ratatui::buffer::Buffer;
use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::Widget;

use super::dots::{line_dots, DotGrid, DOT_COLS};
use crate::theme::{ColorDepth, Ink, Palette, Theme};
use crate::tui::PaletteExt;

/// The plot rows that must stay before the date axis gets a line.
const MIN_PLOT_ROWS: usize = 3;
/// The date axis under the plot.
const AXIS_ROWS: usize = 1;
/// Columns left of the plot for the value labels.
const GUTTER: usize = 7;
/// The fewest plot columns left beside the labels. A narrower panel drops them.
const MIN_PLOT_COLS: usize = 12;
/// The plot reaches this far above the highest value.
const HEADROOM: f64 = 1.05;
/// The shares of the limit drawn as the near line and the limit line.
const NEAR: f64 = 80.0;
const PERCENT: f64 = 100.0;
/// The share of the limit that gets a label between zero and the limit.
const HALF_SHARE: f64 = 0.5;
/// The projection keeps one dot in this many along its path.
const PROJECTION_STEP: usize = 2;
/// The glyph in the legend for the used area drawn as dots.
const DOT_ACTUAL: char = '\u{28ff}';

const ACTUAL: char = '\u{2588}';
const PROJECTION: char = '\u{00b7}';
const HALF_LINE: char = '\u{2504}';
const NEAR_LINE: char = '\u{2508}';
const LIMIT_LINE: char = '\u{2501}';
const BILLED: char = '\u{25c6}';
const MARKER: char = '\u{25b2}';
const MARKED: char = '\u{00d7}';

/// The glyph of each line of the chart, for a legend the caller words.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub struct LegendGlyphs {
    /// The used area drawn as whole cells.
    pub used: char,
    /// The used area drawn as Braille dots.
    pub used_dots: char,
    /// The dotted projection to the period end.
    pub projection: char,
    /// The line at the limit.
    pub limit: char,
    /// The line at the near share of the limit (80 percent).
    pub near: char,
    /// The line at the lower shares of the limit.
    pub half: char,
    /// A crossing of one of those lines.
    pub marker: char,
    /// The figure reported by the provider.
    pub billed: char,
    /// A marked moment, such as a rate limit hit.
    pub marked: char,
}

/// The glyph of each line of the chart.
pub const fn legend_glyphs() -> LegendGlyphs {
    LegendGlyphs {
        used: ACTUAL,
        used_dots: DOT_ACTUAL,
        projection: PROJECTION,
        limit: LIMIT_LINE,
        near: NEAR_LINE,
        half: HALF_LINE,
        marker: MARKER,
        billed: BILLED,
        marked: MARKED,
    }
}

/// How the used amount runs between the points of a series.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Curve<'a> {
    /// A smooth curve through the points that never dips or overshoots, so
    /// used capacity stays non-decreasing and the line has no corners at the
    /// readings.
    Line,
    /// A value that holds until the next boundary: the value of the first
    /// point from the start, of the second from the first boundary, and so on.
    /// The seconds in `points` are not read; the boundaries, in ascending
    /// order, are the seconds a new value starts.
    Steps(&'a [i64]),
}

/// A moment a line of the chart was crossed.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crossing {
    /// The second of the crossing, past or projected.
    pub at: i64,
    /// The share of the limit that was crossed, in percent.
    pub level: f64,
}

/// What a burn-up chart draws. Times are seconds on one clock. Amounts are in
/// one unit; a NaN, infinite or negative amount draws as zero.
#[derive(Debug, Clone)]
pub struct BurnUpData<'a> {
    /// The second the period starts.
    pub start: i64,
    /// The second the period ends.
    pub end: i64,
    /// The second the used area stops at.
    pub now: i64,
    /// The used amount as `(second, amount)`, oldest first.
    pub points: &'a [(i64, f64)],
    /// How the amount runs between the points.
    pub curve: Curve<'a>,
    /// The amount used at `now`.
    pub total: f64,
    /// A figure the provider reported, as `(second, amount)`.
    pub billed: Option<(i64, f64)>,
    /// The amount used at the period end at the pace so far.
    pub projected_end: Option<f64>,
    /// The limit, when there is one. Zero or less counts as none.
    pub limit: Option<f64>,
    /// The shares of the limit that get a line, in percent. From 80 percent a
    /// line is the near line, from 100 percent the limit line.
    pub thresholds: &'a [f64],
    /// The lines that were crossed, or will be, to mark on the plot. Dot mode
    /// does not mark them; a line under the plot names them instead.
    pub crossings: &'a [Crossing],
    /// Moments to mark on the used area, such as a rate limit hit.
    pub marked: &'a [i64],
}

/// A finite amount, else zero.
fn sane(value: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

impl BurnUpData<'_> {
    fn limit(&self) -> Option<f64> {
        self.limit.filter(|l| l.is_finite() && *l > 0.0)
    }

    fn total(&self) -> f64 {
        sane(self.total)
    }

    fn projected_end(&self) -> Option<f64> {
        self.projected_end.map(sane)
    }

    fn billed(&self) -> Option<(i64, f64)> {
        self.billed.map(|(at, value)| (at, sane(value)))
    }

    /// The amount at `at` along the straight line from `now` to the period end.
    fn projected_at(&self, at: i64) -> Option<f64> {
        let end = self.projected_end()?;
        let total = self.total();
        let span = (self.end - self.now) as f64;
        let share = ((at - self.now) as f64 / span).clamp(0.0, 1.0);
        Some(total + (end - total) * share)
    }

    /// The lines as `(percent, amount)`.
    fn cutoffs(&self) -> Vec<(f64, f64)> {
        self.limit().map_or_else(Vec::new, |limit| {
            self.thresholds
                .iter()
                .filter(|p| p.is_finite() && **p >= 0.0)
                .map(|p| (*p, limit * p / PERCENT))
                .collect()
        })
    }
}

/// What is used at `at`. `None` before the first point.
fn value_at(data: &BurnUpData<'_>, at: i64) -> Option<f64> {
    match data.curve {
        Curve::Steps(boundaries) => {
            let step = boundaries.partition_point(|boundary| *boundary <= at);
            data.points.get(step).map(|(_, value)| sane(*value))
        }
        Curve::Line => match data.points.iter().position(|(t, _)| *t > at) {
            None => data.points.last().map(|(_, v)| sane(*v)),
            Some(0) => None,
            Some(i) => Some(sane(smooth_between(data.points, i, at))),
        },
    }
}

/// The monotone cubic (Fritsch-Carlson) curve between `points[i - 1]` and
/// `points[i]` at `at`. It passes through every point and never dips or
/// overshoots.
fn smooth_between(points: &[(i64, f64)], i: usize, at: i64) -> f64 {
    let value = |k: usize| sane(points[k].1);
    let (t0, v0) = (points[i - 1].0, value(i - 1));
    let (t1, v1) = (points[i].0, value(i));
    let width = (t1 - t0) as f64;
    let slope =
        |a: usize, b: usize| (value(b) - value(a)) / (points[b].0 - points[a].0).max(1) as f64;
    let tangent = |k: usize| {
        if k == 0 || k + 1 == points.len() {
            return if k == 0 { slope(0, 1) } else { slope(k - 1, k) };
        }
        let (before, after) = (slope(k - 1, k), slope(k, k + 1));
        if before * after <= 0.0 {
            0.0
        } else {
            2.0 * before * after / (before + after)
        }
    };
    let secant = slope(i - 1, i);
    let limit = |m: f64| {
        if secant == 0.0 {
            0.0
        } else {
            m.clamp(0.0, 3.0 * secant.abs()) * secant.signum()
        }
    };
    let (m0, m1) = (limit(tangent(i - 1).abs()), limit(tangent(i).abs()));
    let s = (at - t0) as f64 / width;
    let (s2, s3) = (s * s, s * s * s);
    (2.0 * s3 - 3.0 * s2 + 1.0) * v0
        + (s3 - 2.0 * s2 + s) * width * m0
        + (-2.0 * s3 + 3.0 * s2) * v1
        + (s3 - s2) * width * m1
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Role {
    Empty,
    Actual,
    Projection,
    Half,
    Near,
    Limit,
    Billed,
    Marker,
    /// A crossing marker inside the used area, drawn on the fill so it does not
    /// look like a gap in it.
    MarkerOnFill,
    Marked,
}

impl Role {
    fn glyph(self) -> char {
        match self {
            Role::Empty => ' ',
            Role::Actual => ACTUAL,
            Role::Projection => PROJECTION,
            Role::Half => HALF_LINE,
            Role::Near => NEAR_LINE,
            Role::Limit => LIMIT_LINE,
            Role::Billed => BILLED,
            Role::Marker | Role::MarkerOnFill => MARKER,
            Role::Marked => MARKED,
        }
    }

    fn ink(self, pal: &Palette) -> Ink {
        match self {
            Role::Empty | Role::Half | Role::Near => pal.inactive,
            Role::Actual => pal.live,
            Role::Projection => pal.warn,
            Role::Limit | Role::Marked => pal.error,
            Role::Billed => pal.hi,
            Role::Marker | Role::MarkerOnFill => pal.title,
        }
    }
}

fn style(pal: &Palette, ink: Ink) -> Style {
    Style::default().fg(pal.color(ink))
}

/// The marker's style over a fill of `under`. Without color the glyph alone
/// has to show.
fn on_fill(pal: &Palette, under: Ink) -> Style {
    let marker = style(pal, Role::Marker.ink(pal));
    if pal.mono {
        marker
    } else {
        marker.bg(pal.color(under))
    }
}

/// The scale and size of one plot.
struct Plot {
    width: usize,
    height: usize,
    top: f64,
}

impl Plot {
    fn new(data: &BurnUpData<'_>, width: usize, height: usize) -> Plot {
        // A steep projection leaves through the top, so it does not flatten what
        // is used so far. With no limit the projection is part of the scale.
        let top = [
            data.limit(),
            data.projected_end().filter(|_| data.limit().is_none()),
            Some(data.total()),
            data.billed().map(|(_, value)| value),
        ]
        .into_iter()
        .flatten()
        .fold(0.0, f64::max)
            * HEADROOM;
        Plot {
            width,
            height,
            top: if top > 0.0 { top } else { 1.0 },
        }
    }

    /// The row of `amount`, the top row being 0.
    fn row(&self, amount: f64) -> usize {
        let from_bottom = (amount / self.top * (self.height - 1) as f64)
            .round()
            .max(0.0) as usize;
        (self.height - 1).saturating_sub(from_bottom.min(self.height - 1))
    }

    fn col(&self, data: &BurnUpData<'_>, at: i64) -> usize {
        let share = (at - data.start) as f64 / (data.end - data.start) as f64;
        ((share * (self.width - 1) as f64).round().max(0.0) as usize).min(self.width - 1)
    }

    fn time(&self, data: &BurnUpData<'_>, col: usize) -> i64 {
        data.start + ((data.end - data.start) as f64 * col as f64 / (self.width - 1) as f64) as i64
    }
}

/// The plot as rows of roles, top row first.
fn cells(data: &BurnUpData<'_>, plot: &Plot) -> Vec<Vec<Role>> {
    let mut grid = vec![vec![Role::Empty; plot.width]; plot.height];
    let times: Vec<i64> = (0..plot.width).map(|col| plot.time(data, col)).collect();
    for (col, at) in times.iter().enumerate().filter(|(_, at)| **at <= data.now) {
        if let Some(v) = value_at(data, *at) {
            for row in grid.iter_mut().skip(plot.row(v)) {
                row[col] = Role::Actual;
            }
        }
    }
    for (pct, value) in data.cutoffs() {
        let role = if pct >= PERCENT {
            Role::Limit
        } else if pct >= NEAR {
            Role::Near
        } else {
            Role::Half
        };
        // A line crosses the used area without erasing it.
        for cell in grid[plot.row(value)]
            .iter_mut()
            .filter(|cell| **cell == Role::Empty)
        {
            *cell = role;
        }
    }
    for (col, at) in times.iter().enumerate().filter(|(_, at)| **at > data.now) {
        if let Some(v) = data.projected_at(*at).filter(|v| *v <= plot.top) {
            grid[plot.row(v)][col] = Role::Projection;
        }
    }
    if let Some(limit) = data.limit() {
        for c in data.crossings {
            let cell = &mut grid[plot.row(limit * sane(c.level) / PERCENT)][plot.col(data, c.at)];
            *cell = if *cell == Role::Actual {
                Role::MarkerOnFill
            } else {
                Role::Marker
            };
        }
    }
    if let Some((at, value)) = data.billed() {
        grid[plot.row(value)][plot.col(data, at)] = Role::Billed;
    }
    for at in data.marked {
        let used = value_at(data, *at).unwrap_or(0.0);
        grid[plot.row(used)][plot.col(data, *at)] = Role::Marked;
    }
    grid
}

/// The plot as spans of whole-cell glyphs, top row first.
fn solid_rows(data: &BurnUpData<'_>, pal: &Palette, plot: &Plot) -> Vec<Vec<Span<'static>>> {
    cells(data, plot)
        .into_iter()
        .map(|row| {
            row.into_iter()
                .map(|r| {
                    let ink = match r {
                        Role::MarkerOnFill => on_fill(pal, Role::Actual.ink(pal)),
                        _ => style(pal, r.ink(pal)),
                    };
                    Span::styled(r.glyph().to_string(), ink)
                })
                .collect()
        })
        .collect()
}

/// What a dot draws. A cell shows the fill, else the projection, else the
/// reference lines. The order of the variants only picks the role among dots
/// of one of those layers.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Dot {
    /// The used area at this whole percent of the limit.
    Used(u8),
    Half,
    Near,
    Projection,
    Limit,
}

impl Dot {
    fn ink(self, pal: &Palette) -> Ink {
        match self {
            Dot::Used(pct) => pal.usage_ink(f64::from(pct)),
            Dot::Limit => pal.error,
            Dot::Half | Dot::Near => pal.track,
            Dot::Projection => pal.inactive,
        }
    }

    /// The style of a cell of the fill. A full cell gets a wash of its color,
    /// so the area reads as one shape on a light ground.
    fn cell_style(self, ch: char, pal: &Palette) -> Style {
        let ink = self.ink(pal);
        let washed = matches!(self, Dot::Used(_)) && ch == DOT_ACTUAL;
        match pal.wash_of(ink).filter(|_| washed) {
            Some(ground) => style(pal, ink).bg(pal.color(ground)),
            None => style(pal, ink),
        }
    }

    /// The used area at `percent` of the limit, to the nearest whole percent.
    fn used(percent: f64) -> Dot {
        Dot::Used(percent.clamp(0.0, 255.0).round() as u8)
    }
}

/// The last dot column of the used area, the last one at or before `now`.
fn last_filled(data: &BurnUpData<'_>, fine: &Plot) -> Option<usize> {
    (0..fine.width)
        .rev()
        .find(|x| fine.time(data, *x) <= data.now)
}

/// What the used area shows in dot column `x`. The last column shows the
/// value at `now`, so a day boundary between it and `now` does not leave the
/// fill a step short of the projection.
fn fill_value(data: &BurnUpData<'_>, fine: &Plot, x: usize) -> Option<f64> {
    let at = if last_filled(data, fine) == Some(x) {
        data.now
    } else {
        fine.time(data, x)
    };
    value_at(data, at).filter(|_| at <= data.now)
}

/// The dots of the projection, one connected path that starts in the dot
/// column right of the used area at the height of its top, and ends at the
/// period end. Empty when there is no projection. Each dot touches the next,
/// so a steep stretch has no gap.
fn projection_path(data: &BurnUpData<'_>, fine: &Plot) -> Vec<(usize, usize)> {
    let Some(end) = data.projected_end() else {
        return Vec::new();
    };
    let Some(top) = last_filled(data, fine)
        .and_then(|x| fill_value(data, fine, x))
        .map(|v| fine.row(v))
    else {
        return Vec::new();
    };
    // The fill owns its last cell, so the projection starts in the next one.
    let start = last_filled(data, fine).map_or(0, |x| (x / DOT_COLS + 1) * DOT_COLS);
    if start >= fine.width {
        return Vec::new();
    }
    // The last dot column where the projection is still inside the plot.
    let last = (start..fine.width).rev().find(|x| {
        data.projected_at(fine.time(data, *x))
            .is_some_and(|v| v <= fine.top)
    });
    match last {
        Some(x) if x + 1 < fine.width => line_dots((start, top), (x, 0)),
        Some(x) => line_dots((start, top), (x, fine.row(end))),
        None => Vec::new(),
    }
}

/// Every second dot of `path`, so the projection reads as dotted.
fn dotted(path: &[(usize, usize)]) -> impl Iterator<Item = (usize, usize)> + '_ {
    path.iter().copied().step_by(PROJECTION_STEP)
}

/// Fills each dot column up to `now` solid from the bottom to its value, all
/// in the color of that value against the limit. The top dot of a column is
/// the value itself, so the edge of the fill is the used line.
fn fill_used(data: &BurnUpData<'_>, fine: &Plot, grid: &mut DotGrid<Dot>) {
    let last = fine.height - 1;
    for x in 0..fine.width {
        let Some(value) = fill_value(data, fine, x) else {
            continue;
        };
        let percent = data.limit().map_or(0.0, |l| value / l * PERCENT);
        for y in fine.row(value)..=last {
            grid.set(x, y, Dot::used(percent));
        }
    }
}

/// The plot as spans of Braille cells, top row first. The used area is a solid
/// fill, grown from the bottom of each dot column to its value. The dotted
/// projection takes the cells the fill leaves free, and the reference lines
/// the cells neither touches. A reported figure and a marked moment stay
/// whole-cell glyphs over the dots.
fn dot_rows(data: &BurnUpData<'_>, pal: &Palette, plot: &Plot) -> Vec<Vec<Span<'static>>> {
    let fine = Plot {
        width: plot.width * 2,
        height: plot.height * 4,
        top: plot.top,
    };
    let mut fill = DotGrid::new(plot.width, plot.height);
    fill_used(data, &fine, &mut fill);
    let mut projection = DotGrid::new(plot.width, plot.height);
    for (x, y) in dotted(&projection_path(data, &fine)) {
        projection.set(x, y, Dot::Projection);
    }
    let mut dots = DotGrid::new(plot.width, plot.height);
    let mut glyphs = vec![vec![Role::Empty; plot.width]; plot.height];
    for (y, row) in cells(data, &fine).into_iter().enumerate() {
        for (x, role) in row.into_iter().enumerate() {
            match role {
                Role::Near if x % 2 == 0 => dots.set(x, y, Dot::Near),
                Role::Half if x % 4 == 0 => dots.set(x, y, Dot::Half),
                Role::Limit => dots.set(x, y, Dot::Limit),
                Role::Billed | Role::Marked => glyphs[y / 4][x / 2] = role,
                Role::Empty
                | Role::Actual
                | Role::Projection
                | Role::Near
                | Role::Half
                | Role::Marker
                | Role::MarkerOnFill => {}
            }
        }
    }
    (0..plot.height)
        .map(|row| {
            (0..plot.width)
                .map(|col| {
                    let drawn = fill
                        .cell(col, row)
                        .or_else(|| projection.cell(col, row))
                        .or_else(|| dots.cell(col, row));
                    match (glyphs[row][col], drawn) {
                        (Role::Empty, Some((ch, dot))) => {
                            Span::styled(ch.to_string(), dot.cell_style(ch, pal))
                        }
                        (Role::Empty, None) => Span::raw(" "),
                        (role, _) => {
                            Span::styled(role.glyph().to_string(), style(pal, role.ink(pal)))
                        }
                    }
                })
                .collect()
        })
        .collect()
}

type ValueLabel<'a> = Box<dyn Fn(f64) -> String + 'a>;
type TimeLabel<'a> = Box<dyn Fn(i64) -> String + 'a>;
type UnderText<'a> = Box<dyn Fn(usize) -> Line<'static> + 'a>;

/// A line under the date axis, such as the crossings or a legend. It is
/// drawn only while the plot keeps more than `min_plot_rows` rows. The
/// `priority` sets the order only: a lower number comes first, but a line
/// whose `min_plot_rows` does not fit is dropped even when a line of a higher
/// number is kept.
pub struct UnderLine<'a> {
    priority: u8,
    min_plot_rows: usize,
    line: UnderText<'a>,
}

impl<'a> UnderLine<'a> {
    /// A line made by `line` from the columns it has.
    pub fn new(
        priority: u8,
        min_plot_rows: usize,
        line: impl Fn(usize) -> Line<'static> + 'a,
    ) -> Self {
        Self {
            priority,
            min_plot_rows,
            line: Box::new(line),
        }
    }
}

/// A burn-up chart of one [`BurnUpData`], built with setters and drawn
/// through [`Widget`] on a reference, into the area of its panel without the
/// box, which the caller draws.
pub struct BurnUp<'a> {
    data: &'a BurnUpData<'a>,
    palette: Palette,
    braille: bool,
    value_label: ValueLabel<'a>,
    time_label: TimeLabel<'a>,
    under: Vec<UnderLine<'a>>,
}

impl<'a> BurnUp<'a> {
    /// A chart of `data`, in solid glyphs, with the standard theme in true
    /// color, the amount rounded as a label and the second as a date label
    /// until set otherwise.
    pub fn new(data: &'a BurnUpData<'a>) -> Self {
        Self {
            data,
            palette: Theme::default().palette(ColorDepth::default()),
            braille: false,
            value_label: Box::new(|value| format!("{value:.0}")),
            time_label: Box::new(|at| at.to_string()),
            under: Vec::new(),
        }
    }

    /// The colors the chart is drawn in.
    #[must_use]
    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = palette;
        self
    }

    /// Whether the plot is drawn in Braille dots rather than whole cells. In
    /// dots the crossings are not marked on the plot, so a line under it
    /// should name them.
    #[must_use]
    pub fn braille(mut self, braille: bool) -> Self {
        self.braille = braille;
        self
    }

    /// The text of a label of the scale, given its amount. It should fit the
    /// six columns of the gutter; a longer label is not cut.
    #[must_use]
    pub fn value_label(mut self, label: impl Fn(f64) -> String + 'a) -> Self {
        self.value_label = Box::new(label);
        self
    }

    /// The text of the date under each end of the plot, given its second.
    #[must_use]
    pub fn time_label(mut self, label: impl Fn(i64) -> String + 'a) -> Self {
        self.time_label = Box::new(label);
        self
    }

    /// The lines under the date axis.
    #[must_use]
    pub fn under_lines(mut self, lines: impl IntoIterator<Item = UnderLine<'a>>) -> Self {
        self.under = lines.into_iter().collect();
        self.under.sort_by_key(|line| line.priority);
        self
    }

    fn style(&self, ink: Ink) -> Style {
        style(&self.palette, ink)
    }

    /// The label of each plot row: the limit in the alarm color, half of it and
    /// zero, or the top of the scale when there is no limit. A row holds one
    /// label and the limit wins it.
    fn axis_labels(&self, plot: &Plot) -> Vec<Option<(String, Ink)>> {
        let pal = &self.palette;
        let mut labels = vec![None; plot.height];
        let mut put = |value: f64, ink: Ink| {
            let row: &mut Option<(String, Ink)> = &mut labels[plot.row(value)];
            if row.is_none() {
                *row = Some(((self.value_label)(value), ink));
            }
        };
        match self.data.limit() {
            Some(limit) => {
                put(limit, pal.error);
                put(0.0, pal.inactive);
                put(limit * HALF_SHARE, pal.inactive);
            }
            None => {
                put(plot.top, pal.inactive);
                put(0.0, pal.inactive);
            }
        }
        labels
    }

    /// The chart lines for `width` columns and `rows` rows, both above zero:
    /// the plot, the date axis, and as many lines under it as leave the plot
    /// readable.
    fn chart_lines(&self, width: usize, rows: usize) -> Vec<Line<'static>> {
        let (data, pal) = (self.data, &self.palette);
        let gutter = if width >= GUTTER + MIN_PLOT_COLS {
            GUTTER
        } else {
            0
        };
        let axis_rows = AXIS_ROWS.min(rows.saturating_sub(MIN_PLOT_ROWS));
        let mut plot_height = rows - axis_rows;
        let mut under = Vec::new();
        // The lines under the plot start in the column the labels do.
        let pad = usize::from(gutter > 0);
        let room = width - pad;
        for under_line in &self.under {
            if plot_height <= under_line.min_plot_rows.max(1) {
                continue;
            }
            plot_height -= 1;
            let mut line = (under_line.line)(room);
            line.spans.insert(0, Span::raw(" ".repeat(pad)));
            under.push(line);
        }
        let plot = Plot::new(data, width - gutter, plot_height);
        let plot_rows = if self.braille {
            dot_rows(data, pal, &plot)
        } else {
            solid_rows(data, pal, &plot)
        };
        let mut out = Vec::new();
        for (row, label) in plot_rows.into_iter().zip(self.axis_labels(&plot)) {
            let mut spans = Vec::new();
            if gutter > 0 {
                let (text, ink) = label.unwrap_or((String::new(), pal.inactive));
                spans.push(Span::styled(
                    format!("{text:>w$} ", w = gutter - 1),
                    self.style(ink),
                ));
            }
            spans.extend(row);
            out.push(Line::from(spans));
        }
        if axis_rows > 0 {
            let first = (self.time_label)(data.start);
            let last = (self.time_label)(data.end - 1);
            let gap = plot
                .width
                .saturating_sub(first.chars().count() + last.chars().count());
            out.push(Line::styled(
                format!("{:>w$}{first}{}{last}", "", " ".repeat(gap), w = gutter),
                self.style(pal.inactive),
            ));
        }
        out.extend(under);
        out
    }
}

impl Widget for &BurnUp<'_> {
    /// Draws the chart inside `area`, cut to the buffer. Each line spans the
    /// whole width of the area.
    fn render(self, area: Rect, buf: &mut Buffer) {
        let area = area.intersection(buf.area);
        if area.width == 0 || area.height == 0 {
            return;
        }
        let lines = self.chart_lines(usize::from(area.width), usize::from(area.height));
        for (y, line) in (area.y..area.bottom()).zip(lines) {
            buf.set_line(area.x, y, &line, area.width);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y::{contrast, rgb_of, NON_TEXT_CONTRAST};
    use crate::fmt::fit;
    use crate::theme::{ColorDepth, Theme};
    use crate::tui::PaletteExt;
    use ratatui::buffer::Buffer;
    use ratatui::layout::Rect;
    use ratatui::style::Style;
    use ratatui::text::Line;
    use ratatui::widgets::Widget;

    const DAY: i64 = 86_400;
    const CUTOFFS: [f64; 3] = [50.0, 80.0, 100.0];

    #[test]
    fn given_a_full_cell_of_the_fill_when_styled_then_only_the_light_theme_washes_it() {
        // Arrange
        let ground =
            |theme: Theme, dot: Dot, ch| dot.cell_style(ch, &theme.palette(ColorDepth::True)).bg;
        let used = Dot::used(10.0);

        // Act and Assert
        assert!(ground(Theme::Light, used, DOT_ACTUAL).is_some());
        assert_eq!(ground(Theme::Light, used, '\u{28c0}'), None);
        assert_eq!(ground(Theme::Light, Dot::Limit, DOT_ACTUAL), None);
        assert_eq!(ground(Theme::Standard, used, DOT_ACTUAL), None);
    }

    /// Owns what a [`BurnUpData`] borrows.
    struct Fixture {
        start: i64,
        end: i64,
        now: i64,
        points: Vec<(i64, f64)>,
        boundaries: Option<Vec<i64>>,
        total: f64,
        billed: Option<(i64, f64)>,
        projected_end: Option<f64>,
        limit: Option<f64>,
        thresholds: Vec<f64>,
        crossings: Vec<Crossing>,
        marked: Vec<i64>,
    }

    impl Fixture {
        /// A percent window of 1000 seconds with a limit of 100.
        fn line(points: Vec<(i64, f64)>, now: i64) -> Fixture {
            Fixture {
                start: 0,
                end: 1_000,
                now,
                points,
                boundaries: None,
                total: 0.0,
                billed: None,
                projected_end: None,
                limit: Some(100.0),
                thresholds: CUTOFFS.to_vec(),
                crossings: Vec::new(),
                marked: Vec::new(),
            }
        }

        /// A window of 1200 seconds, so that each of 13 plot columns is 100
        /// seconds apart.
        fn grid(points: Vec<(i64, f64)>, total: f64) -> Fixture {
            Fixture {
                end: 1_200,
                total,
                ..Fixture::line(points, 600)
            }
        }

        fn projecting(total: f64, end: f64) -> Fixture {
            Fixture {
                total,
                projected_end: Some(end),
                ..Fixture::line(vec![(0, 0.0), (400, total)], 400)
            }
        }

        fn data(&self) -> BurnUpData<'_> {
            BurnUpData {
                start: self.start,
                end: self.end,
                now: self.now,
                points: &self.points,
                curve: self.boundaries.as_deref().map_or(Curve::Line, Curve::Steps),
                total: self.total,
                billed: self.billed,
                projected_end: self.projected_end,
                limit: self.limit,
                thresholds: &self.thresholds,
                crossings: &self.crossings,
                marked: &self.marked,
            }
        }
    }

    fn standard() -> Palette {
        Theme::Standard.palette(ColorDepth::True)
    }

    fn chart<'a>(data: &'a BurnUpData<'a>, braille: bool) -> BurnUp<'a> {
        BurnUp::new(data)
            .braille(braille)
            .palette(standard())
            .value_label(|value| format!("{value:.0}%"))
            .time_label(|at| at.to_string())
    }

    fn drawn(chart: &BurnUp<'_>, width: u16, height: u16) -> Buffer {
        let area = Rect::new(0, 0, width, height);
        let mut buf = Buffer::empty(area);
        chart.render(area, &mut buf);
        buf
    }

    fn rows(buf: &Buffer) -> Vec<String> {
        (0..buf.area.height)
            .map(|y| {
                (0..buf.area.width)
                    .map(|x| buf[(x, y)].symbol())
                    .collect::<String>()
            })
            .collect()
    }

    /// The glyph rows of `fixture` in solid mode on a 20 by 6 panel: a plot of
    /// 13 columns and 5 rows, then the date axis.
    fn solid_rows(fixture: &Fixture) -> Vec<String> {
        let data = fixture.data();
        let buf = drawn(&chart(&data, false), 20, 6);
        rows(&buf)
    }

    const AXIS: &str = "       0        1199";

    fn lines(plot: [&str; 5]) -> Vec<String> {
        const LABELS: [&str; 5] = ["  100% ", "       ", "   50% ", "       ", "    0% "];
        let mut out: Vec<String> = plot
            .iter()
            .zip(LABELS)
            .map(|(row, label)| format!("{label}{row}"))
            .collect();
        out.push(AXIS.to_string());
        out
    }

    // The curve

    #[test]
    fn given_rising_points_when_drawn_then_each_curve_value_is_at_least_the_one_before() {
        // Arrange
        let points = vec![(0, 0.0), (100, 10.0), (200, 10.0), (300, 60.0), (400, 62.0)];
        let fixture = Fixture::line(points.clone(), 400);
        let data = fixture.data();

        // Act
        let values: Vec<f64> = (0..=400).map(|at| value_at(&data, at).unwrap()).collect();

        // Assert
        for (at, expected) in &points {
            assert!((values[*at as usize] - expected).abs() < 1e-9, "at {at}");
        }
        assert!(values.windows(2).all(|pair| pair[1] >= pair[0] - 1e-9));
        assert!(values.iter().all(|v| (0.0..=62.0 + 1e-9).contains(v)));
    }

    #[test]
    fn given_a_time_before_the_first_point_when_valued_then_there_is_none() {
        // Arrange
        let fixture = Fixture::line(vec![(100, 10.0), (200, 20.0)], 400);
        let data = fixture.data();

        // Act
        let before = value_at(&data, 99);
        let after = value_at(&data, 900);

        // Assert
        assert_eq!(before, None);
        assert_eq!(after, Some(20.0));
    }

    #[test]
    fn given_steps_when_valued_then_a_boundary_starts_the_next_value() {
        // Arrange
        let mut fixture = Fixture::line(vec![(0, 5.0), (100, 9.0), (200, 20.0)], 400);
        fixture.boundaries = Some(vec![100, 200]);
        let data = fixture.data();

        // Act
        let values = [-5, 0, 99, 100, 199, 200, 900].map(|at| value_at(&data, at));

        // Assert
        assert_eq!(values, [5.0, 5.0, 5.0, 9.0, 9.0, 20.0, 20.0].map(Some));
    }

    #[test]
    fn given_steps_with_no_value_for_a_day_when_valued_then_there_is_none() {
        // Arrange
        let mut fixture = Fixture::line(vec![(0, 5.0)], 400);
        fixture.boundaries = Some(vec![100, 200]);
        let data = fixture.data();

        // Act
        let value = value_at(&data, 150);

        // Assert
        assert_eq!(value, None);
    }

    // Exact cells

    #[test]
    fn given_no_points_when_drawn_then_only_the_scale_and_the_limit_lines_show() {
        // Arrange
        let fixture = Fixture::grid(Vec::new(), 0.0);

        // Act
        let out = solid_rows(&fixture);

        // Assert
        assert_eq!(
            out,
            lines([
                "━━━━━━━━━━━━━",
                "┈┈┈┈┈┈┈┈┈┈┈┈┈",
                "┄┄┄┄┄┄┄┄┄┄┄┄┄",
                "             ",
                "             ",
            ])
        );
    }

    #[test]
    fn given_one_point_when_drawn_then_its_value_fills_up_to_now() {
        // Arrange
        let fixture = Fixture::grid(vec![(0, 50.0)], 50.0);

        // Act
        let out = solid_rows(&fixture);

        // Assert
        assert_eq!(
            out,
            lines([
                "━━━━━━━━━━━━━",
                "┈┈┈┈┈┈┈┈┈┈┈┈┈",
                "███████┄┄┄┄┄┄",
                "███████      ",
                "███████      ",
            ])
        );
    }

    #[test]
    fn given_all_zero_points_when_drawn_then_only_the_bottom_row_is_filled() {
        // Arrange
        let fixture = Fixture::grid(vec![(0, 0.0), (600, 0.0)], 0.0);

        // Act
        let out = solid_rows(&fixture);

        // Assert
        assert_eq!(out, lines(ALL_ZERO));
    }

    const ALL_ZERO: [&str; 5] = [
        "━━━━━━━━━━━━━",
        "┈┈┈┈┈┈┈┈┈┈┈┈┈",
        "┄┄┄┄┄┄┄┄┄┄┄┄┄",
        "             ",
        "███████      ",
    ];

    #[test]
    fn given_nan_negative_and_infinite_points_when_drawn_then_they_draw_as_zero() {
        // Arrange
        let fixture = Fixture::grid(
            vec![(0, f64::NAN), (300, -5.0), (600, f64::NEG_INFINITY)],
            f64::NAN,
        );

        // Act
        let out = solid_rows(&fixture);

        // Assert
        assert_eq!(out, lines(ALL_ZERO));
    }

    #[test]
    fn given_a_limit_equal_to_the_peak_when_drawn_then_the_fill_reaches_the_top_row() {
        // Arrange
        let fixture = Fixture::grid(vec![(0, 0.0), (600, 100.0)], 100.0);

        // Act
        let out = solid_rows(&fixture);

        // Assert
        assert_eq!(
            out,
            lines([
                "━━━━━━█━━━━━━",
                "┈┈┈┈███┈┈┈┈┈┈",
                "┄┄┄████┄┄┄┄┄┄",
                " ██████      ",
                "███████      ",
            ])
        );
    }

    #[test]
    fn given_more_points_than_columns_when_drawn_then_the_fill_follows_the_line() {
        // Arrange
        let points = (0..50).map(|i| (24 * i, 2.0 * i as f64)).collect();
        let mut fixture = Fixture::grid(points, 98.0);
        fixture.now = 1_200;

        // Act
        let out = solid_rows(&fixture);

        // Assert
        assert_eq!(
            out,
            lines([
                "━━━━━━━━━━━━█",
                "┈┈┈┈┈┈┈┈█████",
                "┄┄┄┄┄████████",
                "  ███████████",
                "█████████████",
            ])
        );
    }

    #[test]
    fn given_an_area_with_no_width_or_height_when_drawn_then_the_buffer_is_untouched() {
        for area in [
            Rect::new(0, 0, 0, 6),
            Rect::new(0, 0, 20, 0),
            Rect::new(3, 3, 0, 0),
            Rect::new(40, 40, 20, 6),
        ] {
            // Arrange
            let fixture = Fixture::grid(vec![(0, 50.0)], 50.0);
            let data = fixture.data();
            let mut buf = Buffer::empty(Rect::new(0, 0, 30, 10));

            // Act
            chart(&data, true).render(area, &mut buf);

            // Assert
            assert_eq!(buf, Buffer::empty(Rect::new(0, 0, 30, 10)), "{area:?}");
        }
    }

    #[test]
    fn given_any_size_when_drawn_then_nothing_panics() {
        // Arrange
        let mut fixture = Fixture::projecting(40.0, 90.0);
        fixture.billed = Some((300, 55.0));
        fixture.marked = vec![100, 200];
        fixture.crossings = vec![Crossing {
            at: 100,
            level: 50.0,
        }];
        let data = fixture.data();
        let empty = Fixture::line(Vec::new(), -1);
        let empty_data = empty.data();

        for braille in [false, true] {
            for width in 0..70 {
                for height in 0..22 {
                    // Act
                    let area = Rect::new(0, 0, width, height);
                    for data in [&data, &empty_data] {
                        let mut buf = Buffer::empty(area);
                        chart(data, braille).render(area, &mut buf);
                    }
                }
            }
        }
    }

    // Lines under the plot

    #[test]
    fn given_two_under_lines_in_a_short_panel_when_drawn_then_the_one_with_no_room_goes() {
        // Arrange
        let fixture = Fixture::grid(Vec::new(), 0.0);
        let data = fixture.data();
        let chart = chart(&data, false).under_lines([
            UnderLine::new(1, 4, |room| Line::raw(fit("second line", room))),
            UnderLine::new(0, 3, |room| Line::raw(fit("first line", room))),
        ]);

        // Act
        let out = rows(&drawn(&chart, 20, 6));

        // Assert
        assert_eq!(
            out,
            [
                "  100% ━━━━━━━━━━━━━",
                "       ┈┈┈┈┈┈┈┈┈┈┈┈┈",
                "   50% ┄┄┄┄┄┄┄┄┄┄┄┄┄",
                "    0%              ",
                AXIS,
                " first line         ",
            ]
        );
    }

    #[test]
    fn given_a_tall_panel_when_drawn_then_under_lines_follow_priority_below_the_axis() {
        // Arrange
        let fixture = Fixture::grid(Vec::new(), 0.0);
        let data = fixture.data();
        let chart = chart(&data, false).under_lines([
            UnderLine::new(1, 4, |room| Line::raw(fit("second line", room))),
            UnderLine::new(0, 3, |room| Line::raw(fit("first line", room))),
        ]);

        // Act
        let out = rows(&drawn(&chart, 20, 9));

        // Assert
        assert_eq!(
            out[6..],
            [AXIS, " first line         ", " second line        "]
        );
    }

    #[test]
    fn given_a_narrow_panel_when_drawn_then_the_labels_go_and_the_lines_start_at_the_edge() {
        // Arrange
        let fixture = Fixture::grid(Vec::new(), 0.0);
        let data = fixture.data();
        let chart = chart(&data, false).under_lines([UnderLine::new(0, 3, |room| {
            Line::raw(format!("room {room}"))
        })]);

        // Act
        let out = rows(&drawn(&chart, 18, 6));

        // Assert
        assert_eq!(out[0], "━".repeat(18));
        assert_eq!(out[5], "room 18           ");
    }

    // Moved behaviour

    #[test]
    fn given_dot_usage_percents_when_inked_then_each_takes_the_usage_gradient_ink() {
        let pal = standard();
        assert_eq!(Dot::used(0.0).ink(&pal), pal.usage_ink(0.0));
        assert_eq!(Dot::used(69.6).ink(&pal), pal.usage_ink(70.0));
        assert_eq!(Dot::used(400.0).ink(&pal), pal.usage_ink(255.0));
    }

    #[test]
    fn given_a_dark_ground_when_inking_the_used_area_then_every_percent_is_readable() {
        let pal = standard();
        let bg = rgb_of(pal.bg);
        for pct in [0.0, 50.0, 60.0, 70.0, 80.0, 90.0, 100.0] {
            let ratio = contrast(rgb_of(Dot::used(pct).ink(&pal)), bg);
            assert!(ratio >= NON_TEXT_CONTRAST, "{pct}% is {ratio:.2}");
        }
    }

    fn fine(data: &BurnUpData<'_>) -> Plot {
        Plot::new(data, 20, 20)
    }

    /// Whether dot `(x, y)` is set in `grid`.
    fn lit(grid: &DotGrid<Dot>, x: usize, y: usize) -> bool {
        let Some((ch, _)) = grid.cell(x / 2, y / 4) else {
            return false;
        };
        let mut probe = DotGrid::new(1, 1);
        probe.set(x % 2, y % 4, 0u8);
        let bit = probe.cell(0, 0).map_or(0, |(c, _)| c as u32 - 0x2800);
        (ch as u32 - 0x2800) & bit != 0
    }

    fn filled(data: &BurnUpData<'_>) -> (DotGrid<Dot>, Plot) {
        let f = fine(data);
        let mut grid = DotGrid::new(f.width / 2, f.height / 4);
        fill_used(data, &f, &mut grid);
        (grid, f)
    }

    /// A monthly dollar limit with a steady daily spend, so the used area
    /// climbs through the 50 and 80 percent lines.
    fn climbing_month() -> Fixture {
        const DAYS: i64 = 20;
        const DAILY: f64 = 26.0;
        Fixture {
            start: 0,
            end: 30 * DAY,
            now: DAYS * DAY,
            points: (0..=DAYS)
                .map(|d| (d * DAY, DAILY * (d + 1).min(DAYS) as f64))
                .collect(),
            boundaries: Some((1..30).map(|d| d * DAY).collect()),
            total: DAILY * DAYS as f64,
            limit: Some(600.0),
            ..Fixture::line(Vec::new(), 0)
        }
    }

    #[test]
    fn given_a_cutoff_line_over_the_used_area_when_drawn_then_the_fill_stays() {
        // Arrange
        let fixture = climbing_month();
        let data = fixture.data();
        let plot = Plot::new(&data, 40, 6);

        // Act
        let grid = cells(&data, &plot);

        // Assert
        let last_used = (0..plot.width)
            .rev()
            .find(|col| grid.iter().any(|row| row[*col] == Role::Actual))
            .unwrap();
        let top = plot.row(data.total);
        for (row, cells) in grid.iter().enumerate().skip(top) {
            assert!(cells[last_used] == Role::Actual, "row {row}");
        }
    }

    #[test]
    fn given_a_column_value_when_filled_then_every_dot_from_the_bottom_to_it_is_lit() {
        // Arrange
        let fixture = Fixture::line(vec![(0, 10.0), (400, 60.0)], 400);
        let data = fixture.data();

        // Act
        let (grid, f) = filled(&data);

        // Assert
        for x in 0..f.width {
            if f.time(&data, x) > data.now {
                continue;
            }
            let top = f.row(fill_value(&data, &f, x).unwrap());
            for y in 0..f.height {
                assert_eq!(lit(&grid, x, y), y >= top, "dot ({x}, {y})");
            }
        }
    }

    #[test]
    fn given_a_steep_rise_when_filled_then_the_fill_top_is_the_value_with_no_gap() {
        // Arrange
        let fixture = Fixture::line(vec![(0, 0.0), (100, 5.0), (200, 90.0)], 300);
        let data = fixture.data();

        // Act
        let (grid, f) = filled(&data);

        // Assert
        for x in 0..f.width {
            let at = f.time(&data, x);
            if at <= data.now {
                let top = f.row(value_at(&data, at).unwrap());
                assert!(lit(&grid, x, top), "column {x} lacks its top dot");
                assert!(top == 0 || !lit(&grid, x, top - 1), "column {x} overshoots");
            }
        }
    }

    #[test]
    fn given_a_time_after_now_when_filled_then_nothing_is_drawn() {
        let fixture = Fixture::line(vec![(0, 0.0), (400, 40.0)], 400);
        let data = fixture.data();
        let (grid, f) = filled(&data);
        assert!((0..f.height).any(|y| lit(&grid, 0, y)));
        assert!((0..f.height).all(|y| !lit(&grid, f.width - 1, y)));
    }

    #[test]
    fn given_a_reference_line_when_filled_then_no_fill_dot_is_removed() {
        // Arrange
        let fixture = Fixture::line(vec![(0, 10.0), (500, 90.0)], 500);
        let data = fixture.data();
        let plot = Plot::new(&data, 10, 12);
        let (grid, _) = {
            let f = Plot::new(&data, plot.width * 2, plot.height * 4);
            let mut grid = DotGrid::new(plot.width, plot.height);
            fill_used(&data, &f, &mut grid);
            (grid, f)
        };

        // Act
        let rows = dot_rows(&data, &standard(), &plot);

        // Assert
        for (row, spans) in rows.iter().enumerate() {
            for (col, span) in spans.iter().enumerate() {
                if let Some((ch, _)) = grid.cell(col, row) {
                    assert_eq!(span.content, ch.to_string(), "cell ({col}, {row})");
                }
            }
        }
    }

    #[test]
    fn given_a_projection_when_pathed_then_it_is_connected_to_the_end_or_through_the_top() {
        for end in [45.0, 100.0, 400.0] {
            // Arrange
            let fixture = Fixture::projecting(40.0, end);
            let data = fixture.data();
            let f = fine(&data);

            // Act
            let path = projection_path(&data, &f);

            // Assert
            assert_eq!(path.first().map(|d| d.1), Some(f.row(40.0)), "end {end}");
            let (x, y) = *path.last().unwrap();
            if end <= f.top {
                assert_eq!((x, y), (f.width - 1, f.row(end)), "end {end}");
            } else {
                assert!(x < f.width - 1 && y == 0, "end {end}: {x}, {y}");
            }
            assert!(
                path.windows(2)
                    .all(|w| w[0].0.abs_diff(w[1].0) <= 1 && w[0].1.abs_diff(w[1].1) <= 1),
                "gap in {path:?}"
            );
        }
    }

    #[test]
    fn given_a_fill_across_a_day_boundary_when_projected_then_the_path_starts_right_of_the_fill_at_its_top(
    ) {
        // Arrange: a daily series whose last day starts between the last
        // filled dot column and now.
        let fixture = Fixture {
            end: 10 * DAY,
            now: 3 * DAY + 600,
            points: vec![(0, 5.0), (DAY, 10.0), (2 * DAY, 20.0), (3 * DAY, 60.0)],
            boundaries: Some((1..10).map(|d| d * DAY).collect()),
            total: 60.0,
            projected_end: Some(90.0),
            ..Fixture::line(Vec::new(), 0)
        };
        let data = fixture.data();
        let f = Plot {
            width: 200,
            height: 20,
            top: 100.0,
        };
        let mut grid = DotGrid::new(f.width / 2, f.height / 4);
        fill_used(&data, &f, &mut grid);

        // Act
        let path = projection_path(&data, &f);

        // Assert
        let last = (0..f.width)
            .rev()
            .find(|x| lit(&grid, *x, f.height - 1))
            .unwrap();
        let top = (0..f.height).find(|y| lit(&grid, last, *y)).unwrap();
        assert_eq!(path.first(), Some(&((last / DOT_COLS + 1) * DOT_COLS, top)));
        assert!((0..f.height).all(|y| !lit(&grid, path[0].0, y)));
    }

    #[test]
    fn given_an_even_or_odd_last_column_when_projected_then_a_dot_shows_in_the_cell_after_the_fill()
    {
        let pal = standard();
        for now in [500, 540] {
            // Arrange
            let mut fixture = Fixture::projecting(40.0, 100.0);
            fixture.now = now;
            let data = fixture.data();
            let plot = Plot::new(&data, 10, 8);
            let f = Plot::new(&data, plot.width * 2, plot.height * 4);
            let last = last_filled(&data, &f).unwrap();

            // Act
            let rows = dot_rows(&data, &pal, &plot);

            // Assert
            let (x, y) = projection_path(&data, &f)[0];
            let span = &rows[y / 4][x / 2];
            assert_eq!(x / 2, last / 2 + 1, "now {now}, last column {last}");
            assert_eq!(
                span.style.fg,
                Some(pal.color(Dot::Projection.ink(&pal))),
                "now {now}, last column {last}: {:?}",
                span.content
            );
            assert!(span
                .content
                .chars()
                .all(|c| ('\u{2800}'..='\u{28ff}').contains(&c)));
        }
    }

    #[test]
    fn given_a_projected_end_or_none_when_drawn_then_the_projection_is_dotted_or_absent() {
        let fixture = Fixture::projecting(40.0, 100.0);
        let data = fixture.data();
        let path = projection_path(&data, &fine(&data));
        assert_eq!(dotted(&path).count(), path.len().div_ceil(PROJECTION_STEP));
        let mut none = Fixture::projecting(40.0, 100.0);
        none.projected_end = None;
        let none_data = none.data();
        assert!(projection_path(&none_data, &fine(&none_data)).is_empty());
    }

    #[test]
    fn given_a_projection_when_drawn_then_no_reference_dot_shares_its_cell() {
        // Arrange
        let pal = standard();
        let fixture = Fixture::projecting(47.0, 170.0);
        let data = fixture.data();
        let plot = Plot::new(&data, 40, 14);
        let f = Plot::new(&data, plot.width * 2, plot.height * 4);
        let mut fill = DotGrid::new(plot.width, plot.height);
        fill_used(&data, &f, &mut fill);
        let projected: std::collections::HashSet<(usize, usize)> =
            dotted(&projection_path(&data, &f))
                .map(|(x, y)| (x / 2, y / 4))
                .filter(|(col, row)| fill.cell(*col, *row).is_none())
                .collect();
        assert!(projected.len() > 10);

        // Act
        let rows = dot_rows(&data, &pal, &plot);

        // Assert
        let reference = [pal.error, pal.track].map(|ink| pal.color(ink));
        for (row, spans) in rows.iter().enumerate() {
            for (col, span) in spans.iter().enumerate() {
                let dotted_cell = span
                    .content
                    .chars()
                    .all(|c| ('\u{2800}'..='\u{28ff}').contains(&c));
                if dotted_cell && projected.contains(&(col, row)) {
                    assert_eq!(
                        span.style.fg,
                        Some(pal.color(Dot::Projection.ink(&pal))),
                        "cell ({col}, {row}) {:?}",
                        span.content
                    );
                    assert!(!reference.contains(&span.style.fg.unwrap()));
                }
            }
        }
    }

    // The fixed burn-up

    fn fixed() -> Fixture {
        Fixture {
            projected_end: Some(120.0),
            billed: Some((400, 30.0)),
            crossings: vec![
                Crossing {
                    at: 500,
                    level: 50.0,
                },
                Crossing {
                    at: 900,
                    level: 80.0,
                },
            ],
            marked: vec![300],
            ..Fixture::grid(vec![(0, 0.0), (300, 20.0), (600, 60.0)], 60.0)
        }
    }

    /// One letter per cell for the foreground ink, `.` for none, and a second
    /// grid with `*` where the cell has a background.
    fn inks(buf: &Buffer, pal: &Palette) -> (Vec<String>, Vec<String>) {
        let letter = |color: Option<ratatui::style::Color>| match color {
            None | Some(ratatui::style::Color::Reset) => '.',
            Some(c) if c == pal.color(pal.live) => 'L',
            Some(c) if c == pal.color(pal.warn) => 'W',
            Some(c) if c == pal.color(pal.error) => 'E',
            Some(c) if c == pal.color(pal.inactive) => 'I',
            Some(c) if c == pal.color(pal.title) => 'T',
            Some(c) if c == pal.color(pal.hi) => 'H',
            Some(c) if c == pal.color(pal.track) => 'K',
            Some(c) if (0..=100).any(|p| c == pal.color(pal.usage_ink(f64::from(p)))) => 'U',
            Some(_) => '?',
        };
        let grid = |cell: &dyn Fn(u16, u16) -> char| -> Vec<String> {
            (0..buf.area.height)
                .map(|y| (0..buf.area.width).map(|x| cell(x, y)).collect())
                .collect()
        };
        (
            grid(&|x, y| letter(buf[(x, y)].style().fg)),
            grid(&|x, y| {
                if matches!(buf[(x, y)].style().bg, Some(c) if c != ratatui::style::Color::Reset) {
                    '*'
                } else {
                    ' '
                }
            }),
        )
    }

    const SOLID_GLYPHS: [&str; 8] = [
        "  100% ━━━━━━━━━━·━━",
        "       ┈┈┈┈┈┈┈┈·▲┈┈┈",
        "              ·     ",
        "   50% ┄┄┄┄┄▲█┄┄┄┄┄┄",
        "           ◆██      ",
        "         █×███      ",
        "    0% ███████      ",
        "       0        1199",
    ];

    const SOLID_INKS: [&str; 8] = [
        "EEEEEEEEEEEEEEEEEWEE",
        "IIIIIIIIIIIIIIIWTIII",
        "IIIIIIIIIIIIIIWIIIII",
        "IIIIIIIIIIIITLIIIIII",
        "IIIIIIIIIIIHLLIIIIII",
        "IIIIIIIIILELLLIIIIII",
        "IIIIIIILLLLLLLIIIIII",
        "IIIIIIIIIIIIIIIIIIII",
    ];

    const BRAILLE_GLYPHS: [&str; 8] = [
        "  100% ⠒⠒⠒⠒⠒⠒⠒⠒⠒⠒⠌⠒⠒",
        "       ⠄⠄⠄⠄⠄⠄⠄⠄⠄⠌⠄⠄⠄",
        "              ⠠⠁    ",
        "   50% ⠄ ⠄ ⠄⢠⡇⠁⠄ ⠄ ⠄",
        "           ◆⣿⡇      ",
        "         ⢀×⣿⣿⡇      ",
        "    0% ⣠⣶⣿⣿⣿⣿⡇      ",
        "       0        1199",
    ];

    const BRAILLE_INKS: [&str; 8] = [
        "EEEEEEEEEEEEEEEEEIEE",
        "IIIIIIIKKKKKKKKKIKKK",
        "IIIIIII.......II....",
        "IIIIIIIK.K.KUUIK.K.K",
        "IIIIIII....HUU......",
        "IIIIIII..LELUU......",
        "IIIIIIILLLLLUU......",
        "IIIIIIIIIIIIIIIIIIII",
    ];

    #[test]
    fn given_one_fixed_burn_up_when_drawn_solid_then_it_matches_the_expected_buffer() {
        // Arrange
        let fixture = fixed();
        let data = fixture.data();
        let pal = standard();

        // Act
        let buf = drawn(&chart(&data, false), 20, 8);

        // Assert
        let (fg, bg) = inks(&buf, &pal);
        assert_eq!(rows(&buf), SOLID_GLYPHS);
        assert_eq!(fg, SOLID_INKS);
        let mut on_fill = vec![" ".repeat(20); 8];
        on_fill[3] = format!("{}*{}", " ".repeat(12), " ".repeat(7));
        assert_eq!(bg, on_fill);
    }

    #[test]
    fn given_one_fixed_burn_up_when_drawn_in_braille_then_it_matches_the_expected_buffer() {
        // Arrange
        let fixture = fixed();
        let data = fixture.data();
        let pal = standard();

        // Act
        let buf = drawn(&chart(&data, true), 20, 8);

        // Assert
        let (fg, bg) = inks(&buf, &pal);
        assert_eq!(rows(&buf), BRAILLE_GLYPHS);
        assert_eq!(fg, BRAILLE_INKS);
        assert_eq!(bg, vec![" ".repeat(20); 8]);
    }

    #[test]
    fn given_one_fixed_burn_up_when_drawn_without_color_then_the_glyphs_alone_tell_the_lines() {
        // Arrange
        let fixture = fixed();
        let data = fixture.data();
        let mono = Theme::Mono.palette(ColorDepth::True);

        // Act
        let buf = drawn(&chart(&data, false).palette(mono), 20, 8);

        // Assert
        assert_eq!(rows(&buf), SOLID_GLYPHS);
        let unstyled = Buffer::empty(buf.area);
        assert!(buf
            .content()
            .iter()
            .zip(unstyled.content())
            .all(|(cell, plain)| cell.style() == plain.style()));
    }

    #[test]
    fn given_a_crossing_off_the_used_area_when_drawn_then_the_marker_has_no_fill_behind_it() {
        // Arrange
        let fixture = fixed();
        let data = fixture.data();
        let pal = standard();

        // Act
        let buf = drawn(&chart(&data, false), 20, 8);

        // Assert
        let beyond = &buf[(16, 1)];
        assert_eq!(beyond.symbol(), "▲");
        assert_eq!(beyond.style().fg, Some(pal.color(pal.title)));
        assert_eq!(beyond.style().bg, Some(ratatui::style::Color::Reset));
        let on_fill = &buf[(12, 3)];
        assert_eq!(on_fill.style().bg, Some(pal.color(pal.live)));
    }

    #[test]
    fn given_the_glyphs_when_asked_then_they_are_the_ones_the_plot_draws() {
        // Arrange
        let glyphs = legend_glyphs();

        // Act
        let drawn: String = SOLID_GLYPHS.concat();

        // Assert
        for glyph in [
            glyphs.used,
            glyphs.projection,
            glyphs.limit,
            glyphs.near,
            glyphs.half,
            glyphs.marker,
            glyphs.billed,
            glyphs.marked,
        ] {
            assert!(drawn.contains(glyph), "{glyph}");
        }
        assert!(BRAILLE_GLYPHS.concat().contains(glyphs.used_dots));
    }

    // Edge cases

    #[test]
    fn given_a_short_styled_under_line_when_drawn_then_only_its_text_cells_take_the_style() {
        // Arrange
        let fixture = Fixture::grid(Vec::new(), 0.0);
        let data = fixture.data();
        let marked = Style::new().bg(ratatui::style::Color::Red);
        let chart = chart(&data, false)
            .under_lines([UnderLine::new(0, 3, move |_| Line::styled("ab", marked))]);

        // Act
        let buf = drawn(&chart, 20, 6);

        // Assert
        let red = Some(ratatui::style::Color::Red);
        assert_eq!(buf[(1, 5)].style().bg, red);
        assert_eq!(buf[(2, 5)].style().bg, red);
        for x in 3..20 {
            assert_eq!(
                buf[(x, 5)].style().bg,
                Some(ratatui::style::Color::Reset),
                "column {x}"
            );
        }
    }

    #[test]
    fn given_a_rise_then_a_fall_when_valued_then_the_curve_stays_within_its_points() {
        // Arrange
        let fixture = Fixture::line(vec![(0, 0.0), (100, 10.0), (200, 0.0)], 200);
        let data = fixture.data();

        // Act
        let values: Vec<f64> = (0..=200).map(|at| value_at(&data, at).unwrap()).collect();

        // Assert
        assert!(values.iter().all(|v| (0.0..=10.0 + 1e-9).contains(v)));
        assert!((values[100] - 10.0).abs() < 1e-9);
        // A flat top: no tangent leaves the peak, so the curve turns there.
        assert!(10.0 - values[99] < 0.01 && 10.0 - values[101] < 0.01);
    }

    #[test]
    fn given_no_limit_and_a_projection_when_drawn_then_the_scale_reaches_the_projection() {
        // Arrange
        let fixture = Fixture {
            limit: None,
            ..Fixture::projecting(40.0, 80.0)
        };

        // Act
        let out = solid_rows(&fixture);

        // Assert
        assert_eq!(
            out,
            [
                "   84%            ··",
                "               ···  ",
                "           █···     ",
                "         ███        ",
                "    0% █████        ",
                "       0         999",
            ]
        );
    }

    #[test]
    fn given_a_zero_or_nan_limit_when_drawn_then_it_draws_as_no_limit() {
        // Arrange
        let none = Fixture {
            limit: None,
            ..Fixture::projecting(40.0, 80.0)
        };
        let expected = solid_rows(&none);

        for limit in [0.0, f64::NAN, -5.0, f64::INFINITY] {
            let fixture = Fixture {
                limit: Some(limit),
                ..Fixture::projecting(40.0, 80.0)
            };

            // Act
            let out = solid_rows(&fixture);

            // Assert
            assert_eq!(out, expected, "limit {limit}");
        }
    }
}
