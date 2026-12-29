// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Tables: columns lined up, the widest giving up room first.

use super::wrap::{cut, push, row_width, trim_end, wrap};
use super::Row;
use crate::highlight::{Kind, Piece};

const COLUMN_BAR: &str = " \u{2502} ";
pub(super) const RULE: char = '\u{2500}';
const RULE_CROSS: &str = "\u{2500}\u{253c}\u{2500}";

/// A table with its columns lined up. The widest columns give up room first,
/// and a cell that no longer fits takes more rows.
pub(super) fn table(cells: &[Vec<Row>], prefix: &[Piece], width: usize) -> Vec<Row> {
    let columns = cells.iter().map(Vec::len).max().unwrap_or(0);
    let mut widths: Vec<usize> = (0..columns)
        .map(|i| {
            let widest = cells.iter().filter_map(|r| r.get(i)).map(|c| row_width(c));
            widest.max().unwrap_or(0).max(1)
        })
        .collect();
    let room = width.saturating_sub(row_width(prefix) + columns.saturating_sub(1) * 3);
    while widths.iter().sum::<usize>() > room {
        match widths.iter_mut().max_by_key(|w| **w) {
            Some(w) if *w > 1 => *w -= 1,
            _ => break,
        }
    }
    let mut out = Vec::new();
    for (n, cells) in cells.iter().enumerate() {
        let wrapped: Vec<Vec<Row>> = widths
            .iter()
            .enumerate()
            .map(|(i, w)| wrap(cells.get(i).map_or(&[][..], Vec::as_slice), &[], &[], *w))
            .collect();
        let height = wrapped.iter().map(Vec::len).max().unwrap_or(0);
        for line in 0..height {
            let mut row = prefix.to_vec();
            for (i, w) in widths.iter().enumerate() {
                if i > 0 {
                    push(&mut row, Kind::Quiet, COLUMN_BAR);
                }
                let cell = wrapped[i].get(line).cloned().unwrap_or_default();
                let pad = w.saturating_sub(row_width(&cell));
                for (kind, text) in cell {
                    push(&mut row, kind, &text);
                }
                push(&mut row, Kind::Text, &" ".repeat(pad));
            }
            out.push(trim_end(row));
        }
        // The head row.
        if n == 0 {
            let rules: Vec<String> = widths.iter().map(|w| RULE.to_string().repeat(*w)).collect();
            let mut row = prefix.to_vec();
            push(&mut row, Kind::Quiet, &rules.join(RULE_CROSS));
            out.push(row);
        }
    }
    // A window too narrow for the columns still shows the start of each row.
    out.into_iter()
        .flat_map(|row| cut(&row, &[], width).into_iter().take(1))
        .collect()
}
