// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The link from a background worker to the screen.
//!
//! It holds the newest value of each slot only. A terminal that stops reading
//! output blocks the screen thread for as long as it likes, and a queue would
//! grow by one snapshot per refresh all that time.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// The slot a value is kept in.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// Read progress. The receiver reads it before the view.
    Progress,
    /// The newest snapshot or error.
    View,
}

/// A value that names the slot it is kept in.
pub trait Slotted {
    /// The slot this value replaces the older value of.
    fn slot(&self) -> Slot;
}

#[derive(Debug)]
struct Slots<T> {
    progress: Option<T>,
    view: Option<T>,
}

impl<T> Slots<T> {
    fn slot_mut(&mut self, slot: Slot) -> &mut Option<T> {
        match slot {
            Slot::Progress => &mut self.progress,
            Slot::View => &mut self.view,
        }
    }
}

/// The sending end, held by the worker.
#[derive(Debug)]
pub struct Sender<T>(Arc<Mutex<Slots<T>>>);

/// The receiving end, held by the screen.
#[derive(Debug)]
pub struct Receiver<T>(Arc<Mutex<Slots<T>>>);

/// The receiver is gone, so nobody will read another value.
#[derive(Debug, PartialEq, Eq)]
pub struct Closed;

impl std::fmt::Display for Closed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("the mailbox receiver is gone")
    }
}

impl std::error::Error for Closed {}

/// Creates a connected sender and receiver.
pub fn mailbox<T: Slotted>() -> (Sender<T>, Receiver<T>) {
    let slots = Arc::new(Mutex::new(Slots {
        progress: None,
        view: None,
    }));
    (Sender(slots.clone()), Receiver(slots))
}

fn lock<T>(slots: &Mutex<Slots<T>>) -> MutexGuard<'_, Slots<T>> {
    slots.lock().unwrap_or_else(PoisonError::into_inner)
}

impl<T: Slotted> Sender<T> {
    /// Leaves `value` for the receiver, in place of an older one of its slot.
    ///
    /// # Errors
    /// [`Closed`] when the receiver was dropped.
    pub fn send(&self, value: T) -> Result<(), Closed> {
        // The receiver holds the only other reference.
        if Arc::strong_count(&self.0) == 1 {
            return Err(Closed);
        }
        let slot = value.slot();
        let mut slots = lock(&self.0);
        let old = slots.slot_mut(slot).replace(value);
        drop(slots);
        // Freed after the unlock, so a large value never holds up the screen.
        drop(old);
        Ok(())
    }
}

impl<T> Receiver<T> {
    /// The next unread value, progress first, or `None` when all was read.
    /// It also returns `None` once the sender is gone and nothing is left.
    pub fn try_recv(&self) -> Option<T> {
        let mut slots = lock(&self.0);
        slots.progress.take().or_else(|| slots.view.take())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, PartialEq, Eq)]
    enum Msg {
        Progress(u32),
        View(String),
    }

    impl Slotted for Msg {
        fn slot(&self) -> Slot {
            match self {
                Self::Progress(_) => Slot::Progress,
                Self::View(_) => Slot::View,
            }
        }
    }

    #[test]
    fn given_a_receiver_that_does_not_read_when_sending_many_then_only_the_newest_per_slot_remains()
    {
        // Arrange
        let (tx, rx) = mailbox();

        // Act
        for n in 0..100 {
            tx.send(Msg::Progress(n)).unwrap();
            tx.send(Msg::View(n.to_string())).unwrap();
        }

        // Assert
        assert_eq!(rx.try_recv(), Some(Msg::Progress(99)));
        assert_eq!(rx.try_recv(), Some(Msg::View("99".to_string())));
        assert_eq!(rx.try_recv(), None);
    }

    #[test]
    fn given_the_receiver_is_dropped_when_sending_then_it_fails_with_closed() {
        // Arrange
        let (tx, rx) = mailbox();
        drop(rx);

        // Act
        let result = tx.send(Msg::View("late".to_string()));

        // Assert
        assert_eq!(result, Err(Closed));
    }
}
