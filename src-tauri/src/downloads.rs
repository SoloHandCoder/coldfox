//! Downloads: saved to the chosen folder, listed with progress. Downloads from
//! private windows keep their file (the user asked for it) but their list
//! entry lives in memory only and disappears with the window.

use std::path::{Path, PathBuf};

/// A file name safe to create on Windows (no folders, reserved characters
/// or device names); falls back to "download".
pub fn safe_file_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\', ':']).next().unwrap_or("");
    // Invisible formatting characters (e.g. right-to-left override) could make
    // "x\u{202e}fdp.exe" display as a PDF, so they are replaced too.
    let invisible = |c: char| {
        matches!(c, '\u{00AD}' | '\u{061C}' | '\u{200B}'..='\u{200F}' | '\u{202A}'..='\u{202E}' | '\u{2060}'..='\u{206F}' | '\u{FEFF}')
    };
    let cleaned: String = last
        .chars()
        .map(|c| if c.is_control() || invisible(c) || "<>\"|?*".contains(c) { '_' } else { c })
        .collect();
    let cleaned = cleaned.trim_start().trim_end_matches(['.', ' ']).to_string();
    if cleaned.is_empty() || cleaned.chars().all(|c| c == '.') {
        return "download".into();
    }
    let stem = cleaned.split('.').next().unwrap_or("").to_ascii_uppercase();
    let reserved = matches!(stem.as_str(), "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$")
        || ((stem.starts_with("COM") || stem.starts_with("LPT")) && stem.len() == 4 && stem.as_bytes()[3].is_ascii_digit());
    let name = if reserved { format!("_{cleaned}") } else { cleaned };
    shorten(&name, 200)
}

/// Cuts a file name to at most `max` bytes, keeping a short extension.
fn shorten(name: &str, max: usize) -> String {
    if name.len() <= max {
        return name.to_string();
    }
    let ext = match name.rfind('.') {
        Some(i) if i > 0 && name.len() - i <= 16 => &name[i..],
        _ => "",
    };
    let stem = &name[..name.len() - ext.len()];
    let mut cut = max - ext.len();
    while !stem.is_char_boundary(cut) {
        cut -= 1;
    }
    format!("{}{ext}", &stem[..cut])
}

/// `dir/name`, or `dir/name (1).ext`, `(2)`, … if that file already exists.
pub fn unique_path(dir: &Path, name: &str, exists: impl Fn(&Path) -> bool) -> PathBuf {
    let first = dir.join(name);
    if !exists(&first) {
        return first;
    }
    let (stem, ext) = match name.rfind('.') {
        Some(i) if i > 0 => (&name[..i], &name[i..]),
        _ => (name, ""),
    };
    (1..)
        .map(|n| dir.join(format!("{stem} ({n}){ext}")))
        .find(|p| !exists(p))
        .unwrap_or(first)
}

// ---------- runtime ----------

use crate::state::AppState;
use serde::Serialize;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Instant;
use tauri::{AppHandle, Emitter, Manager};
use webview2_com::Microsoft::Web::WebView2::Win32::*;
use webview2_com::*;
use windows::core::{HSTRING, PWSTR};

#[derive(Debug, Clone, Serialize, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum DownloadState {
    InProgress,
    Completed,
    Interrupted,
    Cancelled,
}

#[derive(Debug, Clone, Serialize)]
pub struct DownloadItem {
    pub id: String,
    pub url: String,
    pub file_name: String,
    pub path: String,
    pub received: i64,
    pub total: Option<i64>,
    pub state: DownloadState,
    pub started_at: i64,
    /// Set for private windows: only that window lists it, and only in memory.
    pub window: Option<String>,
}

static ITEMS: Mutex<Vec<DownloadItem>> = Mutex::new(Vec::new());

thread_local! {
    static OPS: RefCell<HashMap<String, ICoreWebView2DownloadOperation>> = RefCell::default();
}

