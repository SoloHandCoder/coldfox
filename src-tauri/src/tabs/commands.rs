//! Commands the Coldfox UI webviews call. Tab pages are plain WebView2
//! (tabs/native.rs) with no bridge to these at all. The calling window is
//! always taken from the calling webview, never from arguments.

use crate::db::{Bookmark, Db, HistoryEntry, Homepage, Settings, Suggestion};
use crate::omnibox::{resolve_input, SearchEngine};
use crate::state::{AppState, Bounds};
use crate::tabs::native;
use crate::tabs::registry::{CloseOutcome, InternalPage, TabState, TabTarget, TransferOutcome};
use crate::tabs::webviews::{emit_tabs, layout};
use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State, Webview};

type CmdResult<T> = Result<T, String>;

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn window_of(webview: &Webview) -> String {
    webview.window().label().to_string()
}

// ---------- pure helpers (tested) ----------

/// What a fresh tab shows given the homepage setting.
pub fn home_target(home: &Homepage) -> TabTarget {
    match home {
        Homepage::NewTab => TabTarget::Internal(InternalPage::NewTab),
        Homepage::Url(u) => TabTarget::Url(u.clone()),
    }
}

/// Address-bar input → what to show (internal page or web URL).
pub fn target_for_input(input: &str, engine: &SearchEngine) -> TabTarget {
    match InternalPage::from_url(input) {
        Some(p) => TabTarget::Internal(p),
        None => TabTarget::Url(resolve_input(input, engine)),
    }
}

/// Adds the bookmark if missing, removes it if present. Returns it when saved.
pub fn toggle_bookmark(db: &Db, url: &str, title: &str) -> crate::db::Result<Option<Bookmark>> {
    match db.bookmark_for_url(url)? {
        Some(b) => {
            db.remove_bookmark(b.id)?;
            Ok(None)
        }
        None => Ok(Some(db.add_bookmark(url, if title.is_empty() { url } else { title })?)),
    }
}

fn is_web_url(s: &str) -> bool {
    (s.starts_with("https://") || s.starts_with("http://")) && url::Url::parse(s).is_ok()
}

pub fn validate_settings(s: &Settings) -> Result<(), String> {
    if let SearchEngine::Custom(t) = &s.search_engine {
        if !t.contains("%s") || !is_web_url(&t.replace("%s", "x")) {
            return Err("Custom search URL must start with https:// and contain %s".into());
        }
    }
    if let Homepage::Url(u) = &s.homepage {
        if !is_web_url(u) {
            return Err("Homepage must be a web address starting with https://".into());
        }
    }
    Ok(())
}

/// "hour" | "day" | "week" | "all" → cutoff (None = everything).
pub fn clear_cutoff(range: &str, now_ms: i64) -> Result<Option<i64>, String> {
    const HOUR: i64 = 3_600_000;
    Ok(match range {
        "hour" => Some(now_ms - HOUR),
        "day" => Some(now_ms - 24 * HOUR),
        "week" => Some(now_ms - 7 * 24 * HOUR),
        "all" => None,
        other => return Err(format!("unknown range {other}")),
    })
}

// ---------- tabs & windows ----------

fn engine(state: &AppState) -> SearchEngine {
    state.db.settings().map(|s| s.search_engine).unwrap_or_default()
}

pub fn new_tab(app: &AppHandle, window: &str, target: TabTarget, activate: bool) -> String {
    let state = app.state::<AppState>();
    let after = if activate { state.reg().active(window) } else { None };
    let id = state.reg().create_tab(window, target, after.as_deref(), activate);
    layout(app, window);
    id
}

#[tauri::command]
pub fn tab_create(app: AppHandle, webview: Webview, state: State<AppState>, input: Option<String>) -> String {
    let window = window_of(&webview);
    let target = match input {
        Some(i) => target_for_input(&i, &engine(&state)),
        None => TabTarget::Internal(InternalPage::NewTab),
    };
    new_tab(&app, &window, target, true)
}

#[tauri::command]
pub fn tab_close(app: AppHandle, webview: Webview, state: State<AppState>, id: String) {
    let window = window_of(&webview);
    native::close(&id);
    let outcome = state.reg().close_tab(&id);
    match outcome {
        CloseOutcome::WindowEmpty => {
            if let Some(w) = app.get_window(&window) {
                let _ = w.close();
            }
        }
        CloseOutcome::NextActive(_) => layout(&app, &window),
    }
}

