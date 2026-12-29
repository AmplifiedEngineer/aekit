// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! A bar chart with axes, for a series such as spend or tokens per day. The
//! caller hands over the points and the wording of labels; [`BarChart::layout`]
//! turns them into the geometry a chart is drawn from: how many columns each
//! bar takes, which points each bar adds up, the scale and the rows under the
//! plot.

mod draw;
mod layout;

pub use draw::PATTERNS;
pub use layout::{BarLayout, XLabel};

use ratatui::layout::Rect;
use ratatui::style::Style;
use ratatui::text::Line;

use crate::fmt;
use crate::theme::{ColorDepth, Palette, Theme};

/// One layer of a stacked bar: a part of the point's value.
#[derive(Debug, Clone, Copy, PartialEq)]
#[non_exhaustive]
pub struct Stack {
    /// The draw order of the layer, lowest first and at the bottom. Layers of
    /// different points with the same rank are the same series.
    pub rank: usize,
    /// The slot of the series color the layer is drawn in.
    pub color_slot: usize,
    /// How much of the point's value the layer holds.
    pub value: f64,
}

/// One point of a series, the value of a bar until points are added up.
#[derive(Debug, Clone, PartialEq)]
pub struct BarPoint {
    value: f64,
    stacks: Vec<Stack>,
}

/// A value that can stand in a bar: finite and not below zero, else zero.
fn sane(value: f64) -> f64 {
    if value.is_finite() && value > 0.0 {
        value
    } else {
        0.0
    }
}

impl BarPoint {
    /// A point of `value`. NaN, infinite and negative values count as zero.
    pub fn new(value: f64) -> Self {
        Self {
            value: sane(value),
            stacks: Vec::new(),
        }
    }

    /// Adds a layer of `value` to the point, to draw the bar stacked. NaN,
    /// infinite and negative values count as zero.
    #[must_use]
    pub fn stack(mut self, rank: usize, color_slot: usize, value: f64) -> Self {
        self.stacks.push(Stack {
            rank,
            color_slot,
            value: sane(value),
        });
        self
    }
}

type AxisLabel<'a> = Box<dyn Fn(f64, f64) -> String + 'a>;
type XLabels<'a> = Box<dyn Fn(&BarLayout) -> Vec<XLabel> + 'a>;
type SubLabel<'a> = Box<dyn Fn(usize, usize, u16) -> String + 'a>;
type Footer<'a> = Box<dyn Fn(&BarLayout, u16) -> Line<'static> + 'a>;

/// A bar chart of a series of points, built with setters.
///
/// Its rows under the plot exist when their closure is set: [`x_labels`]
/// gives the row of labels under the bars, [`sub_label`] a row of labels
/// between the plot and those, and [`footer`] a line at the bottom. When the
/// panel is short, rows are dropped from the least useful: sub labels, the
/// footer, then the x labels. Drawn through [`Widget`](ratatui::widgets::Widget)
/// on a reference, into the area of its panel.
///
/// [`x_labels`]: BarChart::x_labels
/// [`sub_label`]: BarChart::sub_label
/// [`footer`]: BarChart::footer
pub struct BarChart<'a> {
    points: &'a [BarPoint],
    axis_label: AxisLabel<'a>,
    x_labels: Option<XLabels<'a>>,
    sub_label: Option<SubLabel<'a>>,
    footer: Option<Footer<'a>>,
    today: Option<usize>,
    stacked: bool,
    cursor: Option<usize>,
    palette: Palette,
    today_style: Option<Style>,
}

impl<'a> BarChart<'a> {
    /// A chart of `points`, one per day or hour, oldest first. Axis labels
    /// are the rounded value until [`axis_label`](Self::axis_label) says
    /// otherwise.
    pub fn new(points: &'a [BarPoint]) -> Self {
        Self {
            points,
            axis_label: Box::new(|value, _| fmt::compact(value.round() as u64)),
            x_labels: None,
            sub_label: None,
            footer: None,
            today: None,
            stacked: false,
            cursor: None,
            palette: Theme::default().palette(ColorDepth::default()),
            today_style: None,
        }
    }

    /// The text of a grid line of the y axis: its value, and the step
    /// between two lines, for a label that needs one to pick its decimals.
    #[must_use]
    pub fn axis_label(mut self, label: impl Fn(f64, f64) -> String + 'a) -> Self {
        self.axis_label = Box::new(label);
        self
    }

    /// The labels under the bars, placed from the layout: see
    /// [`BarLayout::tick_labels`] and [`BarLayout::spread_labels`]. Reserves
    /// a row.
    #[must_use]
    pub fn x_labels(mut self, labels: impl Fn(&BarLayout) -> Vec<XLabel> + 'a) -> Self {
        self.x_labels = Some(Box::new(labels));
        self
    }

    /// The label of a bar between the plot and the x labels, given the first
    /// and last point of the bar and the columns of its cell, so the text can
    /// be cut to fit. Reserves a row, only for charts whose cell is wide
    /// enough and whose bars hold one point each.
    #[must_use]
    pub fn sub_label(mut self, label: impl Fn(usize, usize, u16) -> String + 'a) -> Self {
        self.sub_label = Some(Box::new(label));
        self
    }

    /// The line under everything else, given the layout and the columns it
    /// has. Reserves a row. The line's alignment is ignored: it draws from
    /// the left edge and is cut at the right.
    #[must_use]
    pub fn footer(mut self, footer: impl Fn(&BarLayout, u16) -> Line<'static> + 'a) -> Self {
        self.footer = Some(Box::new(footer));
        self
    }

    /// The point that is today, to mark its bar and to start the readout on.
    #[must_use]
    pub fn today(mut self, point: Option<usize>) -> Self {
        self.today = point;
        self
    }

    /// Whether each bar is drawn in the layers of its points.
    #[must_use]
    pub fn stacked(mut self, stacked: bool) -> Self {
        self.stacked = stacked;
        self
    }

    /// The bar the cursor is on. A bar past the last one is ignored.
    #[must_use]
    pub fn cursor(mut self, bar: Option<usize>) -> Self {
        self.cursor = bar;
        self
    }

    /// The colors the chart is drawn in. The standard theme in true color
    /// until set.
    #[must_use]
    pub fn palette(mut self, palette: Palette) -> Self {
        self.palette = palette;
        self
    }

    /// How the label of today's bar is drawn. The accent in bold, and
    /// underlined without color, until set.
    #[must_use]
    pub fn today_style(mut self, style: Style) -> Self {
        self.today_style = Some(style);
        self
    }

    /// Lays the chart out in `area`, the box of the panel: the chart is
    /// drawn inside it, and the caller draws the box. A caller using the
    /// layout next to [`Widget::render`](ratatui::widgets::Widget::render)
    /// must pass the area render gets after it is cut to the buffer, since
    /// render lays out `area.intersection(buf.area)`.
    pub fn layout(&self, area: Rect) -> BarLayout {
        layout::lay_out(self, area)
    }
}