fn items() -> std::sync::MutexGuard<'static, Vec<DownloadItem>> {
    ITEMS.lock().unwrap_or_else(|e| e.into_inner())
}

unsafe fn read(f: impl FnOnce(*mut PWSTR) -> windows::core::Result<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_ok() { take_pwstr(p) } else { String::new() }
}

/// A path is taken if a file is there or a running download will put one there
/// (WebView2 only creates the final file when the download finishes).
fn path_taken(p: &Path) -> bool {
    p.exists() || items().iter().any(|i| i.state == DownloadState::InProgress && Path::new(&i.path) == p)
}

fn state_of(op: &ICoreWebView2DownloadOperation) -> DownloadState {
    let mut s = COREWEBVIEW2_DOWNLOAD_STATE::default();
    unsafe {
        let _ = op.State(&mut s);
    }
    match s {
        COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED => DownloadState::Completed,
        COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED => DownloadState::Interrupted,
        _ => DownloadState::InProgress,
    }
}

pub fn downloads_dir(app: &AppHandle) -> PathBuf {
    let chosen = app.state::<AppState>().db.settings().ok().and_then(|s| s.downloads_dir);
    chosen
        .filter(|d| d.is_dir())
        .or_else(|| app.path().download_dir().ok())
        .unwrap_or_else(|| std::env::temp_dir())
}

fn publish(app: &AppHandle, item: &DownloadItem) {
    if item.window.is_none() && item.state != DownloadState::InProgress {
        let _ = app.state::<AppState>().db.save_download(item);
    }
    match &item.window {
        // A private window's downloads are nobody else's business.
        Some(w) => {
            let _ = app.emit_to(tauri::EventTarget::webview(crate::tabs::webviews::ui_label(w)), "downloads:changed", item);
        }
        None => {
            let _ = app.emit("downloads:changed", item);
        }
    }
}

fn update(app: &AppHandle, id: &str, f: impl FnOnce(&mut DownloadItem)) {
    let item = {
        let mut list = items();
        let Some(it) = list.iter_mut().find(|i| i.id == id) else { return };
        f(it);
        it.clone()
    };
    publish(app, &item);
}

