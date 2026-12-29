// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! A stacked bar chart and a burn-up chart, printed from a buffer.

use aekit::theme::{ColorDepth, Theme};
use aekit::tui::charts::{BarChart, BarPoint, BurnUp, BurnUpData, Curve};
use aekit::tui::ratatui::buffer::Buffer;
use aekit::tui::ratatui::layout::Rect;
use aekit::tui::ratatui::widgets::Widget;

fn print(buf: &Buffer) {
    let area = buf.area;
    for y in area.y..area.bottom() {
        let row: String = (area.x..area.right())
            .map(|x| buf[(x, y)].symbol())
            .collect();
        println!("{}", row.trim_end());
    }
}

fn main() {
    let palette = Theme::Standard.palette(ColorDepth::True);

    let points: Vec<BarPoint> = (0..14)
        .map(|i| {
            let big = 3.0 + f64::from(i % 5);
            let small = 1.0 + f64::from(i % 3);
            BarPoint::new(big + small)
                .stack(0, 0, big)
                .stack(1, 1, small)
        })
        .collect();
    let chart = BarChart::new(&points)
        .stacked(true)
        .today(Some(13))
        .palette(palette);
    let area = Rect::new(0, 0, 60, 12);
    let mut buf = Buffer::empty(area);
    (&chart).render(area, &mut buf);
    print(&buf);

    println!();

    let used: Vec<(i64, f64)> = (0..50).map(|i| (i * 20, i as f64 * 1.5)).collect();
    let data = BurnUpData {
        start: 0,
        end: 1_200,
        now: 980,
        points: &used,
        curve: Curve::Line,
        total: 73.5,
        billed: None,
        projected_end: Some(90.0),
        limit: Some(100.0),
        thresholds: &[50.0, 80.0, 100.0],
        crossings: &[],
        marked: &[],
    };
    let burnup = BurnUp::new(&data).palette(palette).braille(true);
    let area = Rect::new(0, 0, 60, 12);
    let mut buf = Buffer::empty(area);
    (&burnup).render(area, &mut buf);
    print(&buf);
}
