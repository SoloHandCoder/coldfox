mod db;
mod history;
mod omnibox;
mod privacy;
mod session;
mod shortcuts;
mod state;
mod suggest;
mod tabs;
mod windows;

use tabs::commands::*;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            state::mark_main_thread();
            let data_root = app.path().app_local_data_dir()?;
            std::fs::create_dir_all(&data_root)?;
            // Leftovers from private windows that didn't close cleanly.
            let _ = privacy::cleanup_private_dirs(&data_root);
            let db = db::Db::open(&data_root.join("coldfox.db"))?;
            let settings = db.settings().unwrap_or_default();
            let saved = if settings.restore_session { db.load_session().unwrap_or_default() } else { vec![] };
            app.manage(state::AppState::new(db, data_root));

            let handle = app.handle();
            if saved.iter().all(|w| w.tabs.is_empty()) {
                windows::open_window(handle, false, None)?;
            } else {
                for w in saved.into_iter().filter(|w| !w.tabs.is_empty()) {
                    windows::open_window(handle, false, Some(w))?;
                }
            }
            session::enable();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            tab_create,
            tab_close,
            tab_activate,
            tab_move,
            tab_navigate,
            tab_back,
            tab_forward,
            tab_reload,
            tab_stop,
            tab_reopen_closed,
            tabs_list,
            set_content_bounds,
            set_overlay,
            window_new,
            open_internal,
            history_search,
            history_delete,
            history_clear,
            top_sites,
            omnibox_suggest,
            bookmark_toggle,
            bookmark_for_url,
            bookmarks_list,
            bookmark_remove,
            bookmark_rename,
            settings_get,
            settings_set,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Coldfox")
        .run(|_, event| {
            if let tauri::RunEvent::Exit = event {
                // Closing the last (private) window must still leave nothing behind.
                privacy::finish_pending(std::time::Duration::from_secs(5));
            }
        });
}
