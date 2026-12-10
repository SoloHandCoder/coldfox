//! Updates from Coldfox's GitHub releases (signed; Tauri checks the
//! signature). The only time Coldfox goes online by itself; it can be turned
//! off in Settings and sends nothing but the request for latest.json.

use crate::state::AppState;
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;

#[derive(Serialize, Clone)]
pub struct UpdateInfo {
    version: String,
    notes: Option<String>,
}

async fn check(app: &AppHandle) -> Result<Option<UpdateInfo>, String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    Ok(update.map(|u| UpdateInfo { version: u.version, notes: u.body }))
}

/// Checks once, shortly after start, if the setting allows it.
pub fn check_in_background(app: &AppHandle) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_secs(10)).await;
        let allowed = app.state::<AppState>().db.settings().map(|s| s.check_for_updates).unwrap_or(false);
        if !allowed {
            return;
        }
        if let Ok(Some(info)) = check(&app).await {
            let _ = app.emit("update:available", info);
        }
    });
}

#[tauri::command]
pub async fn update_check(app: AppHandle) -> Result<Option<UpdateInfo>, String> {
    check(&app).await
}

/// Downloads, verifies and installs the update, then restarts Coldfox.
#[tauri::command]
pub async fn update_install(app: AppHandle) -> Result<(), String> {
    let update = app.updater().map_err(|e| e.to_string())?.check().await.map_err(|e| e.to_string())?;
    let Some(update) = update else { return Ok(()) };
    crate::session::save_now(&app);
    update.download_and_install(|_, _| {}, || {}).await.map_err(|e| e.to_string())?;
    app.restart();
}
