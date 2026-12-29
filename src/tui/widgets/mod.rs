// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The frames and lines the AE terminal tools draw around their content.

mod gauge;
mod hints;
mod panel;
mod progress;
mod window;

pub use gauge::{Gauge, GaugeFill};
pub use hints::KeyHints;
pub use panel::{dim, Panel};
pub use progress::{Fill, Progress};
pub use window::Window;
