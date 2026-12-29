// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The building blocks of terminal charts: a Braille dot grid and the axis math.

mod axis;
mod bars;
pub mod burnup;
mod dots;

pub use axis::{nice_ceiling, Axis, HALF_ROW, ROW_EIGHTHS};
pub use bars::{BarChart, BarLayout, BarPoint, Stack, XLabel, PATTERNS};
pub use burnup::{BurnUp, BurnUpData, Crossing, Curve, LegendGlyphs, UnderLine};
pub use dots::{braille, line_dots, DotGrid, DOT_COLS};
