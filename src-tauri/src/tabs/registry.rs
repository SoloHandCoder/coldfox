//! Pure model of windows and tabs. No webviews here: the glue in
//! `webviews.rs` mirrors this model onto real WebView2 instances.

use serde::Serialize;
use std::collections::HashMap;

pub type TabId = String;
pub type WindowLabel = String;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum InternalPage {
    NewTab,
    History,
    Bookmarks,
    Settings,
    Passwords,
    Downloads,
    Import,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TabState {
    pub id: TabId,
    pub window: WindowLabel,
    pub url: String,
    pub title: String,
    pub favicon: Option<String>,
    pub loading: bool,
    pub can_go_back: bool,
    pub can_go_forward: bool,
    pub internal: Option<InternalPage>,
}

impl InternalPage {
    pub fn from_url(url: &str) -> Option<InternalPage> {
        let lower = url.trim().to_ascii_lowercase();
        let rest = lower.strip_prefix("coldfox://")?;
        Some(match rest.trim_end_matches('/') {
            "newtab" => InternalPage::NewTab,
            "history" => InternalPage::History,
            "bookmarks" => InternalPage::Bookmarks,
            "settings" => InternalPage::Settings,
            "passwords" => InternalPage::Passwords,
            "downloads" => InternalPage::Downloads,
            "import" => InternalPage::Import,
            _ => return None,
        })
    }

    pub fn to_url(self) -> &'static str {
        match self {
            InternalPage::NewTab => "coldfox://newtab",
            InternalPage::History => "coldfox://history",
            InternalPage::Bookmarks => "coldfox://bookmarks",
            InternalPage::Settings => "coldfox://settings",
            InternalPage::Passwords => "coldfox://passwords",
            InternalPage::Downloads => "coldfox://downloads",
            InternalPage::Import => "coldfox://import",
        }
    }
}

/// What a new tab should show.
#[derive(Debug, Clone, PartialEq)]
pub enum TabTarget {
    Url(String),
    Internal(InternalPage),
}

#[derive(Debug, PartialEq)]
pub enum CloseOutcome {
    NextActive(Option<TabId>),
    WindowEmpty,
}

#[derive(Default)]
struct WindowModel {
    private: bool,
    order: Vec<TabId>,
    active: Option<TabId>,
}

const MAX_CLOSED: usize = 25;

#[derive(Default)]
pub struct Registry {
    windows: HashMap<WindowLabel, WindowModel>,
    tabs: HashMap<TabId, TabState>,
    closed: Vec<(WindowLabel, String)>,
}

impl Registry {
    pub fn add_window(&mut self, label: &str, private: bool) {
        self.windows.insert(label.to_string(), WindowModel { private, ..Default::default() });
    }

    pub fn is_private(&self, label: &str) -> bool {
        self.windows.get(label).is_some_and(|w| w.private)
    }

    #[cfg(test)]
    pub fn has_window(&self, label: &str) -> bool {
        self.windows.contains_key(label)
    }

    pub fn create_tab(&mut self, window: &str, target: TabTarget, after: Option<&str>, activate: bool) -> TabId {
        let id = uuid::Uuid::new_v4().to_string();
        let (url, internal) = match target {
            TabTarget::Url(u) => (u, None),
            TabTarget::Internal(p) => (String::new(), Some(p)),
        };
        let title = match internal {
            Some(InternalPage::NewTab) => "New Tab",
            Some(InternalPage::History) => "History",
            Some(InternalPage::Bookmarks) => "Bookmarks",
            Some(InternalPage::Settings) => "Settings",
            Some(InternalPage::Passwords) => "Passwords",
            Some(InternalPage::Downloads) => "Downloads",
            Some(InternalPage::Import) => "Import",
            None => "",
        }
        .to_string();
        self.tabs.insert(
            id.clone(),
            TabState {
                id: id.clone(),
                window: window.to_string(),
                url,
                title,
                favicon: None,
                // Pages are created lazily: only a tab opened now starts loading.
                loading: internal.is_none() && activate,
                can_go_back: false,
                can_go_forward: false,
                internal,
            },
        );
        let w = self.windows.entry(window.to_string()).or_default();
        let index = after
            .and_then(|a| w.order.iter().position(|t| t == a))
            .map(|i| i + 1)
            .unwrap_or(w.order.len());
        w.order.insert(index, id.clone());
        if activate || w.active.is_none() {
            w.active = Some(id.clone());
        }
        id
    }