/// Wires a tab's downloads: saves into Coldfox's folder and tracks progress.
pub fn attach(app: &AppHandle, core: &ICoreWebView2, tab: &str) {
    let Ok(core4) = windows::core::Interface::cast::<ICoreWebView2_4>(core) else { return };
    let (app, tab) = (app.clone(), tab.to_string());
    let mut token = 0i64;
    unsafe {
        let _ = core4.add_DownloadStarting(
            &DownloadStartingEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let op = args.DownloadOperation()?;
                let state = app.state::<AppState>();
                let window = {
                    let reg = state.reg();
                    reg.get(&tab).and_then(|t| reg.is_private(&t.window).then(|| t.window.clone()))
                };
                let suggested = read(|p| args.ResultFilePath(p));
                let name = safe_file_name(Path::new(&suggested).file_name().and_then(|n| n.to_str()).unwrap_or(""));
                let dir = downloads_dir(&app);
                let path = unique_path(&dir, &name, path_taken);
                let _ = args.SetResultFilePath(&HSTRING::from(path.as_os_str()));
                // Coldfox shows its own downloads list instead of WebView2's.
                let _ = args.SetHandled(true);

                let mut total = 0i64;
                let _ = op.TotalBytesToReceive(&mut total);
                let item = DownloadItem {
                    id: uuid::Uuid::new_v4().to_string(),
                    url: read(|p| op.Uri(p)),
                    file_name: path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    path: path.to_string_lossy().into_owned(),
                    received: 0,
                    total: (total > 0).then_some(total),
                    state: DownloadState::InProgress,
                    started_at: crate::db::now_ms(),
                    window,
                };
                let id = item.id.clone();
                items().insert(0, item.clone());
                OPS.with(|o| o.borrow_mut().insert(id.clone(), op.clone()));
                publish(&app, &item);

                let mut t = 0i64;
                let (a, i) = (app.clone(), id.clone());
                let last = std::cell::Cell::new(Instant::now());
                let _ = op.add_BytesReceivedChanged(
                    &BytesReceivedChangedEventHandler::create(Box::new(move |op, _| {
                        if last.get().elapsed().as_millis() < 200 {
                            return Ok(());
                        }
                        last.set(Instant::now());
                        if let Some(op) = op {
                            let (mut got, mut total) = (0i64, 0i64);
                            let _ = op.BytesReceived(&mut got);
                            let _ = op.TotalBytesToReceive(&mut total);
                            update(&a, &i, |it| {
                                it.received = got;
                                it.total = (total > 0).then_some(total);
                            });
                        }
                        Ok(())
                    })),
                    &mut t,
                );
                let (a, i) = (app.clone(), id.clone());
                let _ = op.add_StateChanged(
                    &StateChangedEventHandler::create(Box::new(move |op, _| {
                        if let Some(op) = op {
                            let st = state_of(&op);
                            let mut got = 0i64;
                            let _ = op.BytesReceived(&mut got);
                            let cancelled = CANCELLED.with(|c| c.borrow().contains(&i));
                            update(&a, &i, |it| {
                                it.received = got;
                                it.state = if cancelled && st == DownloadState::Interrupted { DownloadState::Cancelled } else { st.clone() };
                            });
                            if st != DownloadState::InProgress {
                                OPS.with(|o| o.borrow_mut().remove(&i));
                            }
                        }
                        Ok(())
                    })),
                    &mut t,
                );
                Ok(())
            })),
            &mut token,
        );
    }
}

thread_local! {
    static CANCELLED: RefCell<std::collections::HashSet<String>> = RefCell::default();
}

/// Forgets the list entries of a closed private window (their files stay).
pub fn forget_window(window: &str) {
    items().retain(|i| i.window.as_deref() != Some(window));
}

fn find(id: &str) -> Option<DownloadItem> {
    items().iter().find(|i| i.id == id).cloned()
}

// ---------- commands ----------

type CmdResult<T> = std::result::Result<T, String>;

#[tauri::command]
pub fn downloads_list(app: AppHandle, webview: tauri::Webview) -> CmdResult<Vec<DownloadItem>> {
    let window = webview.window().label().to_string();
    let mut out: Vec<DownloadItem> =
        items().iter().filter(|i| i.window.is_none() || i.window.as_deref() == Some(&window)).cloned().collect();
    let saved = app.state::<AppState>().db.list_downloads(100).map_err(|e| e.to_string())?;
    for d in saved {
        if !out.iter().any(|i| i.id == d.id) {
            out.push(d);
        }
    }
    out.sort_by_key(|i| std::cmp::Reverse(i.started_at));
    Ok(out)
}

#[tauri::command]
pub fn download_cancel(id: String) {
    CANCELLED.with(|c| c.borrow_mut().insert(id.clone()));
    OPS.with(|o| {
        if let Some(op) = o.borrow().get(&id) {
            unsafe {
                let _ = op.Cancel();
            }
        }
    });
}

fn shell_open(file: &str, params: Option<&str>) {
    use windows::Win32::UI::Shell::ShellExecuteW;
    use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
    let params = params.map(HSTRING::from);
    unsafe {
        ShellExecuteW(
            None,
            &HSTRING::from("open"),
            &HSTRING::from(file),
            params.as_ref().map(|p| windows::core::PCWSTR(p.as_ptr())).unwrap_or(windows::core::PCWSTR::null()),
            None,
            SW_SHOWNORMAL,
        );
    }
}

fn path_of(app: &AppHandle, id: &str) -> Option<String> {
    find(id).map(|i| i.path).or_else(|| app.state::<AppState>().db.download_path(id).ok().flatten())
}

