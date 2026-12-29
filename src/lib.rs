// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The look the AE terminal tools share.

pub mod a11y;
pub mod fmt;
pub mod highlight;
pub mod mailbox;
pub mod theme;

#[cfg(feature = "tui")]
pub mod tui;
