// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Turns the neutral theme into ratatui colors.

use ratatui::style::Color;

use crate::theme::{Ansi, ColorDepth, Ink, Palette, Rgb};

/// How far the screen behind a window fades into the ground by default, in
/// percent.
pub(crate) const DEFAULT_FADE: u8 = 70;

impl From<Ansi> for Color {
    fn from(ansi: Ansi) -> Color {
        match ansi {
            Ansi::Black => Color::Black,
            Ansi::Red => Color::Red,
            Ansi::Green => Color::Green,
            Ansi::Yellow => Color::Yellow,
            Ansi::Blue => Color::Blue,
            Ansi::Magenta => Color::Magenta,
            Ansi::Cyan => Color::Cyan,
            Ansi::Gray => Color::Gray,
            Ansi::DarkGray => Color::DarkGray,
            Ansi::LightRed => Color::LightRed,
            Ansi::LightGreen => Color::LightGreen,
            Ansi::LightYellow => Color::LightYellow,
            Ansi::LightBlue => Color::LightBlue,
            Ansi::LightMagenta => Color::LightMagenta,
            Ansi::LightCyan => Color::LightCyan,
            Ansi::White => Color::White,
        }
    }
}

/// The 16 basic colors with the values xterm shows, for the nearest match.
const BASIC: [(Ansi, Rgb); 16] = [
    (Ansi::Black, Rgb(0, 0, 0)),
    (Ansi::Red, Rgb(205, 0, 0)),
    (Ansi::Green, Rgb(0, 205, 0)),
    (Ansi::Yellow, Rgb(205, 205, 0)),
    (Ansi::Blue, Rgb(0, 0, 238)),
    (Ansi::Magenta, Rgb(205, 0, 205)),
    (Ansi::Cyan, Rgb(0, 205, 205)),
    (Ansi::Gray, Rgb(229, 229, 229)),
    (Ansi::DarkGray, Rgb(127, 127, 127)),
    (Ansi::LightRed, Rgb(255, 0, 0)),
    (Ansi::LightGreen, Rgb(0, 255, 0)),
    (Ansi::LightYellow, Rgb(255, 255, 0)),
    (Ansi::LightBlue, Rgb(92, 92, 255)),
    (Ansi::LightMagenta, Rgb(255, 0, 255)),
    (Ansi::LightCyan, Rgb(0, 255, 255)),
    (Ansi::White, Rgb(255, 255, 255)),
];

fn distance(a: Rgb, b: Rgb) -> i32 {
    let d = |x: u8, y: u8| (i32::from(x) - i32::from(y)).pow(2);
    d(a.0, b.0) + d(a.1, b.1) + d(a.2, b.2)
}

/// The nearest of the 6 levels of the 256 color cube.
fn cube_level(v: u8) -> u8 {
    const LEVELS: [u8; 6] = [0, 95, 135, 175, 215, 255];
    (0..6u8)
        .min_by_key(|i| (i32::from(LEVELS[usize::from(*i)]) - i32::from(v)).abs())
        .unwrap_or(0)
}

/// Turns a neutral [`Rgb`] into a ratatui color for a terminal depth.
pub trait RgbExt {
    /// This color at the given depth. 256 colors use the cube or, for a gray,
    /// the 24 step gray ramp, whichever is nearer.
    fn at(self, depth: ColorDepth) -> Color;
}

impl RgbExt for Rgb {
    fn at(self, depth: ColorDepth) -> Color {
        match depth {
            ColorDepth::True => Color::Rgb(self.0, self.1, self.2),
            ColorDepth::Ansi256 => {
                let levels = [0, 95, 135, 175, 215, 255];
                let (r, g, b) = (cube_level(self.0), cube_level(self.1), cube_level(self.2));
                let cube = Rgb(
                    levels[usize::from(r)],
                    levels[usize::from(g)],
                    levels[usize::from(b)],
                );
                let avg = ((u16::from(self.0) + u16::from(self.1) + u16::from(self.2)) / 3) as u8;
                let step = (i32::from(avg) - 8 + 5) / 10;
                let step = step.clamp(0, 23) as u8;
                let ramp_v = 8 + 10 * step;
                let ramp = Rgb(ramp_v, ramp_v, ramp_v);
                if distance(self, ramp) < distance(self, cube) {
                    Color::Indexed(232 + step)
                } else {
                    Color::Indexed(16 + 36 * r + 6 * g + b)
                }
            }
            ColorDepth::Ansi16 => BASIC
                .iter()
                .min_by_key(|(_, c)| distance(self, *c))
                .map_or(Color::Reset, |(ansi, _)| Color::from(*ansi)),
        }
    }
}

/// `color` blended `percent` of the way into the ground, or the secondary color
/// where the terminal picks one of the two.
pub(crate) fn faded(pal: &Palette, color: Color, percent: u8) -> Color {
    match (color, pal.color(pal.bg)) {
        (Color::Rgb(r, g, b), Color::Rgb(br, bg, bb)) => {
            let share = f64::from(percent.min(100)) / 100.0;
            let mix = |from: u8, to: u8| {
                (f64::from(from) + (f64::from(to) - f64::from(from)) * share).round() as u8
            };
            Color::Rgb(mix(r, br), mix(g, bg), mix(b, bb))
        }
        _ => pal.color(pal.inactive),
    }
}

/// A palette's roles as ratatui colors.
pub trait PaletteExt {
    /// `color` faded most of the way into the ground, for what lies behind a
    /// window. A color the terminal picks itself has no value to blend, so it
    /// becomes the secondary color.
    fn behind(&self, color: Color) -> Color;

    /// The ratatui color of an ink at this palette's depth.
    fn color(&self, ink: Ink) -> Color;
}

impl PaletteExt for Palette {
    fn behind(&self, color: Color) -> Color {
        faded(self, color, DEFAULT_FADE)
    }