#[tauri::command]
pub fn download_open(app: AppHandle, id: String) -> CmdResult<()> {
    let path = path_of(&app, &id).ok_or("That download is no longer listed.")?;
    if !Path::new(&path).exists() {
        return Err("The file was moved or deleted.".into());
    }
    shell_open(&path, None);
    Ok(())
}

#[tauri::command]
pub fn download_show(app: AppHandle, id: String) -> CmdResult<()> {
    let path = path_of(&app, &id).ok_or("That download is no longer listed.")?;
    shell_open("explorer.exe", Some(&format!("/select,\"{path}\"")));
    Ok(())
}

/// Clears finished entries from the list (files stay where they are).
#[tauri::command]
pub fn downloads_clear(app: AppHandle) -> CmdResult<()> {
    items().retain(|i| i.state == DownloadState::InProgress);
    app.state::<AppState>().db.clear_downloads().map_err(|e| e.to_string())?;
    let _ = app.emit("downloads:cleared", ());
    Ok(())
}

#[tauri::command]
pub async fn pick_folder(app: AppHandle) -> Option<String> {
    use tauri_plugin_dialog::DialogExt;
    app.dialog().file().blocking_pick_folder().and_then(|p| p.into_path().ok()).map(|p| p.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_names_are_made_safe() {
        assert_eq!(safe_file_name("report.pdf"), "report.pdf");
        assert_eq!(safe_file_name(r"..\..\Windows\evil.exe"), "evil.exe");
        assert_eq!(safe_file_name("a/b:c*d?.txt"), "c_d_.txt");
        assert_eq!(safe_file_name("CON.txt"), "_CON.txt");
        assert_eq!(safe_file_name("  .. "), "download");
        assert_eq!(safe_file_name("name. "), "name");
    }

    #[test]
    fn running_downloads_reserve_their_path() {
        let dir = std::env::temp_dir().join(format!("cf-dl-{}", uuid::Uuid::new_v4()));
        let p = dir.join("same.bin");
        assert!(!path_taken(&p));
        items().push(DownloadItem {
            id: "x".into(),
            url: String::new(),
            file_name: "same.bin".into(),
            path: p.to_string_lossy().into_owned(),
            received: 0,
            total: None,
            state: DownloadState::InProgress,
            started_at: 0,
            window: None,
        });
        assert!(path_taken(&p), "a second download must not reuse a running one's path");
        items().retain(|i| i.id != "x");
    }

    #[test]
    fn file_names_cannot_hide_their_extension() {
        // U+202E (right-to-left override) would show "x\u{202e}fdp.exe" as "xexe.pdf".
        assert_eq!(safe_file_name("x\u{202e}fdp.exe"), "x_fdp.exe");
        assert_eq!(safe_file_name("CONIN$"), "_CONIN$");
        let long = format!("{}.zip", "a".repeat(400));
        let safe = safe_file_name(&long);
        assert!(safe.len() <= 200 && safe.ends_with(".zip"));
    }

    #[test]
    fn unique_paths_number_duplicates() {
        let dir = Path::new("C:/d");
        let taken = [PathBuf::from("C:/d/a.txt"), PathBuf::from("C:/d/a (1).txt")];
        assert_eq!(unique_path(dir, "b.txt", |p| taken.iter().any(|t| t == p)), dir.join("b.txt"));
        assert_eq!(unique_path(dir, "a.txt", |p| taken.iter().any(|t| t == p)), dir.join("a (2).txt"));
        let none: [PathBuf; 1] = [PathBuf::from("C:/d/archive.tar.gz")];
        assert_eq!(unique_path(dir, "archive.tar.gz", |p| none.iter().any(|t| t == p)), dir.join("archive.tar (1).gz"));
        assert_eq!(unique_path(dir, "noext", |p| p == dir.join("noext")), dir.join("noext (1)"));
    }
}
