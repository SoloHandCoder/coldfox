//! Saved passwords: offer to save on login, fill on request, manager page.
//!
//! Pages talk to Coldfox only through `page.js` and two messages, and never
//! get an answer. Saved logins are offered in Coldfox's own bar; when the user
//! picks one there, Coldfox re-reads the tab's real address and runs a fill
//! script that checks the origin once more inside the page.

pub mod hello;
pub mod vault;

use crate::db::Login;
use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter, EventTarget, Manager, State};

pub const PAGE_SCRIPT: &str = include_str!("page.js");

/// A login the user just submitted, waiting for "Save" / "Not now".
struct Offer {
    window: String,
    origin: String,
    username: String,
    secret: Vec<u8>,
}

static OFFERS: Mutex<Option<HashMap<String, Offer>>> = Mutex::new(None);

#[derive(Deserialize)]
#[serde(tag = "coldfox", rename_all = "lowercase")]
enum PageMessage {
    Offer { username: String, password: String },
    Focus,
}

#[derive(Serialize, Clone)]
struct OfferEvent {
    id: String,
    origin: String,
    username: String,
    update: bool,
}

#[derive(Serialize, Clone)]
struct LoginItem {
    id: i64,
    username: String,
}

#[derive(Serialize, Clone)]
struct FillOffer {
    tab: String,
    origin: String,
    logins: Vec<LoginItem>,
}

/// Handles one message from a page. `source` is the page's real address.
/// Nothing is ever sent back to the page.
pub fn handle_page_message(app: &AppHandle, tab: &str, source: &str, json: &str) {
    let _ = handle(app, tab, source, json);
}

fn handle(app: &AppHandle, tab: &str, source: &str, json: &str) -> Option<()> {
    let origin = origin_of(source)?;
    let msg: PageMessage = serde_json::from_str(json).ok()?;
    let state = app.state::<AppState>();
    let window = {
        let reg = state.reg();
        let t = reg.get(tab)?;
        if reg.is_private(&t.window) {
            return None;
        }
        t.window.clone()
    };
    match msg {
        PageMessage::Offer { username, password } => {
            if password.is_empty() || password.len() > 4096 || username.len() > 512 {
                return None;
            }
            if !state.db.settings().map(|s| s.offer_passwords).unwrap_or(true) {
                return None;
            }
            // Already saved with this password: nothing to ask.
            let existing = state.db.logins_for(&origin).ok()?.into_iter().find(|l| l.username == username);
            if let Some(l) = &existing {
                let same = state.db.login_secret(l.id).ok().flatten().and_then(|(_, s)| vault::unprotect(&s));
                if same.as_deref() == Some(password.as_str()) {
                    return None;
                }
            }
            let secret = vault::protect(&password)?;
            let id = uuid::Uuid::new_v4().to_string();
            {
                // One question per window at a time: a newer login replaces it.
                let mut offers = OFFERS.lock().unwrap_or_else(|e| e.into_inner());
                let offers = offers.get_or_insert_default();
                offers.retain(|_, o| o.window != window);
                offers.insert(
                    id.clone(),
                    Offer { window: window.clone(), origin: origin.clone(), username: username.clone(), secret },
                );
            }
            let _ = app.emit_to(
                EventTarget::webview(crate::tabs::webviews::ui_label(&window)),
                "password:offer",
                OfferEvent { id, origin, username, update: existing.is_some() },
            );
            None
        }
        PageMessage::Focus => {
            let logins: Vec<LoginItem> = state
                .db
                .logins_for(&origin)
                .ok()?
                .into_iter()
                .map(|l| LoginItem { id: l.id, username: l.username })
                .collect();
            if !logins.is_empty() {
                let _ = app.emit_to(
                    EventTarget::webview(crate::tabs::webviews::ui_label(&window)),
                    "password:fill-offer",
                    FillOffer { tab: tab.to_string(), origin, logins },
                );
            }
            None
        }
    }
}

/// The script that fills a login into a page, refusing to run anywhere but
/// `origin`. Values are embedded as JSON string literals.
fn fill_script(origin: &str, username: &str, password: &str) -> String {
    let q = |v: &str| serde_json::to_string(v).unwrap_or_else(|_| "\"\"".into());
    include_str!("fill.js")
        .replace("__ORIGIN__", &q(origin))
        .replace("__USER__", &q(username))
        .replace("__PASS__", &q(password))
}

type CmdResult<T> = Result<T, String>;