    fn color(&self, ink: Ink) -> Color {
        match ink {
            Ink::Default => Color::Reset,
            Ink::Named(ansi) => Color::from(ansi),
            Ink::Rgb(rgb) => rgb.at(self.depth),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::a11y::{contrast, meets, Level, NON_TEXT_CONTRAST, TEXT_CONTRAST};
    use crate::theme::{Theme, SERIES};

    const fn gray(v: u8) -> Rgb {
        Rgb(v, v, v)
    }

    const DEPTHS: [ColorDepth; 3] = [ColorDepth::True, ColorDepth::Ansi256, ColorDepth::Ansi16];
    const USAGE_SAMPLES: [f64; 8] = [0.0, 50.0, 60.0, 70.0, 80.0, 90.0, 95.0, 100.0];

    /// One line per theme, depth and color slot: `theme depth slot color`.
    fn color_table() -> Vec<String> {
        let mut rows = Vec::new();
        for theme in Theme::ALL {
            for depth in DEPTHS {
                let p = theme.palette(depth);
                // Naming every field makes a new palette field fail to build
                // until it gets rows here.
                let Palette {
                    depth: _,
                    mono: _,
                    bg,
                    surface,
                    panel,
                    fg,
                    title,
                    hi,
                    on_hi,
                    sel_bg,
                    sel_fg,
                    inactive,
                    border,
                    track,
                    live,
                    warn,
                    error,
                    usage: _,
                    usage_text: _,
                    wash: _,
                    series,
                } = p;
                let mut slots = vec![
                    ("bg".to_string(), bg),
                    ("surface".to_string(), surface),
                    ("panel".to_string(), panel),
                    ("fg".to_string(), fg),
                    ("title".to_string(), title),
                    ("hi".to_string(), hi),
                    ("on_hi".to_string(), on_hi),
                    ("sel_bg".to_string(), sel_bg),
                    ("sel_fg".to_string(), sel_fg),
                    ("inactive".to_string(), inactive),
                    ("border".to_string(), border),
                    ("track".to_string(), track),
                    ("live".to_string(), live),
                    ("warn".to_string(), warn),
                    ("error".to_string(), error),
                ];
                for (i, ink) in series.iter().enumerate() {
                    slots.push((format!("series{i}"), *ink));
                }
                for pct in USAGE_SAMPLES {
                    slots.push((format!("usage{pct}"), p.usage_ink(pct)));
                }
                for pct in USAGE_SAMPLES {
                    slots.push((format!("usage_text{pct}"), p.usage_text_ink(pct)));
                }
                for (slot, ink) in slots {
                    rows.push(format!("{theme:?} {depth:?} {slot} {:?}", p.color(ink)));
                }
            }
        }
        rows
    }

    /// Frozen output of `Palette::color` for every slot of every theme and depth.
    const COLOR_TABLE: &str = "\
Standard True bg Rgb(16, 18, 22)
Standard True surface Rgb(26, 30, 38)
Standard True panel Rgb(16, 18, 22)
Standard True fg Rgb(213, 217, 224)
Standard True title Rgb(213, 217, 224)
Standard True hi Rgb(92, 200, 255)
Standard True on_hi Rgb(16, 18, 22)
Standard True sel_bg Rgb(35, 41, 54)
Standard True sel_fg Rgb(213, 217, 224)
Standard True inactive Rgb(128, 136, 150)
Standard True border Rgb(54, 60, 71)
Standard True track Rgb(42, 48, 59)
Standard True live Rgb(79, 209, 139)
Standard True warn Rgb(255, 181, 71)
Standard True error Rgb(255, 107, 94)
Standard True series0 Rgb(92, 200, 255)
Standard True series1 Rgb(245, 143, 183)
Standard True series2 Rgb(255, 181, 71)
Standard True series3 Rgb(79, 209, 139)
Standard True series4 Rgb(195, 166, 255)
Standard True series5 Rgb(63, 127, 208)
Standard True series6 Rgb(181, 121, 44)
Standard True series7 Rgb(169, 176, 187)
Standard True usage0 Rgb(79, 209, 139)
Standard True usage50 Rgb(216, 220, 90)
Standard True usage60 Rgb(216, 220, 90)
Standard True usage70 Rgb(255, 181, 71)
Standard True usage80 Rgb(255, 181, 71)
Standard True usage90 Rgb(255, 107, 94)
Standard True usage95 Rgb(255, 107, 94)
Standard True usage100 Rgb(255, 107, 94)
Standard True usage_text0 Rgb(79, 209, 139)
Standard True usage_text50 Rgb(216, 220, 90)
Standard True usage_text60 Rgb(216, 220, 90)
Standard True usage_text70 Rgb(255, 181, 71)
Standard True usage_text80 Rgb(255, 181, 71)
Standard True usage_text90 Rgb(255, 107, 94)
Standard True usage_text95 Rgb(255, 107, 94)
Standard True usage_text100 Rgb(255, 107, 94)
Standard Ansi256 bg Indexed(233)
Standard Ansi256 surface Indexed(234)
Standard Ansi256 panel Indexed(233)
Standard Ansi256 fg Indexed(253)
Standard Ansi256 title Indexed(253)
Standard Ansi256 hi Indexed(81)
Standard Ansi256 on_hi Indexed(233)
Standard Ansi256 sel_bg Indexed(236)
Standard Ansi256 sel_fg Indexed(253)
Standard Ansi256 inactive Indexed(245)
Standard Ansi256 border Indexed(237)
Standard Ansi256 track Indexed(236)
Standard Ansi256 live Indexed(78)
Standard Ansi256 warn Indexed(215)
Standard Ansi256 error Indexed(203)
Standard Ansi256 series0 Indexed(81)
Standard Ansi256 series1 Indexed(211)
Standard Ansi256 series2 Indexed(215)
Standard Ansi256 series3 Indexed(78)
Standard Ansi256 series4 Indexed(147)
Standard Ansi256 series5 Indexed(68)
Standard Ansi256 series6 Indexed(136)
Standard Ansi256 series7 Indexed(249)
Standard Ansi256 usage0 Indexed(78)
Standard Ansi256 usage50 Indexed(185)
Standard Ansi256 usage60 Indexed(185)
Standard Ansi256 usage70 Indexed(215)
Standard Ansi256 usage80 Indexed(215)
Standard Ansi256 usage90 Indexed(203)
Standard Ansi256 usage95 Indexed(203)
Standard Ansi256 usage100 Indexed(203)
Standard Ansi256 usage_text0 Indexed(78)
Standard Ansi256 usage_text50 Indexed(185)
Standard Ansi256 usage_text60 Indexed(185)
Standard Ansi256 usage_text70 Indexed(215)
Standard Ansi256 usage_text80 Indexed(215)
Standard Ansi256 usage_text90 Indexed(203)
Standard Ansi256 usage_text95 Indexed(203)
Standard Ansi256 usage_text100 Indexed(203)
Standard Ansi16 bg Reset
Standard Ansi16 surface Reset
Standard Ansi16 panel Reset
Standard Ansi16 fg Reset
Standard Ansi16 title Reset
Standard Ansi16 hi Cyan
Standard Ansi16 on_hi Black
Standard Ansi16 sel_bg Blue
Standard Ansi16 sel_fg White
Standard Ansi16 inactive DarkGray
Standard Ansi16 border DarkGray
Standard Ansi16 track DarkGray
Standard Ansi16 live Green
Standard Ansi16 warn Yellow
Standard Ansi16 error Red
Standard Ansi16 series0 Cyan
Standard Ansi16 series1 Yellow
Standard Ansi16 series2 Magenta
Standard Ansi16 series3 Green
Standard Ansi16 series4 LightRed
Standard Ansi16 series5 LightBlue
Standard Ansi16 series6 LightMagenta
Standard Ansi16 series7 LightGreen
Standard Ansi16 usage0 Green
Standard Ansi16 usage50 Yellow
Standard Ansi16 usage60 Yellow
Standard Ansi16 usage70 LightRed
Standard Ansi16 usage80 LightRed
Standard Ansi16 usage90 Red
Standard Ansi16 usage95 Red
Standard Ansi16 usage100 Red
Standard Ansi16 usage_text0 Green
Standard Ansi16 usage_text50 Yellow
Standard Ansi16 usage_text60 Yellow
Standard Ansi16 usage_text70 LightRed
Standard Ansi16 usage_text80 LightRed
Standard Ansi16 usage_text90 Red
Standard Ansi16 usage_text95 Red
Standard Ansi16 usage_text100 Red
Spectrum True bg Rgb(16, 18, 22)
Spectrum True surface Rgb(26, 30, 38)
Spectrum True panel Rgb(16, 18, 22)
Spectrum True fg Rgb(213, 217, 224)
Spectrum True title Rgb(213, 217, 224)
Spectrum True hi Rgb(92, 200, 255)
Spectrum True on_hi Rgb(16, 18, 22)
Spectrum True sel_bg Rgb(35, 41, 54)
Spectrum True sel_fg Rgb(213, 217, 224)
Spectrum True inactive Rgb(128, 136, 150)
Spectrum True border Rgb(54, 60, 71)
Spectrum True track Rgb(42, 48, 59)
Spectrum True live Rgb(29, 191, 56)
Spectrum True warn Rgb(242, 133, 24)
Spectrum True error Rgb(255, 89, 89)
Spectrum True series0 Rgb(92, 200, 255)
Spectrum True series1 Rgb(245, 143, 183)
Spectrum True series2 Rgb(255, 181, 71)
Spectrum True series3 Rgb(79, 209, 139)
Spectrum True series4 Rgb(195, 166, 255)
Spectrum True series5 Rgb(63, 127, 208)
Spectrum True series6 Rgb(181, 121, 44)
Spectrum True series7 Rgb(169, 176, 187)
Spectrum True usage0 Rgb(29, 191, 56)
Spectrum True usage50 Rgb(29, 191, 56)
Spectrum True usage60 Rgb(117, 217, 33)
Spectrum True usage70 Rgb(242, 225, 36)
Spectrum True usage80 Rgb(242, 180, 30)
Spectrum True usage90 Rgb(242, 133, 24)
Spectrum True usage95 Rgb(249, 104, 56)
Spectrum True usage100 Rgb(255, 89, 89)
Spectrum True usage_text0 Rgb(29, 191, 56)
Spectrum True usage_text50 Rgb(29, 191, 56)
Spectrum True usage_text60 Rgb(117, 217, 33)
Spectrum True usage_text70 Rgb(242, 225, 36)
Spectrum True usage_text80 Rgb(242, 180, 30)
Spectrum True usage_text90 Rgb(242, 133, 24)
Spectrum True usage_text95 Rgb(249, 104, 56)
Spectrum True usage_text100 Rgb(255, 89, 89)
Spectrum Ansi256 bg Indexed(233)
Spectrum Ansi256 surface Indexed(234)
Spectrum Ansi256 panel Indexed(233)
Spectrum Ansi256 fg Indexed(253)
Spectrum Ansi256 title Indexed(253)
Spectrum Ansi256 hi Indexed(81)
Spectrum Ansi256 on_hi Indexed(233)
Spectrum Ansi256 sel_bg Indexed(236)
Spectrum Ansi256 sel_fg Indexed(253)
Spectrum Ansi256 inactive Indexed(245)
Spectrum Ansi256 border Indexed(237)
Spectrum Ansi256 track Indexed(236)
Spectrum Ansi256 live Indexed(35)
Spectrum Ansi256 warn Indexed(208)
Spectrum Ansi256 error Indexed(203)
Spectrum Ansi256 series0 Indexed(81)
Spectrum Ansi256 series1 Indexed(211)
Spectrum Ansi256 series2 Indexed(215)
Spectrum Ansi256 series3 Indexed(78)
Spectrum Ansi256 series4 Indexed(147)
Spectrum Ansi256 series5 Indexed(68)
Spectrum Ansi256 series6 Indexed(136)
Spectrum Ansi256 series7 Indexed(249)
Spectrum Ansi256 usage0 Indexed(35)
Spectrum Ansi256 usage50 Indexed(35)
Spectrum Ansi256 usage60 Indexed(112)
Spectrum Ansi256 usage70 Indexed(220)
Spectrum Ansi256 usage80 Indexed(214)
Spectrum Ansi256 usage90 Indexed(208)
Spectrum Ansi256 usage95 Indexed(203)
Spectrum Ansi256 usage100 Indexed(203)
Spectrum Ansi256 usage_text0 Indexed(35)
Spectrum Ansi256 usage_text50 Indexed(35)
Spectrum Ansi256 usage_text60 Indexed(112)
Spectrum Ansi256 usage_text70 Indexed(220)
Spectrum Ansi256 usage_text80 Indexed(214)
Spectrum Ansi256 usage_text90 Indexed(208)
Spectrum Ansi256 usage_text95 Indexed(203)
Spectrum Ansi256 usage_text100 Indexed(203)
Spectrum Ansi16 bg Reset
Spectrum Ansi16 surface Reset
Spectrum Ansi16 panel Reset
Spectrum Ansi16 fg Reset
Spectrum Ansi16 title Reset
Spectrum Ansi16 hi Cyan
Spectrum Ansi16 on_hi Black
Spectrum Ansi16 sel_bg Blue
Spectrum Ansi16 sel_fg White
Spectrum Ansi16 inactive DarkGray
Spectrum Ansi16 border DarkGray
Spectrum Ansi16 track DarkGray
Spectrum Ansi16 live Green
Spectrum Ansi16 warn Yellow
Spectrum Ansi16 error LightRed
Spectrum Ansi16 series0 Cyan
Spectrum Ansi16 series1 Yellow
Spectrum Ansi16 series2 Magenta
Spectrum Ansi16 series3 Green
Spectrum Ansi16 series4 LightRed
Spectrum Ansi16 series5 LightBlue
Spectrum Ansi16 series6 LightMagenta
Spectrum Ansi16 series7 LightGreen
Spectrum Ansi16 usage0 Green
Spectrum Ansi16 usage50 Green
Spectrum Ansi16 usage60 Yellow
Spectrum Ansi16 usage70 LightYellow
Spectrum Ansi16 usage80 Yellow
Spectrum Ansi16 usage90 Yellow
Spectrum Ansi16 usage95 LightRed
Spectrum Ansi16 usage100 LightRed
Spectrum Ansi16 usage_text0 Green
Spectrum Ansi16 usage_text50 Green
Spectrum Ansi16 usage_text60 Yellow
Spectrum Ansi16 usage_text70 LightYellow
Spectrum Ansi16 usage_text80 Yellow
Spectrum Ansi16 usage_text90 Yellow
Spectrum Ansi16 usage_text95 LightRed
Spectrum Ansi16 usage_text100 LightRed
Safe True bg Rgb(16, 18, 22)
Safe True surface Rgb(21, 24, 31)
Safe True panel Rgb(16, 18, 22)
Safe True fg Rgb(213, 217, 224)
Safe True title Rgb(213, 217, 224)
Safe True hi Rgb(86, 180, 233)
Safe True on_hi Rgb(16, 18, 22)
Safe True sel_bg Rgb(35, 41, 54)
Safe True sel_fg Rgb(213, 217, 224)
Safe True inactive Rgb(128, 136, 150)
Safe True border Rgb(54, 60, 71)
Safe True track Rgb(42, 48, 59)
Safe True live Rgb(0, 158, 115)
Safe True warn Rgb(230, 159, 0)
Safe True error Rgb(213, 94, 0)
Safe True series0 Rgb(86, 180, 233)
Safe True series1 Rgb(230, 159, 0)
Safe True series2 Rgb(204, 121, 167)
Safe True series3 Rgb(0, 158, 115)
Safe True series4 Rgb(240, 228, 66)
Safe True series5 Rgb(27, 111, 181)
Safe True series6 Rgb(213, 94, 0)
Safe True series7 Rgb(187, 187, 187)
Safe True usage0 Rgb(0, 158, 116)
Safe True usage50 Rgb(0, 158, 116)
Safe True usage60 Rgb(56, 199, 28)
Safe True usage70 Rgb(240, 228, 67)
Safe True usage80 Rgb(235, 196, 33)
Safe True usage90 Rgb(230, 157, 0)
Safe True usage95 Rgb(222, 124, 0)
Safe True usage100 Rgb(214, 93, 0)
Safe True usage_text0 Rgb(0, 158, 116)
Safe True usage_text50 Rgb(0, 158, 116)
Safe True usage_text60 Rgb(56, 199, 28)
Safe True usage_text70 Rgb(240, 228, 67)
Safe True usage_text80 Rgb(235, 196, 33)
Safe True usage_text90 Rgb(230, 157, 0)
Safe True usage_text95 Rgb(222, 124, 0)
Safe True usage_text100 Rgb(214, 93, 0)
Safe Ansi256 bg Indexed(233)
Safe Ansi256 surface Indexed(234)
Safe Ansi256 panel Indexed(233)
Safe Ansi256 fg Indexed(253)
Safe Ansi256 title Indexed(253)
Safe Ansi256 hi Indexed(74)
Safe Ansi256 on_hi Indexed(233)
Safe Ansi256 sel_bg Indexed(236)
Safe Ansi256 sel_fg Indexed(253)
Safe Ansi256 inactive Indexed(245)
Safe Ansi256 border Indexed(237)
Safe Ansi256 track Indexed(236)
Safe Ansi256 live Indexed(35)
Safe Ansi256 warn Indexed(178)
Safe Ansi256 error Indexed(166)
Safe Ansi256 series0 Indexed(74)
Safe Ansi256 series1 Indexed(178)
Safe Ansi256 series2 Indexed(175)
Safe Ansi256 series3 Indexed(35)
Safe Ansi256 series4 Indexed(221)
Safe Ansi256 series5 Indexed(25)
Safe Ansi256 series6 Indexed(166)
Safe Ansi256 series7 Indexed(250)
Safe Ansi256 usage0 Indexed(36)
Safe Ansi256 usage50 Indexed(36)
Safe Ansi256 usage60 Indexed(76)
Safe Ansi256 usage70 Indexed(221)
Safe Ansi256 usage80 Indexed(184)
Safe Ansi256 usage90 Indexed(178)
Safe Ansi256 usage95 Indexed(172)
Safe Ansi256 usage100 Indexed(166)
Safe Ansi256 usage_text0 Indexed(36)
Safe Ansi256 usage_text50 Indexed(36)
Safe Ansi256 usage_text60 Indexed(76)
Safe Ansi256 usage_text70 Indexed(221)
Safe Ansi256 usage_text80 Indexed(184)
Safe Ansi256 usage_text90 Indexed(178)
Safe Ansi256 usage_text95 Indexed(172)
Safe Ansi256 usage_text100 Indexed(166)
Safe Ansi16 bg Reset
Safe Ansi16 surface Black
Safe Ansi16 panel Reset
Safe Ansi16 fg Reset
Safe Ansi16 title Reset
Safe Ansi16 hi LightBlue
Safe Ansi16 on_hi Black
Safe Ansi16 sel_bg Blue
Safe Ansi16 sel_fg White
Safe Ansi16 inactive DarkGray
Safe Ansi16 border DarkGray
Safe Ansi16 track DarkGray
Safe Ansi16 live Cyan
Safe Ansi16 warn Yellow
Safe Ansi16 error Red
Safe Ansi16 series0 LightBlue
Safe Ansi16 series1 Yellow
Safe Ansi16 series2 DarkGray
Safe Ansi16 series3 Cyan
Safe Ansi16 series4 LightYellow
Safe Ansi16 series5 LightBlue
Safe Ansi16 series6 Red
Safe Ansi16 series7 Gray
Safe Ansi16 usage0 Cyan
Safe Ansi16 usage50 Cyan
Safe Ansi16 usage60 Green
Safe Ansi16 usage70 LightYellow
Safe Ansi16 usage80 Yellow
Safe Ansi16 usage90 Yellow
Safe Ansi16 usage95 Yellow
Safe Ansi16 usage100 Red
Safe Ansi16 usage_text0 Cyan
Safe Ansi16 usage_text50 Cyan
Safe Ansi16 usage_text60 Green
Safe Ansi16 usage_text70 LightYellow
Safe Ansi16 usage_text80 Yellow
Safe Ansi16 usage_text90 Yellow
Safe Ansi16 usage_text95 Yellow
Safe Ansi16 usage_text100 Red
Dark True bg Reset
Dark True surface Reset
Dark True panel Reset
Dark True fg Reset
Dark True title Reset
Dark True hi Cyan
Dark True on_hi Black
Dark True sel_bg Blue
Dark True sel_fg White
Dark True inactive DarkGray
Dark True border DarkGray
Dark True track DarkGray
Dark True live Green
Dark True warn Yellow
Dark True error Red
Dark True series0 Cyan
Dark True series1 Yellow
Dark True series2 Magenta
Dark True series3 Green
Dark True series4 LightRed
Dark True series5 LightBlue
Dark True series6 LightMagenta
Dark True series7 LightGreen
Dark True usage0 Green
Dark True usage50 Yellow
Dark True usage60 Yellow
Dark True usage70 LightRed
Dark True usage80 LightRed
Dark True usage90 Red
Dark True usage95 Red
Dark True usage100 Red
Dark True usage_text0 Green
Dark True usage_text50 Yellow
Dark True usage_text60 Yellow
Dark True usage_text70 LightRed
Dark True usage_text80 LightRed
Dark True usage_text90 Red
Dark True usage_text95 Red
Dark True usage_text100 Red
Dark Ansi256 bg Reset
Dark Ansi256 surface Reset
Dark Ansi256 panel Reset
Dark Ansi256 fg Reset
Dark Ansi256 title Reset
Dark Ansi256 hi Cyan
Dark Ansi256 on_hi Black
Dark Ansi256 sel_bg Blue
Dark Ansi256 sel_fg White
Dark Ansi256 inactive DarkGray
Dark Ansi256 border DarkGray
Dark Ansi256 track DarkGray
Dark Ansi256 live Green
Dark Ansi256 warn Yellow
Dark Ansi256 error Red
Dark Ansi256 series0 Cyan
Dark Ansi256 series1 Yellow
Dark Ansi256 series2 Magenta
Dark Ansi256 series3 Green
Dark Ansi256 series4 LightRed
Dark Ansi256 series5 LightBlue
Dark Ansi256 series6 LightMagenta
Dark Ansi256 series7 LightGreen
Dark Ansi256 usage0 Green
Dark Ansi256 usage50 Yellow
Dark Ansi256 usage60 Yellow
Dark Ansi256 usage70 LightRed
Dark Ansi256 usage80 LightRed
Dark Ansi256 usage90 Red
Dark Ansi256 usage95 Red
Dark Ansi256 usage100 Red
Dark Ansi256 usage_text0 Green
Dark Ansi256 usage_text50 Yellow
Dark Ansi256 usage_text60 Yellow
Dark Ansi256 usage_text70 LightRed
Dark Ansi256 usage_text80 LightRed
Dark Ansi256 usage_text90 Red
Dark Ansi256 usage_text95 Red
Dark Ansi256 usage_text100 Red
Dark Ansi16 bg Reset
Dark Ansi16 surface Reset
Dark Ansi16 panel Reset
Dark Ansi16 fg Reset
Dark Ansi16 title Reset
Dark Ansi16 hi Cyan
Dark Ansi16 on_hi Black
Dark Ansi16 sel_bg Blue
Dark Ansi16 sel_fg White
Dark Ansi16 inactive DarkGray
Dark Ansi16 border DarkGray
Dark Ansi16 track DarkGray
Dark Ansi16 live Green
Dark Ansi16 warn Yellow
Dark Ansi16 error Red
Dark Ansi16 series0 Cyan
Dark Ansi16 series1 Yellow
Dark Ansi16 series2 Magenta
Dark Ansi16 series3 Green
Dark Ansi16 series4 LightRed
Dark Ansi16 series5 LightBlue
Dark Ansi16 series6 LightMagenta
Dark Ansi16 series7 LightGreen
Dark Ansi16 usage0 Green
Dark Ansi16 usage50 Yellow
Dark Ansi16 usage60 Yellow
Dark Ansi16 usage70 LightRed
Dark Ansi16 usage80 LightRed
Dark Ansi16 usage90 Red
Dark Ansi16 usage95 Red
Dark Ansi16 usage100 Red
Dark Ansi16 usage_text0 Green
Dark Ansi16 usage_text50 Yellow
Dark Ansi16 usage_text60 Yellow
Dark Ansi16 usage_text70 LightRed
Dark Ansi16 usage_text80 LightRed
Dark Ansi16 usage_text90 Red
Dark Ansi16 usage_text95 Red
Dark Ansi16 usage_text100 Red
Light True bg Rgb(232, 236, 242)
Light True surface Rgb(255, 255, 255)
Light True panel Rgb(255, 255, 255)
Light True fg Rgb(27, 33, 48)
Light True title Rgb(27, 33, 48)
Light True hi Rgb(11, 99, 216)
Light True on_hi Rgb(255, 255, 255)
Light True sel_bg Rgb(219, 231, 252)
Light True sel_fg Rgb(27, 33, 48)
Light True inactive Rgb(90, 101, 117)
Light True border Rgb(201, 209, 221)
Light True track Rgb(223, 229, 237)
Light True live Rgb(12, 116, 64)
Light True warn Rgb(168, 71, 0)
Light True error Rgb(200, 30, 30)
Light True series0 Rgb(11, 99, 216)
Light True series1 Rgb(224, 70, 127)
Light True series2 Rgb(214, 117, 0)
Light True series3 Rgb(34, 165, 95)
Light True series4 Rgb(139, 92, 246)
Light True series5 Rgb(30, 79, 168)
Light True series6 Rgb(160, 102, 27)
Light True series7 Rgb(135, 146, 162)
Light True usage0 Rgb(34, 181, 102)
Light True usage50 Rgb(240, 180, 0)
Light True usage60 Rgb(240, 180, 0)
Light True usage70 Rgb(245, 130, 31)
Light True usage80 Rgb(245, 130, 31)
Light True usage90 Rgb(229, 56, 59)
Light True usage95 Rgb(229, 56, 59)
Light True usage100 Rgb(229, 56, 59)
Light True usage_text0 Rgb(12, 116, 64)
Light True usage_text50 Rgb(133, 96, 0)
Light True usage_text60 Rgb(133, 96, 0)
Light True usage_text70 Rgb(168, 71, 0)
Light True usage_text80 Rgb(168, 71, 0)
Light True usage_text90 Rgb(200, 30, 30)
Light True usage_text95 Rgb(200, 30, 30)
Light True usage_text100 Rgb(200, 30, 30)
Light Ansi256 bg Indexed(255)
Light Ansi256 surface Indexed(231)
Light Ansi256 panel Indexed(231)
Light Ansi256 fg Indexed(235)
Light Ansi256 title Indexed(235)
Light Ansi256 hi Indexed(26)
Light Ansi256 on_hi Indexed(231)
Light Ansi256 sel_bg Indexed(189)
Light Ansi256 sel_fg Indexed(235)
Light Ansi256 inactive Indexed(60)
Light Ansi256 border Indexed(252)
Light Ansi256 track Indexed(254)
Light Ansi256 live Indexed(29)
Light Ansi256 warn Indexed(130)
Light Ansi256 error Indexed(160)
Light Ansi256 series0 Indexed(26)
Light Ansi256 series1 Indexed(168)
Light Ansi256 series2 Indexed(172)
Light Ansi256 series3 Indexed(35)
Light Ansi256 series4 Indexed(99)
Light Ansi256 series5 Indexed(25)
Light Ansi256 series6 Indexed(130)
Light Ansi256 series7 Indexed(103)
Light Ansi256 usage0 Indexed(35)
Light Ansi256 usage50 Indexed(214)
Light Ansi256 usage60 Indexed(214)
Light Ansi256 usage70 Indexed(208)
Light Ansi256 usage80 Indexed(208)
Light Ansi256 usage90 Indexed(167)
Light Ansi256 usage95 Indexed(167)
Light Ansi256 usage100 Indexed(167)
Light Ansi256 usage_text0 Indexed(29)
Light Ansi256 usage_text50 Indexed(94)
Light Ansi256 usage_text60 Indexed(94)
Light Ansi256 usage_text70 Indexed(130)
Light Ansi256 usage_text80 Indexed(130)
Light Ansi256 usage_text90 Indexed(160)
Light Ansi256 usage_text95 Indexed(160)
Light Ansi256 usage_text100 Indexed(160)
Light Ansi16 bg Reset
Light Ansi16 surface Reset
Light Ansi16 panel Reset
Light Ansi16 fg Reset
Light Ansi16 title Reset
Light Ansi16 hi Blue
Light Ansi16 on_hi White
Light Ansi16 sel_bg Gray
Light Ansi16 sel_fg Black
Light Ansi16 inactive Gray
Light Ansi16 border Gray
Light Ansi16 track Gray
Light Ansi16 live Green
Light Ansi16 warn Red
Light Ansi16 error Red
Light Ansi16 series0 Blue
Light Ansi16 series1 Red
Light Ansi16 series2 Magenta
Light Ansi16 series3 Green
Light Ansi16 series4 Red
Light Ansi16 series5 Cyan
Light Ansi16 series6 DarkGray
Light Ansi16 series7 Yellow
Light Ansi16 usage0 Green
Light Ansi16 usage50 Red
Light Ansi16 usage60 Red
Light Ansi16 usage70 Magenta
Light Ansi16 usage80 Magenta
Light Ansi16 usage90 Red
Light Ansi16 usage95 Red
Light Ansi16 usage100 Red
Light Ansi16 usage_text0 Green
Light Ansi16 usage_text50 Red
Light Ansi16 usage_text60 Red
Light Ansi16 usage_text70 Magenta
Light Ansi16 usage_text80 Magenta
Light Ansi16 usage_text90 Red
Light Ansi16 usage_text95 Red
Light Ansi16 usage_text100 Red
Contrast True bg Rgb(0, 0, 0)
Contrast True surface Rgb(20, 20, 20)
Contrast True panel Rgb(0, 0, 0)
Contrast True fg Rgb(255, 255, 255)
Contrast True title Rgb(255, 255, 255)
Contrast True hi Rgb(92, 200, 255)
Contrast True on_hi Rgb(0, 0, 0)
Contrast True sel_bg Rgb(16, 28, 51)
Contrast True sel_fg Rgb(255, 255, 255)
Contrast True inactive Rgb(179, 179, 179)
Contrast True border Rgb(122, 122, 122)
Contrast True track Rgb(42, 42, 42)
Contrast True live Rgb(61, 220, 151)
Contrast True warn Rgb(240, 228, 66)
Contrast True error Rgb(255, 138, 92)
Contrast True series0 Rgb(86, 180, 233)
Contrast True series1 Rgb(230, 159, 0)
Contrast True series2 Rgb(204, 121, 167)
Contrast True series3 Rgb(0, 158, 115)
Contrast True series4 Rgb(240, 228, 66)
Contrast True series5 Rgb(27, 111, 181)
Contrast True series6 Rgb(213, 94, 0)
Contrast True series7 Rgb(187, 187, 187)
Contrast True usage0 Rgb(61, 220, 151)
Contrast True usage50 Rgb(240, 228, 66)
Contrast True usage60 Rgb(240, 228, 66)
Contrast True usage70 Rgb(255, 169, 77)
Contrast True usage80 Rgb(255, 169, 77)
Contrast True usage90 Rgb(255, 138, 92)
Contrast True usage95 Rgb(255, 138, 92)
Contrast True usage100 Rgb(255, 138, 92)
Contrast True usage_text0 Rgb(61, 220, 151)
Contrast True usage_text50 Rgb(240, 228, 66)
Contrast True usage_text60 Rgb(240, 228, 66)
Contrast True usage_text70 Rgb(255, 169, 77)
Contrast True usage_text80 Rgb(255, 169, 77)
Contrast True usage_text90 Rgb(255, 138, 92)
Contrast True usage_text95 Rgb(255, 138, 92)
Contrast True usage_text100 Rgb(255, 138, 92)
Contrast Ansi256 bg Indexed(16)
Contrast Ansi256 surface Indexed(233)
Contrast Ansi256 panel Indexed(16)
Contrast Ansi256 fg Indexed(231)
Contrast Ansi256 title Indexed(231)
Contrast Ansi256 hi Indexed(81)
Contrast Ansi256 on_hi Indexed(16)
Contrast Ansi256 sel_bg Indexed(234)
Contrast Ansi256 sel_fg Indexed(231)
Contrast Ansi256 inactive Indexed(249)
Contrast Ansi256 border Indexed(243)
Contrast Ansi256 track Indexed(235)
Contrast Ansi256 live Indexed(78)
Contrast Ansi256 warn Indexed(221)
Contrast Ansi256 error Indexed(209)
Contrast Ansi256 series0 Indexed(74)
Contrast Ansi256 series1 Indexed(178)
Contrast Ansi256 series2 Indexed(175)
Contrast Ansi256 series3 Indexed(35)
Contrast Ansi256 series4 Indexed(221)
Contrast Ansi256 series5 Indexed(25)
Contrast Ansi256 series6 Indexed(166)
Contrast Ansi256 series7 Indexed(250)
Contrast Ansi256 usage0 Indexed(78)
Contrast Ansi256 usage50 Indexed(221)
Contrast Ansi256 usage60 Indexed(221)
Contrast Ansi256 usage70 Indexed(215)
Contrast Ansi256 usage80 Indexed(215)
Contrast Ansi256 usage90 Indexed(209)
Contrast Ansi256 usage95 Indexed(209)
Contrast Ansi256 usage100 Indexed(209)
Contrast Ansi256 usage_text0 Indexed(78)
Contrast Ansi256 usage_text50 Indexed(221)
Contrast Ansi256 usage_text60 Indexed(221)
Contrast Ansi256 usage_text70 Indexed(215)
Contrast Ansi256 usage_text80 Indexed(215)
Contrast Ansi256 usage_text90 Indexed(209)
Contrast Ansi256 usage_text95 Indexed(209)
Contrast Ansi256 usage_text100 Indexed(209)
Contrast Ansi16 bg Reset
Contrast Ansi16 surface Reset
Contrast Ansi16 panel Reset
Contrast Ansi16 fg Reset
Contrast Ansi16 title Reset
Contrast Ansi16 hi Cyan
Contrast Ansi16 on_hi Black
Contrast Ansi16 sel_bg Blue
Contrast Ansi16 sel_fg White
Contrast Ansi16 inactive DarkGray
Contrast Ansi16 border DarkGray
Contrast Ansi16 track DarkGray
Contrast Ansi16 live Green
Contrast Ansi16 warn Yellow
Contrast Ansi16 error Red
Contrast Ansi16 series0 Cyan
Contrast Ansi16 series1 Yellow
Contrast Ansi16 series2 Magenta
Contrast Ansi16 series3 Green
Contrast Ansi16 series4 LightRed
Contrast Ansi16 series5 LightBlue
Contrast Ansi16 series6 LightMagenta
Contrast Ansi16 series7 LightGreen
Contrast Ansi16 usage0 Green
Contrast Ansi16 usage50 Yellow
Contrast Ansi16 usage60 Yellow
Contrast Ansi16 usage70 LightRed
Contrast Ansi16 usage80 LightRed
Contrast Ansi16 usage90 Red
Contrast Ansi16 usage95 Red
Contrast Ansi16 usage100 Red
Contrast Ansi16 usage_text0 Green
Contrast Ansi16 usage_text50 Yellow
Contrast Ansi16 usage_text60 Yellow
Contrast Ansi16 usage_text70 LightRed
Contrast Ansi16 usage_text80 LightRed
Contrast Ansi16 usage_text90 Red
Contrast Ansi16 usage_text95 Red
Contrast Ansi16 usage_text100 Red
Mono True bg Reset
Mono True surface Reset
Mono True panel Reset
Mono True fg Reset
Mono True title Reset
Mono True hi Reset
Mono True on_hi Reset
Mono True sel_bg Reset
Mono True sel_fg Reset
Mono True inactive Reset
Mono True border Reset
Mono True track Reset
Mono True live Reset
Mono True warn Reset
Mono True error Reset
Mono True series0 Reset
Mono True series1 Reset
Mono True series2 Reset
Mono True series3 Reset
Mono True series4 Reset
Mono True series5 Reset
Mono True series6 Reset
Mono True series7 Reset
Mono True usage0 Reset
Mono True usage50 Reset
Mono True usage60 Reset
Mono True usage70 Reset
Mono True usage80 Reset
Mono True usage90 Reset
Mono True usage95 Reset
Mono True usage100 Reset
Mono True usage_text0 Reset
Mono True usage_text50 Reset
Mono True usage_text60 Reset
Mono True usage_text70 Reset
Mono True usage_text80 Reset
Mono True usage_text90 Reset
Mono True usage_text95 Reset
Mono True usage_text100 Reset
Mono Ansi256 bg Reset
Mono Ansi256 surface Reset
Mono Ansi256 panel Reset
Mono Ansi256 fg Reset
Mono Ansi256 title Reset
Mono Ansi256 hi Reset
Mono Ansi256 on_hi Reset
Mono Ansi256 sel_bg Reset
Mono Ansi256 sel_fg Reset
Mono Ansi256 inactive Reset
Mono Ansi256 border Reset
Mono Ansi256 track Reset
Mono Ansi256 live Reset
Mono Ansi256 warn Reset
Mono Ansi256 error Reset
Mono Ansi256 series0 Reset
Mono Ansi256 series1 Reset
Mono Ansi256 series2 Reset
Mono Ansi256 series3 Reset
Mono Ansi256 series4 Reset
Mono Ansi256 series5 Reset
Mono Ansi256 series6 Reset
Mono Ansi256 series7 Reset
Mono Ansi256 usage0 Reset
Mono Ansi256 usage50 Reset
Mono Ansi256 usage60 Reset
Mono Ansi256 usage70 Reset
Mono Ansi256 usage80 Reset
Mono Ansi256 usage90 Reset
Mono Ansi256 usage95 Reset
Mono Ansi256 usage100 Reset
Mono Ansi256 usage_text0 Reset
Mono Ansi256 usage_text50 Reset
Mono Ansi256 usage_text60 Reset
Mono Ansi256 usage_text70 Reset
Mono Ansi256 usage_text80 Reset
Mono Ansi256 usage_text90 Reset
Mono Ansi256 usage_text95 Reset
Mono Ansi256 usage_text100 Reset
Mono Ansi16 bg Reset
Mono Ansi16 surface Reset
Mono Ansi16 panel Reset
Mono Ansi16 fg Reset
Mono Ansi16 title Reset
Mono Ansi16 hi Reset
Mono Ansi16 on_hi Reset
Mono Ansi16 sel_bg Reset
Mono Ansi16 sel_fg Reset
Mono Ansi16 inactive Reset
Mono Ansi16 border Reset
Mono Ansi16 track Reset
Mono Ansi16 live Reset
Mono Ansi16 warn Reset
Mono Ansi16 error Reset
Mono Ansi16 series0 Reset
Mono Ansi16 series1 Reset
Mono Ansi16 series2 Reset
Mono Ansi16 series3 Reset
Mono Ansi16 series4 Reset
Mono Ansi16 series5 Reset
Mono Ansi16 series6 Reset
Mono Ansi16 series7 Reset
Mono Ansi16 usage0 Reset
Mono Ansi16 usage50 Reset
Mono Ansi16 usage60 Reset
Mono Ansi16 usage70 Reset
Mono Ansi16 usage80 Reset
Mono Ansi16 usage90 Reset
Mono Ansi16 usage95 Reset
Mono Ansi16 usage100 Reset
Mono Ansi16 usage_text0 Reset
Mono Ansi16 usage_text50 Reset
Mono Ansi16 usage_text60 Reset
Mono Ansi16 usage_text70 Reset
Mono Ansi16 usage_text80 Reset
Mono Ansi16 usage_text90 Reset
Mono Ansi16 usage_text95 Reset
Mono Ansi16 usage_text100 Reset
";

    #[test]
    fn every_ansi_color_maps_to_the_ratatui_color_of_the_same_name() {
        // Arrange
        let cases = [
            (Ansi::Black, Color::Black),
            (Ansi::Red, Color::Red),
            (Ansi::Green, Color::Green),
            (Ansi::Yellow, Color::Yellow),
            (Ansi::Blue, Color::Blue),
            (Ansi::Magenta, Color::Magenta),
            (Ansi::Cyan, Color::Cyan),
            (Ansi::Gray, Color::Gray),
            (Ansi::DarkGray, Color::DarkGray),
            (Ansi::LightRed, Color::LightRed),
            (Ansi::LightGreen, Color::LightGreen),
            (Ansi::LightYellow, Color::LightYellow),
            (Ansi::LightBlue, Color::LightBlue),
            (Ansi::LightMagenta, Color::LightMagenta),
            (Ansi::LightCyan, Color::LightCyan),
            (Ansi::White, Color::White),
        ];

        for (ansi, expected) in cases {
            // Act
            let actual = Color::from(ansi);

            // Assert
            assert_eq!(actual, expected, "{ansi:?}");
        }
    }

    #[test]
    fn every_palette_slot_keeps_its_color() {
        // Arrange
        let expected: Vec<&str> = COLOR_TABLE.lines().collect();

        // Act
        let actual = color_table();

        // Assert
        let slots = 15 + SERIES + 2 * USAGE_SAMPLES.len();
        assert_eq!(expected.len(), slots * Theme::ALL.len() * DEPTHS.len());
        assert_eq!(actual.len(), expected.len());
        for (actual, expected) in actual.iter().zip(expected) {
            assert_eq!(actual, expected);
        }
    }

    #[test]
    fn the_screen_behind_a_window_fades_toward_the_ground() {
        let p = Theme::Standard.palette(ColorDepth::True);
        let ground = p.color(p.bg);

        assert_eq!(p.behind(ground), ground);
        assert_eq!(
            p.behind(Color::Rgb(0xd5, 0xd9, 0xe0)),
            Color::Rgb(75, 78, 83)
        );
        // Colors the terminal picks have no value to blend.
        let dark = Theme::Dark.palette(ColorDepth::True);
        assert_eq!(dark.behind(Color::Green), Color::DarkGray);
    }

    #[test]
    fn a_line_and_the_selection_still_show_in_16_colors() {
        let p = Theme::Standard.palette(ColorDepth::Ansi16);
        for ink in [p.border, p.track, p.sel_bg] {
            assert_ne!(p.color(ink), Color::Black, "{ink:?}");
        }
    }

    #[test]
    fn colors_reduce_to_the_256_and_16_color_sets() {
        // A gray lands on the gray ramp, a hue on the cube, red on basic red.
        assert_eq!(gray(0xcc).at(ColorDepth::Ansi256), Color::Indexed(252));
        assert_eq!(Rgb(255, 0, 0).at(ColorDepth::Ansi256), Color::Indexed(196));
        assert_eq!(Rgb(0, 0, 0).at(ColorDepth::Ansi256), Color::Indexed(16));
        assert_eq!(Rgb(0xdc, 0x4c, 0x4c).at(ColorDepth::Ansi16), Color::Red);
        assert_eq!(gray(0x30).at(ColorDepth::Ansi16), Color::Black);
        assert_eq!(gray(0xee).at(ColorDepth::Ansi16), Color::Gray);
    }

    #[test]
    fn usage_colors_reduce_to_the_256_and_16_color_sets() {
        for depth in [ColorDepth::Ansi256, ColorDepth::Ansi16] {
            let p = Theme::Standard.palette(depth);
            let calm = p.color(p.usage_ink(10.0));
            let alarm = p.color(p.usage_ink(110.0));
            assert_ne!(calm, alarm);
            assert!(!matches!(calm, Color::Rgb(..)));
        }
    }

    #[test]
    fn no_series_color_disappears_on_the_selected_row() {
        for theme in Theme::ALL.into_iter().filter(|t| *t != Theme::Mono) {
            for depth in [ColorDepth::True, ColorDepth::Ansi256, ColorDepth::Ansi16] {
                let p = theme.palette(depth);
                for ink in p.series {
                    assert_ne!(p.color(ink), p.color(p.sel_bg), "{theme:?} {depth:?}");
                }
            }
        }
    }

    #[test]
    fn mono_sets_no_color() {
        let p = Theme::Mono.palette(ColorDepth::True);
        assert!(p.mono);
        for i in [p.fg, p.hi, p.border, p.live, p.warn, p.error, p.bg] {
            assert_eq!(p.color(i), Color::Reset);
        }
    }

    #[test]
    fn text_and_shape_roles_hold_up_after_reduction_to_256_colors() {
        let p = Theme::Standard.palette(ColorDepth::Ansi256);
        let back = |ink: Ink| match p.color(ink) {
            Color::Indexed(i) => indexed_rgb(i),
            other => panic!("expected an indexed color, got {other:?}"),
        };
        let bg = back(p.bg);
        for ink in [p.fg, p.inactive, p.hi, p.warn, p.error, p.live] {
            assert!(contrast(back(ink), bg) >= TEXT_CONTRAST, "{ink:?}");
        }
        for ink in p.series {
            assert!(contrast(back(ink), bg) >= NON_TEXT_CONTRAST, "{ink:?}");
        }
    }

    #[test]
    fn the_contrast_theme_keeps_the_enhanced_contrast_in_256_colors() {
        // Arrange
        let p = Theme::Contrast.palette(ColorDepth::Ansi256);
        let back = |ink: Ink| match p.color(ink) {
            Color::Indexed(i) => indexed_rgb(i),
            other => panic!("expected an indexed color, got {other:?}"),
        };

        let mut pairs = vec![(p.sel_fg, p.sel_bg), (p.on_hi, p.hi)];
        for ground in [p.bg, p.surface, p.panel, p.sel_bg] {
            let roles = [p.fg, p.title, p.inactive, p.hi, p.warn, p.error, p.live];
            pairs.extend(roles.map(|ink| (ink, ground)));
            pairs.extend(USAGE_SAMPLES.map(|pct| (p.usage_text_ink(pct), ground)));
        }

        // Act
        let misses: Vec<String> = pairs
            .into_iter()
            .filter(|(ink, ground)| !meets(Level::Aaa, back(*ink), back(*ground)))
            .map(|(ink, ground)| format!("{ink:?} on {ground:?}"))
            .collect();

        // Assert
        assert_eq!(misses, Vec::<String>::new());
    }

    /// The xterm value of a 256 color index of 16 or more.
    fn indexed_rgb(i: u8) -> Rgb {
        if i >= 232 {
            return gray(8 + 10 * (i - 232));
        }
        let level = |n: u8| if n == 0 { 0 } else { 55 + 40 * n };
        let n = i - 16;
        Rgb(level(n / 36), level(n / 6 % 6), level(n % 6))
    }

    #[test]
    fn the_spectrum_stays_distinct_in_reduced_depths() {
        for depth in [ColorDepth::Ansi256, ColorDepth::Ansi16] {
            let p = Theme::Spectrum.palette(depth);
            let calm = p.color(p.usage_ink(0.0));
            let alarm = p.color(p.usage_ink(100.0));
            assert_ne!(calm, alarm);
            assert!(!matches!(calm, Color::Rgb(..)));
        }
    }

    #[test]
    fn the_mono_usage_has_no_color() {
        let mono = Theme::Mono.palette(ColorDepth::True);
        assert_eq!(mono.color(mono.usage_ink(95.0)), Color::Reset);
    }
}