#[tauri::command]
pub fn tab_activate(app: AppHandle, webview: Webview, state: State<AppState>, id: String) {
    state.reg().activate(&id);
    layout(&app, &window_of(&webview));
}

#[tauri::command]
pub fn tab_move(app: AppHandle, webview: Webview, state: State<AppState>, id: String, index: usize) {
    state.reg().move_tab(&id, index);
    emit_tabs(&app, &window_of(&webview));
}

#[tauri::command]
pub fn tab_navigate(app: AppHandle, webview: Webview, state: State<AppState>, id: String, input: String) {
    let window = window_of(&webview);
    match target_for_input(&input, &engine(&state)) {
        TabTarget::Internal(page) => {
            native::close(&id);
            state.reg().update(&id, |t| {
                t.internal = Some(page);
                t.url.clear();
                t.loading = false;
                t.favicon = None;
                t.can_go_back = false;
                t.can_go_forward = false;
            });
        }
        TabTarget::Url(url) => {
            state.reg().update(&id, |t| {
                t.internal = None;
                t.url = url.clone();
                t.loading = true;
            });
            // A page that exists navigates; one not created yet loads `url`.
            native::navigate(&id, &url);
        }
    }
    layout(&app, &window);
}

#[tauri::command]
pub fn tab_back(app: AppHandle, id: String) {
    crate::state::on_main(&app, move || {
        native::with_core(&id, |c| unsafe {
            let _ = c.GoBack();
        })
    });
}

#[tauri::command]
pub fn tab_forward(app: AppHandle, id: String) {
    crate::state::on_main(&app, move || {
        native::with_core(&id, |c| unsafe {
            let _ = c.GoForward();
        })
    });
}

#[tauri::command]
pub fn tab_reload(app: AppHandle, id: String) {
    crate::state::on_main(&app, move || {
        native::with_core(&id, |c| unsafe {
            let _ = c.Reload();
        })
    });
}

#[tauri::command]
pub fn tab_stop(app: AppHandle, id: String) {
    crate::state::on_main(&app, move || {
        native::with_core(&id, |c| unsafe {
            let _ = c.Stop();
        })
    });
}

#[tauri::command]
pub fn tab_reopen_closed(app: AppHandle, webview: Webview, state: State<AppState>) {
    let window = window_of(&webview);
    if state.reg().is_private(&window) {
        return;
    }
    let popped = state.reg().pop_closed();
    if let Some((_, url)) = popped {
        new_tab(&app, &window, TabTarget::Url(url), true);
    }
}

#[derive(Serialize)]
pub struct TabsSnapshot {
    tabs: Vec<TabState>,
    active: Option<String>,
    private: bool,
}

#[tauri::command]
pub fn tabs_list(webview: Webview, state: State<AppState>) -> TabsSnapshot {
    let window = window_of(&webview);
    let reg = state.reg();
    TabsSnapshot { tabs: reg.tabs(&window), active: reg.active(&window), private: reg.is_private(&window) }
}

#[tauri::command]
pub fn set_content_bounds(app: AppHandle, webview: Webview, state: State<AppState>, x: f64, y: f64, w: f64, h: f64) {
    let window = window_of(&webview);
    state.set_bounds(&window, Bounds { x, y, w, h });
    layout(&app, &window);
}

/// The UI is showing something over the page (menu, suggestions): hide the page.
#[tauri::command]
pub fn set_overlay(app: AppHandle, webview: Webview, state: State<AppState>, on: bool) {
    let window = window_of(&webview);
    if state.overlay(&window) != on {
        state.set_overlay(&window, on);
        layout(&app, &window);
    }
}

/// Async so it runs off the main thread (window creation there deadlocks on Windows).
#[tauri::command]
pub async fn window_new(app: AppHandle, private: bool) -> CmdResult<()> {
    crate::windows::open_window(&app, private, None).map(|_| ()).map_err(err)
}

/// A tab dropped on this window's tab strip from another window.
#[tauri::command]
pub fn tab_adopt(app: AppHandle, webview: Webview, state: State<AppState>, id: String, index: usize) -> CmdResult<()> {
    let to = window_of(&webview);
    let outcome = state.reg().transfer_tab(&id, &to, index).map_err(err)?;
    layout(&app, &to);
    match outcome {
        TransferOutcome::SourceEmpty(from) => {
            if let Some(w) = app.get_window(&from) {
                let _ = w.close();
            }
        }
        TransferOutcome::SourceKeeps(from) => layout(&app, &from),
    }
    if let Some(w) = app.get_window(&to) {
        let _ = w.set_focus();
    }
    Ok(())
}

