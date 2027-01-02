// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The frames and lines the AE terminal tools draw around their content.

mod checklist;
#[cfg(feature = "crossterm")]
mod diff_view;
mod gauge;
mod hints;
#[cfg(feature = "crossterm")]
mod input;
mod panel;
#[cfg(feature = "crossterm")]
mod picker;
mod progress;
mod window;

pub use checklist::{checklist, Step};
#[cfg(feature = "crossterm")]
pub use diff_view::{DiffAction, DiffView};
pub use gauge::{Gauge, GaugeFill};
pub use hints::KeyHints;
#[cfg(feature = "crossterm")]
pub use input::{Input, Stashed};
pub use panel::{dim, Panel};
#[cfg(feature = "crossterm")]
pub use picker::{Picker, PickerAction, PickerRow};
pub use progress::{Fill, Progress};
pub use window::Window;