    pub fn close_tab(&mut self, id: &str) -> CloseOutcome {
        let Some(tab) = self.tabs.remove(id) else {
            return CloseOutcome::NextActive(None);
        };
        let Some(w) = self.windows.get_mut(&tab.window) else {
            return CloseOutcome::NextActive(None);
        };
        if !w.private && tab.internal.is_none() && !tab.url.is_empty() {
            self.closed.push((tab.window.clone(), tab.url.clone()));
            if self.closed.len() > MAX_CLOSED {
                self.closed.remove(0);
            }
        }
        let Some(index) = w.order.iter().position(|t| t == id) else {
            return CloseOutcome::NextActive(w.active.clone());
        };
        w.order.remove(index);
        if w.order.is_empty() {
            w.active = None;
            return CloseOutcome::WindowEmpty;
        }
        if w.active.as_deref() == Some(id) {
            let next = w.order.get(index).or_else(|| w.order.get(index - 1)).cloned();
            w.active = next;
        }
        CloseOutcome::NextActive(w.active.clone())
    }

    pub fn activate(&mut self, id: &str) {
        if let Some(tab) = self.tabs.get(id) {
            if let Some(w) = self.windows.get_mut(&tab.window) {
                w.active = Some(id.to_string());
            }
        }
    }

    pub fn active(&self, window: &str) -> Option<TabId> {
        self.windows.get(window).and_then(|w| w.active.clone())
    }

    pub fn get(&self, id: &str) -> Option<&TabState> {
        self.tabs.get(id)
    }

    pub fn tabs(&self, window: &str) -> Vec<TabState> {
        self.windows
            .get(window)
            .map(|w| w.order.iter().filter_map(|id| self.tabs.get(id).cloned()).collect())
            .unwrap_or_default()
    }

    pub fn update(&mut self, id: &str, f: impl FnOnce(&mut TabState)) {
        if let Some(t) = self.tabs.get_mut(id) {
            f(t);
        }
    }

    pub fn move_tab(&mut self, id: &str, index: usize) {
        let Some(tab) = self.tabs.get(id) else { return };
        let Some(w) = self.windows.get_mut(&tab.window) else { return };
        if let Some(from) = w.order.iter().position(|t| t == id) {
            let t = w.order.remove(from);
            let to = index.min(w.order.len());
            w.order.insert(to, t);
        }
    }

    pub fn remove_window(&mut self, label: &str) -> Vec<TabId> {
        let Some(w) = self.windows.remove(label) else { return vec![] };
        for id in &w.order {
            self.tabs.remove(id);
        }
        w.order
    }

    pub fn window_labels(&self) -> Vec<WindowLabel> {
        self.windows.keys().cloned().collect()
    }

    pub fn normal_window_count(&self) -> usize {
        self.windows.values().filter(|w| !w.private).count()
    }

    #[cfg(test)]
    pub fn private_window_count(&self) -> usize {
        self.windows.values().filter(|w| w.private).count()
    }

    pub fn pop_closed(&mut self) -> Option<(WindowLabel, String)> {
        self.closed.pop()
    }

    /// Moves a live tab into another window at `index` and makes it active
    /// there. Only between normal windows: private tabs never move.
    pub fn transfer_tab(&mut self, id: &str, to: &str, index: usize) -> Result<TransferOutcome, &'static str> {
        let from = self.tabs.get(id).ok_or("no such tab")?.window.clone();
        if from == to {
            return Err("already there");
        }
        let (src_private, dst_private) = (
            self.windows.get(&from).ok_or("no such window")?.private,
            self.windows.get(to).ok_or("no such window")?.private,
        );
        if src_private || dst_private {
            return Err("private tabs stay in their window");
        }
        let src = self.windows.get_mut(&from).expect("checked");
        let pos = src.order.iter().position(|t| t == id).ok_or("no such tab")?;
        src.order.remove(pos);
        if src.active.as_deref() == Some(id) {
            src.active = src.order.get(pos).or_else(|| pos.checked_sub(1).and_then(|p| src.order.get(p))).cloned();
        }
        let outcome = if src.order.is_empty() {
            TransferOutcome::SourceEmpty(from)
        } else {
            TransferOutcome::SourceKeeps(from)
        };
        let dst = self.windows.get_mut(to).expect("checked");
        dst.order.insert(index.min(dst.order.len()), id.to_string());
        dst.active = Some(id.to_string());
        if let Some(t) = self.tabs.get_mut(id) {
            t.window = to.to_string();
        }
        Ok(outcome)
    }
}

