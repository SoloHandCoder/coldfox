//! Importing from Chrome, Edge and Firefox on this PC: bookmarks and history
//! from each browser's profile, Firefox passwords from its profile, and
//! Chrome/Edge passwords from the CSV file those browsers export.
//! Everything is read locally; nothing goes online.

pub mod nss;

use crate::state::AppState;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Emitter, Manager};

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedHistory {
    pub url: String,
    pub title: String,
    pub visits: i64,
    pub last_ms: i64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedBookmark {
    pub url: String,
    pub title: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ImportedLogin {
    pub origin: String,
    pub username: String,
    pub password: String,
}

const MAX_HISTORY: u32 = 20_000;

fn is_web(url: &str) -> bool {
    url.starts_with("https://") || url.starts_with("http://")
}

/// Opens a copy of a browser's SQLite file (the browser may hold a lock on
/// the original while it runs).
fn open_copy(src: &Path) -> Result<(tempfile::TempDir, rusqlite::Connection), String> {
    let dir = tempfile::tempdir().map_err(|e| e.to_string())?;
    let name = src.file_name().ok_or("bad path")?;
    let dst = dir.path().join(name);
    std::fs::copy(src, &dst).map_err(|_| "Close that browser and try again (its files are in use).".to_string())?;
    for ext in ["-wal", "-shm"] {
        let side = PathBuf::from(format!("{}{ext}", src.display()));
        if side.exists() {
            let _ = std::fs::copy(&side, PathBuf::from(format!("{}{ext}", dst.display())));
        }
    }
    let conn = rusqlite::Connection::open(&dst).map_err(|e| e.to_string())?;
    Ok((dir, conn))
}

// ---------- Chrome / Edge ----------

/// Chrome/Edge timestamps: microseconds since 1601-01-01 UTC → Unix ms.
pub fn chrome_time_to_ms(t: i64) -> i64 {
    if t <= 0 {
        return 0;
    }
    t / 1000 - 11_644_473_600_000
}

pub fn parse_chromium_bookmarks(json: &str) -> Vec<ImportedBookmark> {
    fn walk(node: &serde_json::Value, out: &mut Vec<ImportedBookmark>) {
        match node.get("type").and_then(|t| t.as_str()) {
            Some("url") => {
                let url = node.get("url").and_then(|u| u.as_str()).unwrap_or("");
                if is_web(url) {
                    let title = node.get("name").and_then(|n| n.as_str()).unwrap_or(url);
                    out.push(ImportedBookmark { url: url.into(), title: title.into() });
                }
            }
            _ => {
                if let Some(children) = node.get("children").and_then(|c| c.as_array()) {
                    for c in children {
                        walk(c, out);
                    }
                }
            }
        }
    }
    let mut out = Vec::new();
    if let Ok(v) = serde_json::from_str::<serde_json::Value>(json) {
        if let Some(roots) = v.get("roots").and_then(|r| r.as_object()) {
            for key in ["bookmark_bar", "other", "synced"] {
                if let Some(r) = roots.get(key) {
                    walk(r, &mut out);
                }
            }
        }
    }
    out
}

pub fn read_chromium_history(history_file: &Path) -> Result<Vec<ImportedHistory>, String> {
    let (_tmp, conn) = open_copy(history_file)?;
    let mut st = conn
        .prepare("SELECT url, title, visit_count, last_visit_time FROM urls WHERE hidden = 0 ORDER BY last_visit_time DESC LIMIT ?1")
        .map_err(|e| e.to_string())?;
    let rows = st
        .query_map([MAX_HISTORY], |r| {
            Ok(ImportedHistory {
                url: r.get(0)?,
                title: r.get::<_, Option<String>>(1)?.unwrap_or_default(),
                visits: r.get::<_, i64>(2)?.max(1),
                last_ms: chrome_time_to_ms(r.get(3)?),
            })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|h| is_web(&h.url))
        .collect();
    Ok(rows)
}

/// The profile folder Chrome/Edge last used, under its "User Data" folder.
pub fn chromium_profile(user_data: &Path) -> Option<PathBuf> {
    let last = std::fs::read_to_string(user_data.join("Local State"))
        .ok()
        .and_then(|s| serde_json::from_str::<serde_json::Value>(&s).ok())
        .and_then(|v| v.pointer("/profile/last_used").and_then(|p| p.as_str()).map(String::from));
    [last.as_deref(), Some("Default")]
        .into_iter()
        .flatten()
        .map(|p| user_data.join(p))
        .find(|p| p.join("History").exists() || p.join("Bookmarks").exists())
}

/// Logins from a Chrome / Edge / Firefox password CSV export.
pub fn parse_password_csv(text: &str) -> Vec<ImportedLogin> {
    let mut rdr = csv::ReaderBuilder::new().flexible(true).from_reader(text.as_bytes());
    let headers: Vec<String> = match rdr.headers() {
        Ok(h) => h.iter().map(|s| s.trim().to_ascii_lowercase()).collect(),
        Err(_) => return vec![],
    };
    let col = |names: &[&str]| headers.iter().position(|h| names.contains(&h.as_str()));
    let (Some(url), Some(user), Some(pass)) = (col(&["url", "origin", "hostname"]), col(&["username", "login"]), col(&["password"])) else {
        return vec![];
    };
    rdr.records()
        .filter_map(Result::ok)
        .filter_map(|r| {
            let origin = crate::passwords::origin_of(r.get(url)?)?;
            let password = r.get(pass)?.to_string();
            (!password.is_empty()).then(|| ImportedLogin { origin, username: r.get(user).unwrap_or("").to_string(), password })
        })
        .collect()
}

// ---------- Firefox ----------

/// The default profile folder from Firefox's profiles.ini.
pub fn firefox_profile(firefox_dir: &Path) -> Option<PathBuf> {
    let ini = std::fs::read_to_string(firefox_dir.join("profiles.ini")).ok()?;
    let mut install_default = None;
    let mut sections: Vec<(String, std::collections::HashMap<String, String>)> = Vec::new();
    for line in ini.lines().map(str::trim) {
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            sections.push((name.to_string(), Default::default()));
        } else if let (Some((k, v)), Some(last)) = (line.split_once('='), sections.last_mut()) {
            last.1.insert(k.trim().to_string(), v.trim().to_string());
        }
    }
    for (name, kv) in &sections {
        if name.starts_with("Install") {
            install_default = kv.get("Default").cloned();
        }
    }
    let resolve = |path: &str, relative: bool| {
        if relative { firefox_dir.join(path.replace('/', "\\")) } else { PathBuf::from(path) }
    };
    if let Some(p) = install_default {
        return Some(resolve(&p, true));
    }
    let profiles: Vec<_> = sections.iter().filter(|(n, _)| n.starts_with("Profile")).collect();
    let pick = profiles.iter().find(|(_, kv)| kv.get("Default").map(String::as_str) == Some("1")).or(profiles.first())?;
    let path = pick.1.get("Path")?;
    Some(resolve(path, pick.1.get("IsRelative").map(String::as_str) != Some("0")))
}

pub fn read_firefox_places(profile: &Path) -> Result<(Vec<ImportedBookmark>, Vec<ImportedHistory>), String> {
    let (_tmp, conn) = open_copy(&profile.join("places.sqlite"))?;
    let mut st = conn
        .prepare(
            "SELECT p.url, COALESCE(b.title, p.title, p.url) FROM moz_bookmarks b JOIN moz_places p ON p.id = b.fk
             WHERE b.type = 1 ORDER BY b.parent, b.position",
        )
        .map_err(|e| e.to_string())?;
    let bookmarks = st
        .query_map([], |r| Ok(ImportedBookmark { url: r.get(0)?, title: r.get(1)? }))
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|b| is_web(&b.url))
        .collect();
    let mut st = conn
        .prepare(
            "SELECT url, COALESCE(title, ''), visit_count, COALESCE(last_visit_date, 0) FROM moz_places
             WHERE visit_count > 0 ORDER BY last_visit_date DESC LIMIT ?1",
        )
        .map_err(|e| e.to_string())?;
    let history = st
        .query_map([MAX_HISTORY], |r| {
            Ok(ImportedHistory { url: r.get(0)?, title: r.get(1)?, visits: r.get(2)?, last_ms: r.get::<_, i64>(3)? / 1000 })
        })
        .map_err(|e| e.to_string())?
        .filter_map(Result::ok)
        .filter(|h| is_web(&h.url))
        .collect();
    Ok((bookmarks, history))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FirefoxLogins {
    logins: Vec<FirefoxLogin>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct FirefoxLogin {
    hostname: String,
    encrypted_username: String,
    encrypted_password: String,
}

pub fn read_firefox_logins(profile: &Path, primary_password: &str) -> Result<Vec<ImportedLogin>, nss::NssError> {
    let Ok(text) = std::fs::read_to_string(profile.join("logins.json")) else { return Ok(vec![]) };
    let key = nss::master_key(&profile.join("key4.db"), primary_password)?;
    let parsed: FirefoxLogins = serde_json::from_str(&text).map_err(|_| nss::NssError::Corrupt)?;
    Ok(parsed
        .logins
        .into_iter()
        .filter_map(|l| {
            Some(ImportedLogin {
                origin: crate::passwords::origin_of(&l.hostname)?,
                username: nss::decrypt_field(&l.encrypted_username, &key)?,
                password: nss::decrypt_field(&l.encrypted_password, &key)?,
            })
        })
        .collect())
}

// ---------- commands ----------

#[derive(Serialize)]
pub struct Source {
    id: &'static str,
    name: &'static str,
    found: bool,
    /// Firefox passwords come from the profile; Chrome/Edge need their CSV.
    passwords_in_profile: bool,
}

fn source_dir(id: &str) -> Option<PathBuf> {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    let roaming = std::env::var_os("APPDATA").map(PathBuf::from);
    match id {
        "chrome" => local.map(|l| l.join("Google\\Chrome\\User Data")).and_then(|d| chromium_profile(&d)),
        "edge" => local.map(|l| l.join("Microsoft\\Edge\\User Data")).and_then(|d| chromium_profile(&d)),
        "firefox" => roaming.map(|r| r.join("Mozilla\\Firefox")).and_then(|d| firefox_profile(&d)).filter(|p| p.exists()),
        _ => None,
    }
}

#[tauri::command]
pub fn import_sources() -> Vec<Source> {
    [("chrome", "Google Chrome"), ("edge", "Microsoft Edge"), ("firefox", "Mozilla Firefox")]
        .into_iter()
        .map(|(id, name)| Source { id, name, found: source_dir(id).is_some(), passwords_in_profile: id == "firefox" })
        .collect()
}

#[derive(Serialize, Default)]
pub struct ImportResult {
    bookmarks: usize,
    history: usize,
    passwords: usize,
    /// Set when Firefox has a primary password and none / a wrong one was given.
    needs_primary_password: bool,
}

fn save_logins(app: &AppHandle, logins: &[ImportedLogin]) -> usize {
    let db = &app.state::<AppState>().db;
    logins
        .iter()
        .filter(|l| !db.has_login(&l.origin, &l.username).unwrap_or(true))
        .filter_map(|l| crate::passwords::vault::protect(&l.password).map(|s| (l, s)))
        .filter(|(l, s)| db.save_login(&l.origin, &l.username, s).is_ok())
        .count()
}

#[tauri::command]
pub async fn import_browser(
    app: AppHandle,
    id: String,
    bookmarks: bool,
    history: bool,
    passwords: bool,
    primary_password: Option<String>,
) -> Result<ImportResult, String> {
    let dir = source_dir(&id).ok_or("That browser wasn't found on this PC.")?;
    let db = &app.state::<AppState>().db;
    let mut result = ImportResult::default();
    let (bms, hist) = if id == "firefox" {
        if bookmarks || history { read_firefox_places(&dir)? } else { (vec![], vec![]) }
    } else {
        let bms = if bookmarks {
            std::fs::read_to_string(dir.join("Bookmarks")).map(|j| parse_chromium_bookmarks(&j)).unwrap_or_default()
        } else {
            vec![]
        };
        let hist = if history && dir.join("History").exists() { read_chromium_history(&dir.join("History"))? } else { vec![] };
        (bms, hist)
    };
    if bookmarks {
        result.bookmarks = db.import_bookmarks(&bms).map_err(|e| e.to_string())?;
    }
    if history {
        result.history = db.import_history(&hist).map_err(|e| e.to_string())?;
    }
    if passwords && id == "firefox" {
        match read_firefox_logins(&dir, primary_password.as_deref().unwrap_or("")) {
            Ok(logins) => result.passwords = save_logins(&app, &logins),
            Err(nss::NssError::NeedPassword) => result.needs_primary_password = true,
            Err(nss::NssError::Unsupported(what)) => return Err(format!("This Firefox profile uses an unsupported {what}.")),
            Err(nss::NssError::Corrupt) => return Err("Firefox's password files couldn't be read.".into()),
        }
    }
    let _ = app.emit("bookmarks:changed", ());
    Ok(result)
}

/// Asks for a password CSV exported from Chrome, Edge or Firefox and saves its logins.
#[tauri::command]
pub async fn import_password_csv(app: AppHandle) -> Result<Option<usize>, String> {
    use tauri_plugin_dialog::DialogExt;
    let Some(file) = app.dialog().file().add_filter("Passwords (CSV)", &["csv"]).blocking_pick_file() else {
        return Ok(None);
    };
    let path = file.into_path().map_err(|e| e.to_string())?;
    let text = std::fs::read_to_string(&path).map_err(|e| e.to_string())?;
    let logins = parse_password_csv(&text);
    Ok(Some(save_logins(&app, &logins)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chrome_times() {
        assert_eq!(chrome_time_to_ms(13_350_000_000_000_000), 1_705_526_400_000);
        assert_eq!(chrome_time_to_ms(0), 0);
    }

    #[test]
    fn chromium_bookmarks_flatten_folders() {
        let json = r#"{"roots":{"bookmark_bar":{"type":"folder","children":[
            {"type":"url","name":"Rust","url":"https://rust-lang.org/"},
            {"type":"folder","name":"Dev","children":[{"type":"url","name":"Docs","url":"https://docs.rs/"}]},
            {"type":"url","name":"JS","url":"javascript:alert(1)"}]},
            "other":{"type":"folder","children":[{"type":"url","name":"Ex","url":"http://example.com/"}]}}}"#;
        let b = parse_chromium_bookmarks(json);
        assert_eq!(b.iter().map(|b| b.url.as_str()).collect::<Vec<_>>(), ["https://rust-lang.org/", "https://docs.rs/", "http://example.com/"]);
        assert!(parse_chromium_bookmarks("not json").is_empty());
    }

    #[test]
    fn chromium_history_reads_a_copy() {
        let dir = tempfile::tempdir().unwrap();
        let f = dir.path().join("History");
        let c = rusqlite::Connection::open(&f).unwrap();
        c.execute_batch(
            "CREATE TABLE urls (url TEXT, title TEXT, visit_count INT, last_visit_time INT, hidden INT);
             INSERT INTO urls VALUES ('https://a.com/', 'A', 3, 13350000000000000, 0);
             INSERT INTO urls VALUES ('https://hidden.com/', 'H', 1, 1, 1);
             INSERT INTO urls VALUES ('chrome://settings', 'S', 1, 1, 0);",
        )
        .unwrap();
        let h = read_chromium_history(&f).unwrap();
        assert_eq!(h, [ImportedHistory { url: "https://a.com/".into(), title: "A".into(), visits: 3, last_ms: 1_705_526_400_000 }]);
    }

    #[test]
    fn password_csv_from_chrome_and_firefox() {
        let chrome = "name,url,username,password,note\nex,https://example.com/login,ann,pw1,\nbad,notaurl,bob,pw2,\nempty,https://x.com/,carl,,\n";
        assert_eq!(
            parse_password_csv(chrome),
            [ImportedLogin { origin: "https://example.com".into(), username: "ann".into(), password: "pw1".into() }]
        );
        let firefox = "\"url\",\"username\",\"password\",\"httpRealm\"\n\"https://a.org\",\"z\",\"p,with,commas\",\"\"\n";
        assert_eq!(parse_password_csv(firefox)[0].password, "p,with,commas");
        assert!(parse_password_csv("foo,bar\n1,2\n").is_empty());
    }

    #[test]
    fn firefox_profile_from_ini() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(
            dir.path().join("profiles.ini"),
            "[Profile0]\nName=default\nIsRelative=1\nPath=Profiles/abc.default\n\n[Install308046B0AF4A39CB]\nDefault=Profiles/xyz.default-release\nLocked=1\n",
        )
        .unwrap();
        assert_eq!(firefox_profile(dir.path()).unwrap(), dir.path().join("Profiles\\xyz.default-release"));
        std::fs::write(dir.path().join("profiles.ini"), "[Profile0]\nIsRelative=1\nPath=Profiles/a\n[Profile1]\nIsRelative=1\nPath=Profiles/b\nDefault=1\n").unwrap();
        assert_eq!(firefox_profile(dir.path()).unwrap(), dir.path().join("Profiles\\b"));
    }

    #[test]
    fn firefox_places_and_logins() {
        let dir = tempfile::tempdir().unwrap();
        let c = rusqlite::Connection::open(dir.path().join("places.sqlite")).unwrap();
        c.execute_batch(
            "CREATE TABLE moz_places (id INTEGER PRIMARY KEY, url TEXT, title TEXT, visit_count INT, last_visit_date INT);
             CREATE TABLE moz_bookmarks (id INTEGER PRIMARY KEY, type INT, fk INT, parent INT, position INT, title TEXT);
             INSERT INTO moz_places VALUES (1, 'https://mozilla.org/', 'Mozilla', 4, 1705526400000000);
             INSERT INTO moz_places VALUES (2, 'place:sort=8', NULL, 0, NULL);
             INSERT INTO moz_bookmarks VALUES (1, 1, 1, 0, 0, 'Moz');
             INSERT INTO moz_bookmarks VALUES (2, 1, 2, 0, 1, 'Recent');",
        )
        .unwrap();
        drop(c);
        let (b, h) = read_firefox_places(dir.path()).unwrap();
        assert_eq!(b, [ImportedBookmark { url: "https://mozilla.org/".into(), title: "Moz".into() }]);
        assert_eq!(h[0].last_ms, 1_705_526_400_000);

        let master = [8u8; 32];
        nss::testing::key4(&dir.path().join("key4.db"), "", &master);
        let logins = format!(
            r#"{{"logins":[{{"hostname":"https://mozilla.org","encryptedUsername":"{}","encryptedPassword":"{}"}}]}}"#,
            nss::testing::field("ann", &master),
            nss::testing::field("fox-pass", &master)
        );
        std::fs::write(dir.path().join("logins.json"), logins).unwrap();
        assert_eq!(
            read_firefox_logins(dir.path(), "").unwrap(),
            [ImportedLogin { origin: "https://mozilla.org".into(), username: "ann".into(), password: "fox-pass".into() }]
        );
    }
}
