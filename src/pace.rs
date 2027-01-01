// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Whether a limit is used up faster than its time passes.

/// How far use and time may differ and still count as on pace, as a fraction.
const TOLERANCE: f64 = 0.05;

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
        let gap = used - elapsed;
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
        ] {
            // Act
            let pace = Pace::of(used, elapsed);

            // Assert
            assert_eq!(pace, want, "{used} of {elapsed}");
        }
    }
}
