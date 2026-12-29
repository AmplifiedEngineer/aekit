// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! A panel with notes, a progress bar and key hints, printed from a buffer.

use aekit::theme::{ColorDepth, Theme};
use aekit::tui::glyphs::Glyphs;
use aekit::tui::ratatui::buffer::Buffer;
use aekit::tui::ratatui::layout::Rect;
use aekit::tui::ratatui::widgets::{Paragraph, Widget};
use aekit::tui::widgets::{dim, Fill, KeyHints, Panel, Progress};

fn main() {
    let palette = Theme::Standard.palette(ColorDepth::True);
    let area = Rect::new(0, 0, 60, 6);
    let mut buf = Buffer::empty(area);

    let panel = Panel::new("Usage")
        .note(dim(&palette, "five hour"))
        .focused(true);
    let block = panel.block(&palette, area);
    let inner = block.inner(area);
    block.render(area, &mut buf);

    let bar = Progress::new(0.62)
        .width(40)
        .fill(Fill::ByLevel)
        .glyphs(Glyphs::Wide)
        .line(&palette);
    let hints = KeyHints::new(&[("q", "quit"), ("tab", "next panel")]).line(&palette);
    Paragraph::new(vec![bar, hints]).render(inner, &mut buf);

    for y in area.y..area.bottom() {
        let row: String = (area.x..area.right())
            .map(|x| buf[(x, y)].symbol())
            .collect();
        println!("{}", row.trim_end());
    }
}