#[tauri::command]
pub fn password_offer_answer(state: State<AppState>, id: String, save: bool) -> CmdResult<()> {
    let offer = OFFERS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().remove(&id);
    if let (true, Some(o)) = (save, offer) {
        state.db.save_login(&o.origin, &o.username, &o.secret).map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Fills a saved login into a tab, after the user picked it in Coldfox's bar.
/// Sync command: runs on the main thread, where the page objects live.
#[tauri::command]
pub fn password_fill(state: State<AppState>, tab: String, id: i64) -> CmdResult<()> {
    {
        let reg = state.reg();
        let t = reg.get(&tab).ok_or("That tab is gone.")?;
        if reg.is_private(&t.window) {
            return Err("Saved passwords aren't used in private windows.".into());
        }
    }
    let (login, secret) = state.db.login_secret(id).map_err(|e| e.to_string())?.ok_or("That login no longer exists.")?;
    let mut result = Err("The page changed. Click the field again.".to_string());
    crate::tabs::native::with_core(&tab, |core| {
        // The page's address right now, not when the field was focused.
        let mut p = windows::core::PWSTR::null();
        let current = unsafe { core.Source(&mut p) }
            .ok()
            .map(|_| webview2_com::take_pwstr(p))
            .unwrap_or_default();
        if origin_of(&current).as_deref() != Some(login.origin.as_str()) {
            return;
        }
        let Some(password) = vault::unprotect(&secret) else {
            result = Err("This password can't be decrypted on this Windows account.".into());
            return;
        };
        let script = fill_script(&login.origin, &login.username, &password);
        let _ = unsafe { core.ExecuteScript(&windows::core::HSTRING::from(script), None) };
        result = Ok(());
    });
    if result.is_ok() {
        let _ = state.db.touch_login(id);
    }
    result
}

#[tauri::command]
pub fn passwords_list(state: State<AppState>) -> CmdResult<Vec<Login>> {
    state.db.all_logins().map_err(|e| e.to_string())
}

/// Shows a saved password, after Windows Hello / Windows sign-in.
#[tauri::command]
pub async fn password_reveal(app: AppHandle, webview: tauri::Webview, id: i64) -> CmdResult<String> {
    let hwnd = webview.window().hwnd().map_err(|e| e.to_string())?;
    hello::verify(hwnd.0 as isize, "Coldfox wants to show a saved password.")?;
    let state = app.state::<AppState>();
    let (_, secret) = state.db.login_secret(id).map_err(|e| e.to_string())?.ok_or("That login no longer exists.")?;
    vault::unprotect(&secret).ok_or_else(|| "This password can't be decrypted on this Windows account.".to_string())
}

#[tauri::command]
pub fn password_update(state: State<AppState>, id: i64, username: String, password: Option<String>) -> CmdResult<()> {
    let secret = match password.filter(|p| !p.is_empty()) {
        Some(p) => Some(vault::protect(&p).ok_or("Couldn't encrypt the password.")?),
        None => None,
    };
    state.db.update_login(id, &username, secret.as_deref()).map_err(|e| e.to_string())
}

#[tauri::command]
pub fn password_delete(state: State<AppState>, id: i64) -> CmdResult<()> {
    state.db.delete_login(id).map_err(|e| e.to_string())
}

/// The origin a login belongs to (`https://host[:port]`), or None for pages
/// that can't have saved logins (non-http(s), no host).
pub fn origin_of(url: &str) -> Option<String> {
    let u = url::Url::parse(url).ok()?;
    if !matches!(u.scheme(), "http" | "https") {
        return None;
    }
    let host = u.host_str()?;
    Some(match u.port() {
        Some(p) => format!("{}://{}:{}", u.scheme(), host, p),
        None => format!("{}://{}", u.scheme(), host),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn origins() {
        assert_eq!(origin_of("https://Example.com/login?x=1").as_deref(), Some("https://example.com"));
        assert_eq!(origin_of("http://localhost:3000/a").as_deref(), Some("http://localhost:3000"));
        assert_eq!(origin_of("https://a.example.com:443/").as_deref(), Some("https://a.example.com"));
        assert_eq!(origin_of("file:///C:/x.html"), None);
        assert_eq!(origin_of("about:blank"), None);
        assert_eq!(origin_of("data:text/html,hi"), None);
    }

    #[test]
    fn fill_script_checks_origin_and_quotes_values() {
        let s = fill_script("https://example.com", "ann", "a\"b</script>`${x}");
        assert!(s.contains(r#"location.origin !== "https://example.com""#));
        // Values are embedded as JSON strings, so nothing in them can break out.
        assert!(s.contains(r#""a\"b</script>`${x}""#));
        assert!(s.contains(r#""ann""#));
    }
}
