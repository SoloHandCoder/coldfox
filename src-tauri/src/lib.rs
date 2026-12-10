mod privacy;
mod tabs;
mod db;
mod omnibox;
mod windows;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            windows::open_window(app.handle(), false)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running Coldfox");
}
