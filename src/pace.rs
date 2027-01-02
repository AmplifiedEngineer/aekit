// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Whether a limit is used up faster than its time passes.

use std::time::Duration;

/// How far use and time may differ and still count as on pace, in basis points.
const TOLERANCE: f64 = 500.0;
const BASIS_POINTS: f64 = 10_000.0;
/// The share of a window that must have passed before a forecast is worth giving.
const MIN_ELAPSED: f64 = 0.05;

/// How the used share of a limit compares with the share of time gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pace {
    /// More is used than the time gone explains.
    Ahead,
    /// Within five points of it.
    OnPace,
    /// Less is used.
    Under,
}

impl Pace {
    /// Compares two fractions from 0 to 1.
    #[must_use]
    pub fn of(used: f64, elapsed: f64) -> Self {
        let gap = ((used - elapsed) * BASIS_POINTS).round();
        if gap > TOLERANCE {
            Self::Ahead
        } else if gap < -TOLERANCE {
            Self::Under
        } else {
            Self::OnPace
        }
    }

    /// The pace in words.
    #[must_use]
    pub const fn text(self) -> &'static str {
        match self {
            Self::Ahead => "ahead",
            Self::OnPace => "on pace",
            Self::Under => "under",
        }
    }
}

/// Where the use of a limit is heading, if it goes on as it did.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Forecast {
    /// The share used at the reset, as a fraction that may pass 1.
    pub at_reset: f64,
    /// When the limit runs out, if that is before its reset.
    pub full_in: Option<Duration>,
}

impl Forecast {
    /// The forecast for a window of `length` that resets in `left`, of which
    /// the fraction `used` is gone. `None` until a twentieth of it has passed.
    #[must_use]
    pub fn of(used: f64, length: Duration, left: Duration) -> Option<Self> {
        let elapsed = length.saturating_sub(left).as_secs_f64();
        if length.is_zero() || elapsed < length.as_secs_f64() * MIN_ELAPSED {
            return None;
        }
        let at_reset = used * length.as_secs_f64() / elapsed;
        let full_in = (used < 1.0 && at_reset > 1.0)
            .then(|| Duration::from_secs(((1.0 - used) * elapsed / used).round() as u64));
        Some(Self { at_reset, full_in })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn use_is_compared_with_the_time_gone() {
        for (used, elapsed, want) in [
            (0.60, 0.50, Pace::Ahead),
            (0.54, 0.50, Pace::OnPace),
            (0.46, 0.50, Pace::OnPace),
            (0.40, 0.50, Pace::Under),
            (1.0, 1.0, Pace::OnPace),
            (0.65, 0.60, Pace::OnPace),
        ] {
            // Act
            let pace = Pace::of(used, elapsed);

            // Assert
            assert_eq!(pace, want, "{used} of {elapsed}");
        }
    }

    const HOUR: u64 = 3_600;

    fn forecast(used: f64, hours_left: u64) -> Option<Forecast> {
        Forecast::of(
            used,
            Duration::from_secs(5 * HOUR),
            Duration::from_secs(hours_left * HOUR),
        )
    }

    #[test]
    fn a_forecast_carries_the_use_so_far_to_the_reset() {
        // Act
        let calm = forecast(0.39, 2).unwrap();
        let fast = forecast(0.75, 2).unwrap();

        // Assert
        assert!((calm.at_reset - 0.65).abs() < 1e-9, "{calm:?}");
        assert_eq!(calm.full_in, None);
        assert!((fast.at_reset - 1.25).abs() < 1e-9, "{fast:?}");
        assert_eq!(fast.full_in, Some(Duration::from_secs(HOUR)));
    }

    #[test]
    fn a_window_that_just_opened_or_has_no_length_has_no_forecast() {
        assert_eq!(forecast(0.05, 5), None);
        assert_eq!(Forecast::of(0.5, Duration::ZERO, Duration::ZERO), None);
    }

    #[test]
    fn an_unused_or_a_full_window_does_not_say_when_it_fills() {
        for used in [0.0, 1.0, 1.2] {
            assert_eq!(forecast(used, 2).unwrap().full_in, None, "{used}");
        }
    }
}
