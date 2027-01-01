// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Number and text formatting for terminal views.

/// `950`, `1.2K`, `3.4M`, `5.6B`.
pub fn compact(n: u64) -> String {
    const UNITS: [(u64, &str); 3] = [(1_000_000_000, "B"), (1_000_000, "M"), (1_000, "K")];
    for (size, suffix) in UNITS {
        if n >= size {
            return format!("{:.1}{suffix}", n as f64 / size as f64);
        }
    }
    n.to_string()
}

/// `+1.5K`, `-300`, or `0`.
pub fn signed_compact(n: f64) -> String {
    let abs = n.abs().round() as u64;
    match abs {
        0 => "0".to_string(),
        _ if n < 0.0 => format!("-{}", compact(abs)),
        _ => format!("+{}", compact(abs)),
    }
}

/// `+12`, `-3`, or `0`.
pub fn signed_count(n: f64) -> String {
    match n.round() as i64 {
        0 => "0".to_string(),
        c => format!("{c:+}"),
    }
}

/// `0%`, `12%`, `3.5%`: a share from 0 to 1.
pub fn percent(fraction: f64) -> String {
    let p = fraction * 100.0;
    if p == 0.0 {
        "0%".to_string()
    } else if p < 10.0 {
        format!("{p:.1}%")
    } else {
        format!("{p:.0}%")
    }
}

/// `507ms`, `1.2s`, `2m05s`, `1h03m`.
pub fn duration_ms(ms: f64) -> String {
    let ms = ms.max(0.0);
    if ms < 1_000.0 {
        return format!("{ms:.0}ms");
    }
    let secs = ms / 1_000.0;
    if secs < 60.0 {
        return format!("{secs:.1}s");
    }
    let total = secs.round() as u64;
    if total < 3_600 {
        format!("{}m{:02}s", total / 60, total % 60)
    } else {
        format!("{}h{:02}m", total / 3_600, total % 3_600 / 60)
    }
}

/// `+21.6%`, `-4.0%`, `+250%`. With no previous value there is no percent: a
/// current value that grew from nothing reads `new`, nothing against nothing `-`.
pub fn signed_percent(percent: Option<f64>, grew: bool) -> String {
    match percent {
        None if grew => "new".to_string(),
        None => "-".to_string(),
        Some(p) if p.abs() < 0.05 => "0%".to_string(),
        Some(p) if p.abs() >= 100.0 => format!("{p:+.0}%"),
        Some(p) => format!("{p:+.1}%"),
    }
}

pub use crate::text::fit;

const SECONDS_PER_MINUTE: u64 = 60;
const SECONDS_PER_HOUR: u64 = 60 * SECONDS_PER_MINUTE;
const SECONDS_PER_DAY: u64 = 24 * SECONDS_PER_HOUR;

/// How long ago something was, in the largest unit that fits, as `5m ago`.
pub fn age(elapsed: std::time::Duration) -> String {
    match elapsed.as_secs() {
        s if s >= SECONDS_PER_DAY => format!("{}d ago", s / SECONDS_PER_DAY),
        s if s >= SECONDS_PER_HOUR => format!("{}h ago", s / SECONDS_PER_HOUR),
        s if s >= SECONDS_PER_MINUTE => format!("{}m ago", s / SECONDS_PER_MINUTE),
        _ => "just now".to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn given_signed_changes_when_formatted_then_the_sign_shows_and_nothing_has_none() {
        // Arrange
        let compact_cases = [(1_500.0, "+1.5K"), (-300.0, "-300"), (0.2, "0")];
        let count_cases = [(12.0, "+12"), (-3.0, "-3"), (0.0, "0")];

        for (n, want) in compact_cases {
            // Act
            let text = signed_compact(n);

            // Assert
            assert_eq!(text, want, "{n}");
        }
        for (n, want) in count_cases {
            // Act
            let text = signed_count(n);

            // Assert
            assert_eq!(text, want, "{n}");
        }
    }

    #[test]
    fn given_a_percent_change_when_there_was_nothing_before_then_it_says_new() {
        // Arrange
        let cases = [
            (Some(21.64), true, "+21.6%"),
            (Some(-4.0), true, "-4.0%"),
            (Some(250.0), true, "+250%"),
            (Some(0.01), true, "0%"),
            (None, true, "new"),
            (None, false, "-"),
        ];

        for (percent, grew, want) in cases {
            // Act
            let text = signed_percent(percent, grew);

            // Assert
            assert_eq!(text, want, "{percent:?} {grew}");
        }
    }

    #[test]
    fn given_counts_when_compacted_then_units_have_one_decimal() {
        // Arrange
        let cases = [
            (950, "950"),
            (1_500, "1.5K"),
            (3_400_000, "3.4M"),
            (5_600_000_000, "5.6B"),
        ];

        for (n, want) in cases {
            // Act
            let text = compact(n);

            // Assert
            assert_eq!(text, want, "{n}");
        }
    }

    #[test]
    fn given_text_wider_than_the_width_when_fitted_then_a_cut_ends_with_a_tilde() {
        // Arrange
        let cases = [
            ("short", 10, "short"),
            ("abcdefgh", 5, "abcd~"),
            ("abc", 0, ""),
        ];

        for (text, width, want) in cases {
            // Act
            let fitted = fit(text, width);

            // Assert
            assert_eq!(fitted, want, "{text} {width}");
        }
    }

    #[test]
    fn given_shares_when_formatted_as_percent_then_they_read_at_a_glance() {
        // Arrange
        let cases = [(0.0, "0%"), (0.035, "3.5%"), (0.12, "12%"), (1.0, "100%")];

        for (fraction, want) in cases {
            // Act
            let text = percent(fraction);

            // Assert
            assert_eq!(text, want, "{fraction}");
        }
    }

    #[test]
    fn given_milliseconds_when_formatted_as_a_duration_then_the_unit_fits_the_size() {
        // Arrange
        let cases = [
            (507.0, "507ms"),
            (1_234.0, "1.2s"),
            (125_000.0, "2m05s"),
            (3_780_000.0, "1h03m"),
            (-4.0, "0ms"),
        ];

        for (ms, want) in cases {
            // Act
            let text = duration_ms(ms);

            // Assert
            assert_eq!(text, want, "{ms}");
        }
    }

    #[test]
    fn given_an_elapsed_time_when_formatted_then_the_largest_whole_unit_shows() {
        let cases = [
            (0, "just now"),
            (59, "just now"),
            (60, "1m ago"),
            (3_599, "59m ago"),
            (3_600, "1h ago"),
            (86_399, "23h ago"),
            (172_800, "2d ago"),
        ];
        for (seconds, want) in cases {
            // Act
            let text = age(std::time::Duration::from_secs(seconds));

            // Assert
            assert_eq!(text, want, "{seconds}");
        }
    }
}
