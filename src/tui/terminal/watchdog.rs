// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Ends a UI whose terminal is gone.

use std::panic::resume_unwind;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread;
use std::time::{Duration, Instant};

/// How often a UI that runs is checked for a stop request.
const CHECK: Duration = Duration::from_millis(50);

/// How [`run_until`] ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ended<T> {
    /// The UI returned this.
    Finished(T),
    /// The UI did not end in time after the stop request. Its thread is left
    /// behind, so the caller should restore the terminal and exit the process.
    Unresponsive,
}

/// Runs `ui` on its own thread and waits for it, at most `grace` after a stop
/// request. The request is a message on `stop`, such as one a handler of
/// `SIGHUP` or `SIGTERM` sends; `ui` has to notice the same request itself.
///
/// crossterm 0.29 loops forever inside a read when the terminal has closed, and
/// nothing can stop that thread from outside. Without this limit the process
/// stays alive at full CPU use. A panic of `ui` goes on in the caller.
pub fn run_until<T: Send + 'static>(
    ui: impl FnOnce() -> T + Send + 'static,
    stop: &Receiver<()>,
    grace: Duration,
) -> Ended<T> {
    let (done, finished) = mpsc::channel::<()>();
    let running = thread::spawn(move || {
        // Dropped on return and on a panic alike, which ends the wait below.
        let _done = done;
        ui()
    });
    let mut deadline = None;
    loop {
        match finished.recv_timeout(CHECK.min(grace.max(Duration::from_millis(1)))) {
            Err(RecvTimeoutError::Timeout) => {}
            Ok(()) | Err(RecvTimeoutError::Disconnected) => {
                return match running.join() {
                    Ok(value) => Ended::Finished(value),
                    Err(panic) => resume_unwind(panic),
                };
            }
        }
        if deadline.is_none() && stop.try_recv().is_ok() {
            deadline = Some(Instant::now() + grace);
        }
        if deadline.is_some_and(|at| Instant::now() >= at) {
            return Ended::Unresponsive;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::panic::catch_unwind;

    use super::*;

    const LONG: Duration = Duration::from_secs(60);

    #[test]
    fn a_ui_that_ends_gives_its_value_and_a_dropped_stop_changes_nothing() {
        // Arrange
        let (sender, stop) = mpsc::channel();
        drop(sender);

        // Act / Assert
        assert_eq!(run_until(|| 7, &stop, LONG), Ended::Finished(7));
    }

    #[test]
    fn a_ui_that_never_returns_is_given_up_after_a_stop_request() {
        // Arrange
        let (request, stop) = mpsc::channel();
        let (release, stuck) = mpsc::channel::<()>();
        request.send(()).unwrap();

        // Act
        let ended = run_until(move || stuck.recv().is_ok(), &stop, Duration::ZERO);

        // Assert
        assert_eq!(ended, Ended::Unresponsive);
        drop(release);
    }

    #[test]
    fn a_ui_that_notices_the_request_in_time_still_finishes() {
        // Arrange
        let (request, stop) = mpsc::channel();
        let (release, asked) = mpsc::channel::<()>();
        request.send(()).unwrap();
        release.send(()).unwrap();

        // Act
        let ended = run_until(move || asked.recv().is_ok(), &stop, LONG);

        // Assert
        assert_eq!(ended, Ended::Finished(true));
    }

    #[test]
    fn a_panic_of_the_ui_reaches_the_caller() {
        // Act
        let outcome = catch_unwind(|| {
            let (_request, stop) = mpsc::channel();
            run_until(|| panic!("ui crashed"), &stop, LONG)
        });

        // Assert
        assert!(outcome.is_err());
    }
}
