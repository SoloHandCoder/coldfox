//! Privacy: throwaway data folders for private windows. (Page hardening
//! lives in tabs/native.rs.)

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::time::{Duration, Instant};

/// A fresh, never-reused data folder for one private window
/// (`<root>/private/<uuid>`), so two private windows, even from two Coldfox
/// processes, never share cookies.
pub fn new_private_dir(root: &Path) -> PathBuf {
    root.join("private").join(uuid::Uuid::new_v4().to_string())
}

/// Cutoff in ms (None = all time) → WebView2's (start, end) in seconds.
pub fn clear_time_range(since_ms: Option<i64>, now_ms: i64) -> (f64, f64) {
    (since_ms.unwrap_or(0) as f64 / 1000.0, now_ms as f64 / 1000.0)
}

/// Deletes every private-window data folder (leftovers from crashes).
/// Best effort: a folder that can't be removed doesn't stop the others.
/// Returns how many were removed.
pub fn cleanup_private_dirs(root: &Path) -> io::Result<usize> {
    let dir = root.join("private");
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e),
    };
    let mut removed = 0;
    for entry in entries.flatten() {
        let path = entry.path();
        let gone = if path.is_dir() { std::fs::remove_dir_all(&path) } else { std::fs::remove_file(&path) };
        if gone.is_ok() {
            removed += 1;
        }
    }
    Ok(removed)
}

static PENDING: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

fn try_remove(dir: &Path) -> bool {
    match std::fs::remove_dir_all(dir) {
        Ok(()) => true,
        Err(e) => e.kind() == io::ErrorKind::NotFound,
    }
}

/// Deletes one private window's data folder, retrying briefly because the
/// WebView2 browser process may still hold files for a moment after close.
/// `finish_pending` makes sure this completes even if Coldfox is exiting.
pub fn remove_private_dir(dir: PathBuf) {
    PENDING.lock().unwrap_or_else(|e| e.into_inner()).push(dir.clone());
    std::thread::spawn(move || {
        for _ in 0..40 {
            if try_remove(&dir) {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
        PENDING.lock().unwrap_or_else(|e| e.into_inner()).retain(|d| d != &dir);
    });
}

/// Called as Coldfox exits: waits (up to `limit`) for private folders that
/// are still being deleted, so closing the last window leaves nothing behind.
pub fn finish_pending(limit: Duration) {
    let deadline = Instant::now() + limit;
    loop {
        let dirs: Vec<PathBuf> = PENDING.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let left: Vec<_> = dirs.into_iter().filter(|d| !try_remove(d)).collect();
        if left.is_empty() || Instant::now() >= deadline {
            return;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cleanup_removes_leftovers() {
        let root = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(root.path().join("private/a")).unwrap();
        std::fs::write(root.path().join("private/a/x"), b"cookie").unwrap();
        std::fs::create_dir_all(root.path().join("private/b")).unwrap();
        assert_eq!(cleanup_private_dirs(root.path()).unwrap(), 2);
        assert_eq!(std::fs::read_dir(root.path().join("private")).unwrap().count(), 0);
    }

    #[test]
    fn cleanup_without_private_dir_is_ok() {
        let root = tempfile::tempdir().unwrap();
        assert_eq!(cleanup_private_dirs(root.path()).unwrap(), 0);
    }

    #[test]
    fn new_private_dirs_are_unique_and_under_private() {
        let a = new_private_dir(Path::new("C:/r"));
        let b = new_private_dir(Path::new("C:/r"));
        assert_ne!(a, b);
        assert_eq!(a.parent().unwrap(), Path::new("C:/r/private"));
    }

    #[test]
    fn clear_range_converts_to_seconds() {
        assert_eq!(clear_time_range(Some(5_000), 9_000), (5.0, 9.0));
        assert_eq!(clear_time_range(None, 9_000), (0.0, 9.0));
    }
}
