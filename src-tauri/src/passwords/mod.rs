//! Saved passwords: offer to save on login, fill on request, manager page.
//!
//! Pages talk to Coldfox only through `page.js` and three messages. Every
//! answer is scoped to the origin of the tab's *real* current address, read
//! by Coldfox from WebView2 at the moment the message arrives.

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
    origin: String,
    username: String,
    secret: Vec<u8>,
}

static OFFERS: Mutex<Option<HashMap<String, Offer>>> = Mutex::new(None);

#[derive(Deserialize)]
#[serde(tag = "coldfox", rename_all = "lowercase")]
enum PageMessage {
    Offer { username: String, password: String },
    Logins,
    Fill { id: i64 },
}

#[derive(Serialize, Clone)]
struct OfferEvent {
    id: String,
    origin: String,
    username: String,
    update: bool,
}

#[derive(Serialize)]
struct LoginItem {
    id: i64,
    username: String,
}

/// Handles one message from a page. `source` is the page's real address;
/// the return value, if any, is JSON to post back to that same page.
pub fn handle_page_message(app: &AppHandle, tab: &str, source: &str, json: &str) -> Option<String> {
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
            OFFERS.lock().unwrap_or_else(|e| e.into_inner()).get_or_insert_default().insert(
                id.clone(),
                Offer { origin: origin.clone(), username: username.clone(), secret },
            );
            let _ = app.emit_to(
                EventTarget::webview(crate::tabs::webviews::ui_label(&window)),
                "password:offer",
                OfferEvent { id, origin, username, update: existing.is_some() },
            );
            None
        }
        PageMessage::Logins => {
            let items: Vec<LoginItem> = state
                .db
                .logins_for(&origin)
                .ok()?
                .into_iter()
                .map(|l| LoginItem { id: l.id, username: l.username })
                .collect();
            serde_json::to_string(&serde_json::json!({ "coldfox": "logins", "items": items })).ok()
        }
        PageMessage::Fill { id } => {
            let (login, secret) = state.db.login_secret(id).ok()??;
            if login.origin != origin {
                return None;
            }
            let password = vault::unprotect(&secret)?;
            let _ = state.db.touch_login(id);
            serde_json::to_string(&serde_json::json!({ "coldfox": "fill", "username": login.username, "password": password })).ok()
        }
    }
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
}
