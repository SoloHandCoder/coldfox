use crate::db::Db;
use crate::tabs::registry::Registry;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, MutexGuard};

static MAIN_THREAD: std::sync::OnceLock<std::thread::ThreadId> = std::sync::OnceLock::new();

/// Records the UI (main) thread. Called once from setup.
pub fn mark_main_thread() {
    let _ = MAIN_THREAD.set(std::thread::current().id());
}

/// Tab pages (WebView2 objects) live on the main thread; creating Tauri
/// windows there from a command deadlocks. Callers check this.
pub fn on_main_thread() -> bool {
    MAIN_THREAD.get() == Some(&std::thread::current().id())
}

/// The content area of a window (below the toolbar), in logical pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Bounds {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
}

pub struct AppState {
    pub db: Db,
    pub data_root: PathBuf,
    reg: Mutex<Registry>,
    /// Content-area bounds per window, reported by the UI.
    bounds: Mutex<HashMap<String, Bounds>>,
    /// Windows whose UI currently covers the content area (menus, suggestions).
    overlay: Mutex<HashMap<String, bool>>,
    /// Data folder of each private window.
    private_dirs: Mutex<HashMap<String, PathBuf>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

impl AppState {
    pub fn new(db: Db, data_root: PathBuf) -> Self {
        AppState {
            db,
            data_root,
            reg: Mutex::default(),
            bounds: Mutex::default(),
            overlay: Mutex::default(),
            private_dirs: Mutex::default(),
        }
    }

    pub fn reg(&self) -> MutexGuard<'_, Registry> {
        lock(&self.reg)
    }

    pub fn bounds(&self, window: &str) -> Option<Bounds> {
        lock(&self.bounds).get(window).copied()
    }

    pub fn set_bounds(&self, window: &str, b: Bounds) {
        lock(&self.bounds).insert(window.to_string(), b);
    }

    pub fn overlay(&self, window: &str) -> bool {
        lock(&self.overlay).get(window).copied().unwrap_or(false)
    }

    pub fn set_overlay(&self, window: &str, on: bool) {
        lock(&self.overlay).insert(window.to_string(), on);
    }

    pub fn private_dir(&self, window: &str) -> Option<PathBuf> {
        lock(&self.private_dirs).get(window).cloned()
    }

    pub fn set_private_dir(&self, window: &str, dir: PathBuf) {
        lock(&self.private_dirs).insert(window.to_string(), dir);
    }

    /// Forgets a closed window; returns its private data folder, if any.
    pub fn forget_window(&self, window: &str) -> Option<PathBuf> {
        lock(&self.bounds).remove(window);
        lock(&self.overlay).remove(window);
        lock(&self.private_dirs).remove(window)
    }
}

/// Runs `f` on the main thread: now if already there, else queued.
pub fn on_main(app: &tauri::AppHandle, f: impl FnOnce() + Send + 'static) {
    if on_main_thread() {
        f();
    } else {
        let _ = app.run_on_main_thread(f);
    }
}