/// A tab dropped outside any Coldfox window: it becomes a new window there
/// (screen position in logical px).
#[tauri::command]
pub async fn tab_detach(app: AppHandle, webview: Webview, id: String, x: f64, y: f64) -> CmdResult<()> {
    let from = window_of(&webview);
    let (count, private) = {
        let state = app.state::<AppState>();
        let reg = state.reg();
        (reg.tabs(&from).len(), reg.is_private(&from))
    };
    if count < 2 || private {
        return Ok(());
    }
    crate::windows::open_window_with(&app, false, None, Some(crate::windows::Adopt { tab: id, x, y }))
        .map(|_| ())
        .map_err(err)
}

/// Opens an internal page: switches to it if open, else opens a new tab.
#[tauri::command]
pub fn open_internal(app: AppHandle, webview: Webview, state: State<AppState>, page: InternalPageArg) {
    let window = window_of(&webview);
    let page = page.0;
    let existing = state.reg().tabs(&window).into_iter().find(|t| t.internal == Some(page));
    match existing {
        Some(t) => {
            state.reg().activate(&t.id);
            layout(&app, &window);
        }
        None => {
            new_tab(&app, &window, TabTarget::Internal(page), true);
        }
    }
}

pub struct InternalPageArg(InternalPage);

impl<'de> serde::Deserialize<'de> for InternalPageArg {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let s = String::deserialize(d)?;
        InternalPage::from_url(&format!("coldfox://{s}"))
            .map(InternalPageArg)
            .ok_or_else(|| serde::de::Error::custom("unknown page"))
    }
}

// ---------- history & suggestions ----------

#[tauri::command]
pub fn history_search(state: State<AppState>, query: String, limit: u32) -> CmdResult<Vec<HistoryEntry>> {
    state.db.search_history(&query, limit.min(2000)).map_err(err)
}

#[tauri::command]
pub fn history_delete(state: State<AppState>, id: i64) -> CmdResult<()> {
    state.db.delete_history(id).map_err(err)
}

/// Clears browsing data for `range`: Coldfox's history, plus (if asked) the
/// normal profile's cookies & site data and cached files. Private windows
/// keep nothing to clear.
#[tauri::command]
pub fn history_clear(app: AppHandle, state: State<AppState>, range: String, cookies: Option<bool>, cache: Option<bool>) -> CmdResult<()> {
    use webview2_com::Microsoft::Web::WebView2::Win32::*;
    let now = crate::db::now_ms();
    let cutoff = clear_cutoff(&range, now)?;
    state.db.clear_history(cutoff).map_err(err)?;
    let mut kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(0);
    if cookies.unwrap_or(false) {
        kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(kinds.0 | COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE.0);
    }
    if cache.unwrap_or(false) {
        kinds = COREWEBVIEW2_BROWSING_DATA_KINDS(kinds.0 | COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0);
    }
    if kinds.0 != 0 {
        let (start, end) = crate::privacy::clear_time_range(cutoff, now);
        let normal_ids: Vec<String> = {
            let reg = state.reg();
            reg.window_labels().into_iter().filter(|w| !reg.is_private(w)).flat_map(|w| reg.tabs(&w)).map(|t| t.id).collect()
        };
        crate::state::on_main(&app, move || native::clear_profile(&normal_ids, kinds, start, end));
    }
    Ok(())
}

#[tauri::command]
pub fn top_sites(state: State<AppState>, limit: u32) -> CmdResult<Vec<HistoryEntry>> {
    state.db.top_sites(limit.min(24)).map_err(err)
}

#[derive(Serialize)]
pub struct OmniboxSuggestions {
    engine_name: String,
    local: Vec<Suggestion>,
    remote: Vec<String>,
}

#[tauri::command]
pub async fn omnibox_suggest(state: State<'_, AppState>, query: String) -> CmdResult<OmniboxSuggestions> {
    let settings = state.db.settings().map_err(err)?;
    let local = state.db.suggest(&query, 8).map_err(err)?;
    let remote = if settings.live_search_suggestions && !query.trim().is_empty() {
        crate::suggest::live(&query).await
    } else {
        vec![]
    };
    Ok(OmniboxSuggestions { engine_name: settings.search_engine.display_name().to_string(), local, remote })
}

