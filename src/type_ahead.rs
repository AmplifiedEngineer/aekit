// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Keeps keys meant for something else from answering a question that just
//! appeared.

use std::time::{Duration, Instant};

/// Ignores keys until none has arrived for a while. Ask it before a key may
/// approve or delete something.
#[derive(Debug, Clone, Copy)]
pub struct TypeAhead {
    grace: Duration,
    armed_at: Instant,
}

impl TypeAhead {
    /// The wait that separates typing from an answer.
    pub const GRACE: Duration = Duration::from_millis(600);

    /// A guard for a question that appears at `now`.
    #[must_use]
    pub fn new(grace: Duration, now: Instant) -> Self {
        Self {
            grace,
            armed_at: now + grace,
        }
    }

    /// Starts over, for the next question.
    pub fn reset(&mut self, now: Instant) {
        self.armed_at = now + self.grace;
    }

    /// Whether a key at `now` is an answer. One that is not starts the wait
    /// again, so a user who keeps typing never answers.
    pub fn accepts(&mut self, now: Instant) -> bool {
        let accepted = now >= self.armed_at;
        if !accepted {
            self.reset(now);
        }
        accepted
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_counts_only_after_a_quiet_time_and_early_keys_extend_it() {
        // Arrange
        let start = Instant::now();
        let at = |ms| start + Duration::from_millis(ms);
        let mut guard = TypeAhead::new(Duration::from_millis(600), start);

        // Act / Assert
        assert!(!guard.accepts(at(500)));
        assert!(!guard.accepts(at(1_000)));
        assert!(guard.accepts(at(1_600)));
        assert!(guard.accepts(at(1_601)));
        guard.reset(at(1_700));
        assert!(!guard.accepts(at(1_800)));
    }
}
