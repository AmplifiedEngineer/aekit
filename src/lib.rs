// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The look the AE terminal tools share.

pub mod a11y;
#[cfg(unix)]
pub mod completion;
pub mod fmt;
pub mod highlight;
pub mod mailbox;
#[cfg(unix)]
pub mod paste;
pub mod selection;
pub mod text;
pub mod theme;

#[cfg(feature = "tui")]
pub mod tui;
