//! History recording rules. Only normal windows, only web pages.

use crate::db::now_ms;
use crate::state::AppState;
use tauri::{AppHandle, Manager};

pub fn should_record(private: bool, url: &str) -> bool {
    !private && (url.starts_with("https://") || url.starts_with("http://"))
}

fn window_is_private(app: &AppHandle, tab: &str) -> bool {
    let state = app.state::<AppState>();
    let reg = state.reg();
    reg.get(tab).map(|t| reg.is_private(&t.window)).unwrap_or(true)
}

pub fn record_visit(app: &AppHandle, tab: &str, url: &str, title: &str) {
    if should_record(window_is_private(app, tab), url) {
        let _ = app.state::<AppState>().db.add_visit(url, title, now_ms());
    }
}

pub fn record_title(app: &AppHandle, tab: &str, url: &str, title: &str) {
    if !title.is_empty() && should_record(window_is_private(app, tab), url) {
        let _ = app.state::<AppState>().db.update_title(url, title);
    }
}

#[cfg(test)]
mod tests {
    use super::should_record;

    #[test]
    fn records_only_normal_http() {
        assert!(should_record(false, "https://a.com/"));
        assert!(should_record(false, "http://a.com/"));
        assert!(!should_record(true, "https://a.com/"));
        assert!(!should_record(false, "about:blank"));
        assert!(!should_record(false, "file:///x"));
        assert!(!should_record(false, ""));
    }
}
