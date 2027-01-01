// SPDX-FileCopyrightText: 2026 Igor Santos
// SPDX-License-Identifier: Apache-2.0

//! Keeps a paste that is too large for a text field in a private file.

use std::fs::{self, DirBuilder, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

const PASTE_PREFIX: &str = "paste-";
const PASTE_FILE_MODE: u32 = 0o600;
const PASTE_DIR_MODE: u32 = 0o700;
/// Keeps git from listing, adding or snapshotting the pastes.
const IGNORE_FILE: &str = ".gitignore";
const IGNORE_ALL: &str = "*\n";
/// How long a saved paste stays before the next save removes it.
const KEEP_PASTES: Duration = Duration::from_hours(7 * 24);
static PASTE_COUNT: AtomicU64 = AtomicU64::new(0);

fn refuse_link(path: &Path) -> io::Result<()> {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!("{} is a symbolic link", path.display()),
        )),
        _ => Ok(()),
    }
}

fn not_a_subfolder(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("{} is not a plain subfolder", path.display()),
    )
}

/// Removes saved pastes older than [`KEEP_PASTES`]. A failure leaves the file.
fn prune(folder: &Path) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };
    for entry in entries.filter_map(Result::ok) {
        let old = entry
            .metadata()
            .and_then(|meta| meta.modified())
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok())
            .is_some_and(|age| age > KEEP_PASTES);
        if old
            && entry
                .file_name()
                .to_string_lossy()
                .starts_with(PASTE_PREFIX)
        {
            let _ = fs::remove_file(entry.path());
        }
    }
}

/// Writes `text` to a new file in `subfolder` of `folder` and returns its path
/// relative to `folder`. The subfolder is private, ignores its own contents in
/// git and loses pastes older than a week. A symbolic link in `subfolder` is
/// refused.
///
/// # Errors
/// Returns the I/O error when the folder or the file cannot be made, and
/// [`io::ErrorKind::InvalidInput`] when `subfolder` is empty or has a part that
/// is not a plain name, such as `..`.
pub fn save(folder: &Path, subfolder: &Path, text: &str) -> io::Result<PathBuf> {
    let mut pastes = folder.to_path_buf();
    for part in subfolder.components() {
        let Component::Normal(name) = part else {
            return Err(not_a_subfolder(subfolder));
        };
        pastes.push(name);
        refuse_link(&pastes)?;
    }
    if pastes == folder {
        return Err(not_a_subfolder(subfolder));
    }
    DirBuilder::new()
        .recursive(true)
        .mode(PASTE_DIR_MODE)
        .create(&pastes)?;
    let ignore = pastes.join(IGNORE_FILE);
    if !ignore.exists() {
        fs::write(&ignore, IGNORE_ALL)?;
    }
    prune(&pastes);
    let millis = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.as_millis());
    let count = PASTE_COUNT.fetch_add(1, Ordering::Relaxed);
    let name = format!("{PASTE_PREFIX}{millis}-{count}.txt");
    let full = pastes.join(&name);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(PASTE_FILE_MODE)
        .open(&full)?;
    if let Err(error) = file.write_all(text.as_bytes()) {
        let _ = fs::remove_file(&full);
        return Err(error);
    }
    Ok(subfolder.join(name))
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = ".tool/pastes";

    #[test]
    fn a_saved_paste_is_a_private_file_under_the_folder_and_each_gets_its_own() {
        // Arrange
        let dir = tempfile::tempdir().unwrap();

        // Act
        let first = save(dir.path(), Path::new(FOLDER), "alpha").unwrap();
        let second = save(dir.path(), Path::new(FOLDER), "beta").unwrap();

        // Assert
        assert_ne!(first, second);
        assert!(first.starts_with(FOLDER));
        assert_eq!(
            fs::read_to_string(dir.path().join(&first)).unwrap(),
            "alpha"
        );
        assert_eq!(
            fs::read_to_string(dir.path().join(&second)).unwrap(),
            "beta"
        );
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            fs::metadata(dir.path().join(&first))
                .unwrap()
                .permissions()
                .mode()
                & 0o777
        };
        assert_eq!(mode, PASTE_FILE_MODE);
    }

    #[test]
    fn the_paste_folder_is_private_and_ignores_everything_in_it() {
        // Arrange
        let dir = tempfile::tempdir().unwrap();

        // Act
        let relative = save(dir.path(), Path::new(FOLDER), "secret").unwrap();

        // Assert
        let folder = dir.path().join(&relative);
        let folder = folder.parent().unwrap();
        let mode = {
            use std::os::unix::fs::PermissionsExt;
            fs::metadata(folder).unwrap().permissions().mode() & 0o777
        };
        assert_eq!(mode, PASTE_DIR_MODE);
        assert_eq!(
            fs::read_to_string(folder.join(".gitignore")).unwrap(),
            "*\n"
        );
    }

    #[test]
    fn a_symlinked_paste_folder_is_refused() {
        // Arrange
        let dir = tempfile::tempdir().unwrap();
        let elsewhere = tempfile::tempdir().unwrap();
        std::os::unix::fs::symlink(elsewhere.path(), dir.path().join(".tool")).unwrap();

        // Act
        let saved = save(dir.path(), Path::new(FOLDER), "text");

        // Assert
        assert!(saved.is_err());
        assert_eq!(fs::read_dir(elsewhere.path()).unwrap().count(), 0);
    }

    #[test]
    fn saving_removes_pastes_older_than_the_keep_time_and_keeps_newer_ones() {
        // Arrange
        let dir = tempfile::tempdir().unwrap();
        let old = save(dir.path(), Path::new(FOLDER), "old").unwrap();
        let recent = save(dir.path(), Path::new(FOLDER), "recent").unwrap();
        let aged = SystemTime::now() - KEEP_PASTES - Duration::from_secs(60);
        fs::File::options()
            .write(true)
            .open(dir.path().join(&old))
            .unwrap()
            .set_modified(aged)
            .unwrap();

        // Act
        let newest = save(dir.path(), Path::new(FOLDER), "newest").unwrap();

        // Assert
        assert!(!dir.path().join(&old).exists());
        assert!(dir.path().join(&recent).exists());
        assert!(dir.path().join(&newest).exists());
    }

    #[test]
    fn saving_into_a_missing_folder_is_an_error() {
        // Arrange
        let dir = tempfile::tempdir().unwrap();
        let blocked = dir.path().join("file");
        fs::write(&blocked, "x").unwrap();

        // Act
        let saved = save(&blocked, Path::new(FOLDER), "text");

        // Assert
        assert!(saved.is_err());
    }

    #[test]
    fn a_subfolder_that_leaves_the_folder_or_names_none_is_refused() {
        // Arrange
        let dir = tempfile::tempdir().unwrap();

        for subfolder in ["../out", "a/../../out", "/tmp/out", ""] {
            // Act
            let error = save(dir.path(), Path::new(subfolder), "x").unwrap_err();

            // Assert
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput, "{subfolder}");
        }
    }
}
