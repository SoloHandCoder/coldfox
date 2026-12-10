//! Mirrors the tab registry onto real WebView2 child webviews.

use crate::privacy;
use crate::state::AppState;
use crate::tabs::registry::{TabState, TabTarget};
use serde::Serialize;
use tauri::{AppHandle, Emitter, EventTarget, LogicalPosition, LogicalSize, Manager, WebviewBuilder, WebviewUrl};

pub const BROWSER_ARGS: &str = "--disable-features=msSmartScreenProtection";

pub fn tab_label(id: &str) -> String {
    format!("tab-{id}")
}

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

/// Creates the WebView2 for a tab that shows a web page.
fn spawn(app: &AppHandle, window: &str, id: &str, url: &str) -> tauri::Result<()> {
    let state = app.state::<AppState>();
    let private = state.reg().is_private(window);
    let Some(win) = app.get_window(window) else { return Ok(()) };
    let parsed = url.parse().unwrap_or_else(|_| "about:blank".parse().unwrap());
    let data_dir = if private {
        privacy::private_data_dir(&state.data_root, window)
    } else {
        state.data_root.join("profile")
    };
    let opener_app = app.clone();
    let opener_id = id.to_string();
    let builder = WebviewBuilder::new(tab_label(id), WebviewUrl::External(parsed))
        .data_directory(data_dir)
        .incognito(private)
        .additional_browser_args(BROWSER_ARGS)
        .general_autofill_enabled(false)
        .on_new_window(move |url, _features| {
            // Links that want a new window open as a new tab next to this one.
            open_tab_after(&opener_app, &opener_id, url.to_string());
            tauri::webview::NewWindowResponse::Deny
        });
    let b = state.bounds(window).unwrap_or(crate::state::Bounds { x: 0.0, y: 80.0, w: 800.0, h: 600.0 });
    let webview = win.add_child(builder, LogicalPosition::new(b.x, b.y), LogicalSize::new(b.w, b.h))?;
    let tracking = state.db.settings().map(|s| s.tracking_prevention).unwrap_or_default();
    privacy::harden(&webview, tracking);
    crate::tabs::events::attach(app, &webview, id);
    Ok(())
}

fn open_tab_after(app: &AppHandle, opener: &str, url: String) {
    let app2 = app.clone();
    let opener = opener.to_string();
    // Off the WebView2 callback (main) thread: creating a webview there deadlocks.
    std::thread::spawn(move || {
        let state = app2.state::<AppState>();
        let window = state.reg().get(&opener).map(|t| t.window.clone());
        if let Some(window) = window {
            let _ = state.reg().create_tab(&window, TabTarget::Url(url), Some(&opener), true);
            layout(&app2, &window);
        }
    });
}

/// Shows the active tab's webview in the content area and hides the rest.
/// Creates the active tab's webview on first show (lazy loading).
pub fn layout(app: &AppHandle, window: &str) {
    let state = app.state::<AppState>();
    let (tabs, active) = {
        let reg = state.reg();
        (reg.tabs(window), reg.active(window))
    };
    let needs_spawn = tabs.iter().any(|t| {
        active.as_deref() == Some(t.id.as_str()) && t.internal.is_none() && app.get_webview(&tab_label(&t.id)).is_none()
    });
    if needs_spawn && crate::state::on_main_thread() {
        let (app, window) = (app.clone(), window.to_string());
        std::thread::spawn(move || layout(&app, &window));
        return;
    }
    let bounds = state.bounds(window);
    let overlay = state.overlay(window);
    for tab in &tabs {
        let is_active = active.as_deref() == Some(tab.id.as_str());
        let existing = app.get_webview(&tab_label(&tab.id));
        if !is_active || tab.internal.is_some() {
            if let Some(w) = existing {
                let _ = w.hide();
            }
            continue;
        }
        let webview = match existing {
            Some(w) => Some(w),
            None => {
                let _ = spawn(app, window, &tab.id, &tab.url);
                app.get_webview(&tab_label(&tab.id))
            }
        };
        if let Some(w) = webview {
            if let Some(b) = bounds {
                let _ = w.set_position(LogicalPosition::new(b.x, b.y));
                let _ = w.set_size(LogicalSize::new(b.w.max(1.0), b.h.max(1.0)));
            }
            if overlay {
                let _ = w.hide();
            } else {
                let _ = w.show();
            }
        }
    }
    emit_tabs(app, window);
}

/// Closes a tab's webview if it exists.
pub fn destroy(app: &AppHandle, id: &str) {
    if let Some(w) = app.get_webview(&tab_label(id)) {
        let _ = w.close();
    }
}
