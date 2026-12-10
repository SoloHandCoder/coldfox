//! Links and files handed to Coldfox by Windows (default browser, "Open
//! with", a second launch). Coldfox runs as one process: a second launch
//! passes its arguments here and exits.

use crate::db::SessionWindow;
use crate::state::AppState;
use crate::tabs::registry::TabTarget;
use std::path::Path;
use tauri::{AppHandle, Manager};

/// Pages to open from a command line (skipping the program name and flags).
pub fn urls_from_args(args: &[String], cwd: &Path) -> Vec<String> {
    args.iter()
        .skip(1)
        .filter(|a| !a.starts_with('-'))
        .filter_map(|a| {
            let a = a.trim();
            if a.starts_with("https://") || a.starts_with("http://") {
                return url::Url::parse(a).ok().map(|u| u.to_string());
            }
            let p = Path::new(a);
            let p = if p.is_absolute() { p.to_path_buf() } else { cwd.join(p) };
            p.is_file().then(|| url::Url::from_file_path(&p).ok().map(|u| u.to_string())).flatten()
        })
        .collect()
}

/// Opens `urls` as new tabs in the most recent normal window (a new window
/// if there is none), and brings it to the front. With no URLs, opens a
/// new window, as other browsers do on a second launch.
pub fn open_urls(app: &AppHandle, urls: Vec<String>) {
    let app = app.clone();
    // Off the main thread: creating windows there deadlocks.
    std::thread::spawn(move || {
        let state = app.state::<AppState>();
        let window = {
            let reg = state.reg();
            let mut normal: Vec<String> = reg.window_labels().into_iter().filter(|w| !reg.is_private(w)).collect();
            normal.sort_by_key(|l| l.trim_start_matches('w').parse::<u64>().unwrap_or(0));
            normal.pop()
        };
        match (window, urls.is_empty()) {
            (Some(w), false) => {
                for u in &urls {
                    crate::tabs::commands::new_tab(&app, &w, TabTarget::Url(u.clone()), true);
                }
                if let Some(win) = app.get_window(&w) {
                    let _ = win.unminimize();
                    let _ = win.set_focus();
                }
            }
            (_, true) => {
                let _ = crate::windows::open_window(&app, false, None);
            }
            (None, false) => {
                let _ = crate::windows::open_window(&app, false, Some(SessionWindow { tabs: urls, active: 0 }));
            }
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_links_and_files() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("page.html"), "<p>hi").unwrap();
        let args: Vec<String> = ["coldfox.exe", "--flag", "https://example.com/a b", "page.html", "missing.html", "ftp://x"]
            .iter()
            .map(|s| s.to_string())
            .collect();
        let urls = urls_from_args(&args, dir.path());
        assert_eq!(urls.len(), 2);
        assert_eq!(urls[0], "https://example.com/a%20b");
        assert!(urls[1].starts_with("file:///") && urls[1].ends_with("/page.html"), "{}", urls[1]);
    }
}
