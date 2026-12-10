//! Mirrors the tab registry onto tab pages (see `native.rs`) and keeps the
//! window's UI informed.

use crate::state::AppState;
use crate::tabs::native;
use crate::tabs::registry::TabState;
use serde::Serialize;
use tauri::{AppHandle, Emitter, EventTarget, Manager};

pub fn ui_label(window: &str) -> String {
    format!("ui-{window}")
}

#[derive(Serialize, Clone)]
struct TabsChanged {
    tabs: Vec<TabState>,
    active: Option<String>,
    private: bool,
}

/// Sends the window's current tab list to its UI webview.
pub fn emit_tabs(app: &AppHandle, window: &str) {
    let state = app.state::<AppState>();
    let payload = {
        let reg = state.reg();
        TabsChanged { tabs: reg.tabs(window), active: reg.active(window), private: reg.is_private(window) }
    };
    let _ = app.emit_to(EventTarget::webview(ui_label(window)), "tabs:changed", payload);
    crate::session::schedule_save(app);
}

/// Applies `f` to a tab and notifies its window's UI.
pub fn update_tab(app: &AppHandle, id: &str, f: impl FnOnce(&mut TabState)) {
    let state = app.state::<AppState>();
    let window = {
        let mut reg = state.reg();
        reg.update(id, f);
        reg.get(id).map(|t| t.window.clone())
    };
    if let Some(w) = window {
        emit_tabs(app, &w);
    }
}

/// Shows the active tab's page in the content area and hides the rest,
/// creating the active page on first show (lazy loading). Always runs on the
/// main thread, where the WebView2 objects live.
pub fn layout(app: &AppHandle, window: &str) {
    if !crate::state::on_main_thread() {
        let (a, w) = (app.clone(), window.to_string());
        let _ = app.run_on_main_thread(move || layout(&a, &w));
        return;
    }
    let state = app.state::<AppState>();
    let (tabs, active) = {
        let reg = state.reg();
        (reg.tabs(window), reg.active(window))
    };
    let scale = app.get_window(window).and_then(|w| w.scale_factor().ok()).unwrap_or(1.0);
    let rect = state.bounds(window).map(|b| (b.x, b.y, b.w.max(1.0), b.h.max(1.0), scale));
    let overlay = state.overlay(window);
    let parent = app.get_window(window).and_then(|w| w.hwnd().ok()).map(|h| h.0 as isize);
    // Hide first, then show: switching tabs never shows two pages at once.
    for tab in &tabs {
        let is_active = active.as_deref() == Some(tab.id.as_str());
        if !is_active || tab.internal.is_some() {
            native::place(&tab.id, parent, None, false);
        }
    }
    if let Some(tab) = tabs.iter().find(|t| active.as_deref() == Some(t.id.as_str()) && t.internal.is_none()) {
        if !native::exists(&tab.id) {
            native::create(app, window, &tab.id, &tab.url, None);
        }
        native::place(&tab.id, parent, rect, !overlay);
    }
    emit_tabs(app, window);
}
