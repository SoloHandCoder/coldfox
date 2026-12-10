use crate::db::SessionWindow;
use crate::privacy;
use crate::state::AppState;
use crate::tabs::commands::home_target;
use crate::tabs::native;
use crate::tabs::registry::{InternalPage, TabTarget};
use crate::tabs::webviews::{layout, ui_label};
use std::sync::atomic::{AtomicU32, Ordering};
use tauri::{AppHandle, LogicalPosition, LogicalSize, Manager, WebviewBuilder, WebviewUrl, WindowBuilder, WindowEvent};

static NEXT_WINDOW: AtomicU32 = AtomicU32::new(1);

/// Opens a Coldfox window: a frameless window holding the UI webview, with
/// either the restored tabs of `session` or one home tab.
pub fn open_window(app: &AppHandle, private: bool, session: Option<SessionWindow>) -> tauri::Result<String> {
    open_window_with(app, private, session, None)
}

/// A tab dragged out of a window becomes a new window at the drop point.
pub struct Adopt {
    pub tab: String,
    pub x: f64,
    pub y: f64,
}

pub fn open_window_with(app: &AppHandle, private: bool, session: Option<SessionWindow>, adopt: Option<Adopt>) -> tauri::Result<String> {
    let label = format!("w{}", NEXT_WINDOW.fetch_add(1, Ordering::SeqCst));
    let state = app.state::<AppState>();
    state.reg().add_window(&label, private);
    if private {
        state.set_private_dir(&label, privacy::new_private_dir(&state.data_root));
    }

    let window = WindowBuilder::new(app, &label)
        .title(if private { "Coldfox — Private" } else { "Coldfox" })
        .inner_size(1280.0, 800.0)
        .min_inner_size(640.0, 400.0)
        .decorations(false);
    let window = match &adopt {
        // Put the new tab strip under the pointer.
        Some(a) => window.position((a.x - 120.0).max(0.0), (a.y - 18.0).max(0.0)),
        None => window,
    }
    .build()?;
    let size = window.inner_size()?.to_logical::<f64>(window.scale_factor()?);
    let ui = WebviewBuilder::new(
        ui_label(&label),
        WebviewUrl::App(std::path::PathBuf::new()),
    )
    .auto_resize()
    // Otherwise WebView2's own file-drop handling swallows the tab strip's
    // HTML drag and drop on Windows.
    .disable_drag_drop_handler();
    // Debug builds only: lets tests drive the interface over the DevTools protocol.
    #[cfg(debug_assertions)]
    let ui = match std::env::var("COLDFOX_UI_DEBUG_PORT") {
        Ok(port) => ui.additional_browser_args(&format!("--remote-debugging-port={port}")),
        Err(_) => ui,
    };
    window.add_child(ui, LogicalPosition::new(0.0, 0.0), LogicalSize::new(size.width, size.height))?;

    let adopted = adopt.and_then(|a| state.reg().transfer_tab(&a.tab, &label, 0).ok());
    if let Some(outcome) = adopted {
        match outcome {
            crate::tabs::registry::TransferOutcome::SourceKeeps(from) => layout(app, &from),
            // Its last tab left (e.g. another tab closed during the drag).
            crate::tabs::registry::TransferOutcome::SourceEmpty(from) => {
                if let Some(w) = app.get_window(&from) {
                    let _ = w.close();
                }
            }
        }
    } else { match session.filter(|s| !s.tabs.is_empty()) {
        Some(s) => {
            for (i, url) in s.tabs.iter().enumerate() {
                let target = match InternalPage::from_url(url) {
                    Some(p) => TabTarget::Internal(p),
                    None => TabTarget::Url(url.clone()),
                };
                state.reg().create_tab(&label, target, None, i == s.active);
            }
        }
        None => {
            let home = state.db.settings().map(|s| s.homepage).unwrap_or_default();
            state.reg().create_tab(&label, home_target(&home), None, true);
        }
    } }

    let app2 = app.clone();
    let label2 = label.clone();
    window.on_window_event(move |event| match event {
        WindowEvent::Moved(_) => {
            let ids: Vec<String> = app2.state::<AppState>().reg().tabs(&label2).into_iter().map(|t| t.id).collect();
            native::notify_moved(&ids);
        }
        WindowEvent::Destroyed => {
            let state = app2.state::<AppState>();
            let last_normal = !private && state.reg().normal_window_count() == 1;
            for tab in state.reg().tabs(&label2) {
                native::close(&tab.id);
            }
            state.reg().remove_window(&label2);
            crate::downloads::forget_window(&label2);
            if let Some(dir) = state.forget_window(&label2) {
                native::release_env(&dir);
                privacy::remove_private_dir(dir);
            }
            // Closing the last normal window keeps its tabs for next start.
            if !last_normal {
                crate::session::schedule_save(&app2);
            }
        }
        _ => {}
    });
    layout(app, &label);
    Ok(label)
}
