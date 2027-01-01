// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! The panic hook belongs to the whole process, so its test runs alone in one.

#![cfg(feature = "crossterm")]

use std::panic::{catch_unwind, set_hook, take_hook};
use std::sync::{Arc, Mutex};

use aekit::tui::terminal::install_panic_hook;

#[test]
fn the_terminal_is_restored_before_the_previous_hook_prints() {
    // Arrange
    let log = Arc::new(Mutex::new(Vec::new()));
    let original = take_hook();
    let previous = Arc::clone(&log);
    set_hook(Box::new(move |_| {
        previous.lock().unwrap().push("previous hook")
    }));
    let restore = Arc::clone(&log);
    install_panic_hook(move || restore.lock().unwrap().push("restored"));

    // Act
    let outcome = catch_unwind(|| panic!("ui crashed"));
    set_hook(original);

    // Assert
    assert!(outcome.is_err());
    assert_eq!(*log.lock().unwrap(), ["restored", "previous hook"]);
}
