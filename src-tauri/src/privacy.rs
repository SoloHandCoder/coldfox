//! Privacy: WebView2 hardening and throwaway data folders for private windows.

use crate::db::Tracking;
use std::io;
use std::path::{Path, PathBuf};

/// `<root>/private/<window>`: the WebView2 data folder for one private window.
pub fn private_data_dir(root: &Path, window: &str) -> PathBuf {
    root.join("private").join(window)
}

/// Deletes every private-window data folder (leftovers from crashes).
/// Returns how many were removed.
pub fn cleanup_private_dirs(root: &Path) -> io::Result<usize> {
    let dir = root.join("private");
    let entries = match std::fs::read_dir(&dir) {
        Ok(e) => e,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(0),
        Err(e) => return Err(e),
    };
    let mut removed = 0;
    for entry in entries {
        let path = entry?.path();
        if path.is_dir() {
            std::fs::remove_dir_all(&path)?;
        } else {
            std::fs::remove_file(&path)?;
        }
        removed += 1;
    }
    Ok(removed)
}

/// Deletes one private window's data folder, retrying briefly because the
/// WebView2 browser process may still hold files for a moment after close.
pub fn remove_private_dir(dir: PathBuf) {
    std::thread::spawn(move || {
        for _ in 0..40 {
            match std::fs::remove_dir_all(&dir) {
                Ok(()) => return,
                Err(e) if e.kind() == io::ErrorKind::NotFound => return,
                Err(_) => std::thread::sleep(std::time::Duration::from_millis(250)),
            }
        }
    });
}

/// Applies Coldfox's privacy defaults to a live webview: no password
/// autosave, no form autofill, and the chosen tracking-prevention level.
pub fn harden(webview: &tauri::Webview, tracking: Tracking) {
    let _ = webview.with_webview(move |pw| unsafe {
        use webview2_com::Microsoft::Web::WebView2::Win32::*;
        use windows::core::Interface;
        let Ok(core) = pw.controller().CoreWebView2() else { return };
        if let Ok(settings) = core.Settings().and_then(|s| s.cast::<ICoreWebView2Settings4>()) {
            let _ = settings.SetIsPasswordAutosaveEnabled(false);
            let _ = settings.SetIsGeneralAutofillEnabled(false);
        }
        if let Ok(profile) = core
            .cast::<ICoreWebView2_13>()
            .and_then(|c| c.Profile())
            .and_then(|p| p.cast::<ICoreWebView2Profile3>())
        {
            let level = match tracking {
                Tracking::Basic => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BASIC,
                Tracking::Balanced => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_BALANCED,
                Tracking::Strict => COREWEBVIEW2_TRACKING_PREVENTION_LEVEL_STRICT,
            };
            let _ = profile.SetPreferredTrackingPreventionLevel(level);
        }
    });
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
    fn private_dir_is_under_root() {
        assert_eq!(private_data_dir(Path::new("C:/r"), "w3"), Path::new("C:/r/private/w3"));
    }
}