// ---------- bookmarks ----------

#[tauri::command]
pub fn bookmark_toggle(app: AppHandle, state: State<AppState>, url: String, title: String) -> CmdResult<Option<Bookmark>> {
    let r = toggle_bookmark(&state.db, &url, &title).map_err(err)?;
    let _ = app.emit("bookmarks:changed", ());
    Ok(r)
}

#[tauri::command]
pub fn bookmark_for_url(state: State<AppState>, url: String) -> CmdResult<Option<Bookmark>> {
    state.db.bookmark_for_url(&url).map_err(err)
}

#[tauri::command]
pub fn bookmarks_list(state: State<AppState>) -> CmdResult<Vec<Bookmark>> {
    state.db.list_bookmarks().map_err(err)
}

#[tauri::command]
pub fn bookmark_remove(app: AppHandle, state: State<AppState>, id: i64) -> CmdResult<()> {
    state.db.remove_bookmark(id).map_err(err)?;
    let _ = app.emit("bookmarks:changed", ());
    Ok(())
}

#[tauri::command]
pub fn bookmark_rename(app: AppHandle, state: State<AppState>, id: i64, title: String) -> CmdResult<()> {
    state.db.rename_bookmark(id, &title).map_err(err)?;
    let _ = app.emit("bookmarks:changed", ());
    Ok(())
}

// ---------- settings ----------

#[tauri::command]
pub fn settings_get(state: State<AppState>) -> CmdResult<Settings> {
    state.db.settings().map_err(err)
}

#[tauri::command]
pub fn settings_set(app: AppHandle, state: State<AppState>, settings: Settings) -> CmdResult<()> {
    validate_settings(&settings)?;
    state.db.save_settings(&settings).map_err(err)?;
    let s2 = settings.clone();
    crate::state::on_main(&app, move || native::reapply_settings(&s2));
    let _ = app.emit("settings:changed", &settings);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn home_target_follows_setting() {
        assert_eq!(home_target(&Homepage::NewTab), TabTarget::Internal(InternalPage::NewTab));
        assert_eq!(home_target(&Homepage::Url("https://a.com/".into())), TabTarget::Url("https://a.com/".into()));
    }

    #[test]
    fn target_for_input_handles_internal_pages() {
        let e = SearchEngine::DuckDuckGo;
        assert_eq!(target_for_input("coldfox://settings", &e), TabTarget::Internal(InternalPage::Settings));
        assert_eq!(target_for_input("example.com", &e), TabTarget::Url("https://example.com/".into()));
    }

    #[test]
    fn toggle_twice_removes() {
        let db = Db::open_in_memory().unwrap();
        assert!(toggle_bookmark(&db, "https://a/", "A").unwrap().is_some());
        assert!(db.bookmark_for_url("https://a/").unwrap().is_some());
        assert!(toggle_bookmark(&db, "https://a/", "A").unwrap().is_none());
        assert!(db.bookmark_for_url("https://a/").unwrap().is_none());
    }

    #[test]
    fn settings_set_persists_and_validates() {
        let mut s = Settings::default();
        s.search_engine = SearchEngine::Custom("https://s.io/?q=".into());
        assert!(validate_settings(&s).is_err());
        s.search_engine = SearchEngine::Custom("javascript:alert(%s)".into());
        assert!(validate_settings(&s).is_err());
        s.search_engine = SearchEngine::Custom("https://s.io/?q=%s".into());
        assert!(validate_settings(&s).is_ok());
        s.homepage = Homepage::Url("not a url".into());
        assert!(validate_settings(&s).is_err());
        s.homepage = Homepage::Url("https://home.example/".into());
        assert!(validate_settings(&s).is_ok());
    }

    #[test]
    fn clear_cutoff_ranges() {
        let now = 10_000_000_000;
        assert_eq!(clear_cutoff("hour", now), Ok(Some(now - 3_600_000)));
        assert_eq!(clear_cutoff("day", now), Ok(Some(now - 86_400_000)));
        assert_eq!(clear_cutoff("week", now), Ok(Some(now - 604_800_000)));
        assert_eq!(clear_cutoff("all", now), Ok(None));
        assert!(clear_cutoff("year", now).is_err());
    }
}