/// What the source window is left with after a tab moves out.
#[derive(Debug, PartialEq)]
pub enum TransferOutcome {
    SourceEmpty(WindowLabel),
    SourceKeeps(WindowLabel),
}

#[cfg(test)]
mod tests {
    use super::*;

    fn url(u: &str) -> TabTarget {
        TabTarget::Url(u.into())
    }

    fn urls(r: &Registry, w: &str) -> Vec<String> {
        r.tabs(w).into_iter().map(|t| t.url).collect()
    }

    #[test]
    fn transfer_moves_between_normal_windows() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        r.add_window("w2", false);
        let a = r.create_tab("w1", url("https://a/"), None, true);
        let b = r.create_tab("w1", url("https://b/"), None, true);
        r.create_tab("w2", url("https://c/"), None, true);
        assert_eq!(r.transfer_tab(&b, "w2", 0), Ok(TransferOutcome::SourceKeeps("w1".into())));
        assert_eq!(urls(&r, "w2"), ["https://b/", "https://c/"]);
        assert_eq!(r.active("w2").as_deref(), Some(b.as_str()));
        assert_eq!(r.get(&b).unwrap().window, "w2");
        assert_eq!(r.active("w1").as_deref(), Some(a.as_str()), "source falls back to a remaining tab");
        assert_eq!(r.transfer_tab(&a, "w2", 99), Ok(TransferOutcome::SourceEmpty("w1".into())));
        assert_eq!(urls(&r, "w2").last().map(String::as_str), Some("https://a/"));
        assert_eq!(r.transfer_tab(&a, "w2", 0), Err("already there"));
    }

    #[test]
    fn transfer_refuses_private() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        r.add_window("p1", true);
        r.add_window("p2", true);
        let n = r.create_tab("w1", url("https://a/"), None, true);
        let p = r.create_tab("p1", url("https://b/"), None, true);
        assert!(r.transfer_tab(&n, "p1", 0).is_err());
        assert!(r.transfer_tab(&p, "w1", 0).is_err());
        assert!(r.transfer_tab(&p, "p2", 0).is_err());
        assert!(r.transfer_tab(&n, "nope", 0).is_err());
    }

    #[test]
    fn background_tabs_are_not_loading() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        let a = r.create_tab("w1", TabTarget::Url("https://a/".into()), None, true);
        let b = r.create_tab("w1", TabTarget::Url("https://b/".into()), None, false);
        assert!(r.get(&a).unwrap().loading);
        assert!(!r.get(&b).unwrap().loading, "nothing loads until the tab is opened");
    }

    #[test]
    fn internal_page_urls_roundtrip() {
        for p in [
            InternalPage::NewTab,
            InternalPage::History,
            InternalPage::Bookmarks,
            InternalPage::Settings,
            InternalPage::Passwords,
            InternalPage::Downloads,
            InternalPage::Import,
        ] {
            assert_eq!(InternalPage::from_url(p.to_url()), Some(p));
        }
        assert_eq!(InternalPage::to_url(InternalPage::NewTab), "coldfox://newtab");
        assert_eq!(InternalPage::from_url("COLDFOX://History/"), Some(InternalPage::History));
        assert_eq!(InternalPage::from_url("coldfox://nope"), None);
        assert_eq!(InternalPage::from_url("https://settings"), None);
    }

    #[test]
    fn create_after_inserts_next_to_tab() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        let a = r.create_tab("w1", url("https://a/"), None, true);
        r.create_tab("w1", url("https://c/"), None, false);
        r.create_tab("w1", url("https://b/"), Some(&a), false);
        assert_eq!(urls(&r, "w1"), ["https://a/", "https://b/", "https://c/"]);
        assert_eq!(r.active("w1"), Some(a));
    }

    #[test]
    fn internal_tab_has_internal_page_and_empty_url() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        let id = r.create_tab("w1", TabTarget::Internal(InternalPage::NewTab), None, true);
        let t = r.get(&id).unwrap();
        assert_eq!(t.internal, Some(InternalPage::NewTab));
        assert_eq!(t.url, "");
        assert_eq!(t.title, "New Tab");
    }

    #[test]
    fn closing_active_tab_activates_right_then_left() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        let a = r.create_tab("w1", url("https://a/"), None, false);
        let b = r.create_tab("w1", url("https://b/"), None, true);
        let c = r.create_tab("w1", url("https://c/"), None, false);
        assert_eq!(r.close_tab(&b), CloseOutcome::NextActive(Some(c.clone())));
        assert_eq!(r.close_tab(&c), CloseOutcome::NextActive(Some(a.clone())));
        assert_eq!(r.close_tab(&a), CloseOutcome::WindowEmpty);
    }

    #[test]
    fn closing_inactive_tab_keeps_active() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        let a = r.create_tab("w1", url("https://a/"), None, true);
        let b = r.create_tab("w1", url("https://b/"), None, false);
        assert_eq!(r.close_tab(&b), CloseOutcome::NextActive(Some(a.clone())));
        assert_eq!(r.active("w1"), Some(a));
    }

    #[test]
    fn pop_closed_restores_most_recent_normal_tab() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        r.add_window("p1", true);
        let a = r.create_tab("w1", url("https://a/"), None, true);
        let b = r.create_tab("w1", url("https://b/"), None, false);
        let p = r.create_tab("p1", url("https://secret/"), None, true);
        r.close_tab(&a);
        r.close_tab(&b);
        r.close_tab(&p);
        assert_eq!(r.pop_closed(), Some(("w1".into(), "https://b/".into())));
        assert_eq!(r.pop_closed(), Some(("w1".into(), "https://a/".into())));
        assert_eq!(r.pop_closed(), None);
    }

    #[test]
    fn closed_stack_skips_internal_pages_and_caps_at_25() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        let keep = r.create_tab("w1", url("https://keep/"), None, true);
        let n = r.create_tab("w1", TabTarget::Internal(InternalPage::NewTab), None, false);
        r.close_tab(&n);
        assert_eq!(r.pop_closed(), None);
        for i in 0..30 {
            let id = r.create_tab("w1", url(&format!("https://{i}/")), None, false);
            r.close_tab(&id);
        }
        let mut count = 0;
        while r.pop_closed().is_some() {
            count += 1;
        }
        assert_eq!(count, 25);
        assert!(r.get(&keep).is_some());
    }

    #[test]
    fn move_tab_reorders() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        let a = r.create_tab("w1", url("https://a/"), None, true);
        r.create_tab("w1", url("https://b/"), None, false);
        r.create_tab("w1", url("https://c/"), None, false);
        r.move_tab(&a, 2);
        assert_eq!(urls(&r, "w1"), ["https://b/", "https://c/", "https://a/"]);
        r.move_tab(&a, 99);
        assert_eq!(urls(&r, "w1"), ["https://b/", "https://c/", "https://a/"]);
    }

    #[test]
    fn update_changes_state() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        let a = r.create_tab("w1", url("https://a/"), None, true);
        r.update(&a, |t| t.title = "Alpha".into());
        assert_eq!(r.get(&a).unwrap().title, "Alpha");
        r.update("missing", |t| t.title = "x".into());
    }

    #[test]
    fn remove_window_returns_tabs_and_updates_counts() {
        let mut r = Registry::default();
        r.add_window("w1", false);
        r.add_window("p1", true);
        let a = r.create_tab("w1", url("https://a/"), None, true);
        assert_eq!(r.normal_window_count(), 1);
        assert_eq!(r.private_window_count(), 1);
        assert!(r.is_private("p1"));
        assert_eq!(r.remove_window("w1"), vec![a.clone()]);
        assert!(r.get(&a).is_none());
        assert_eq!(r.normal_window_count(), 0);
        assert!(!r.has_window("w1"));
    }
}
