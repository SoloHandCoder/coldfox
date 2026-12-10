use super::*;
use crate::omnibox::SearchEngine;

fn db() -> Db {
    Db::open_in_memory().unwrap()
}

#[test]
fn settings_default_roundtrip() {
    let db = db();
    assert_eq!(db.settings().unwrap(), Settings::default());
    let mut s = Settings::default();
    s.theme = Theme::Dark;
    s.search_engine = SearchEngine::Brave;
    db.save_settings(&s).unwrap();
    assert_eq!(db.settings().unwrap(), s);
}

#[test]
fn settings_defaults_match_spec() {
    let s = Settings::default();
    assert_eq!(s.search_engine, SearchEngine::DuckDuckGo);
    assert_eq!(s.homepage, Homepage::NewTab);
    assert_eq!(s.theme, Theme::System);
    assert_eq!(s.tracking_prevention, Tracking::Strict);
    assert_eq!(s.downloads_dir, None);
    assert!(s.restore_session);
    assert!(!s.live_search_suggestions);
    assert!(!s.show_bookmarks_bar);
    assert!(s.check_for_updates);
}

#[test]
fn add_visit_upserts() {
    let db = db();
    db.add_visit("https://a.com/", "A", 1000).unwrap();
    db.add_visit("https://a.com/", "A2", 2000).unwrap();
    let all = db.search_history("", 10).unwrap();
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].visit_count, 2);
    assert_eq!(all[0].visited_at, 2000);
    assert_eq!(all[0].title, "A2");
}

#[test]
fn update_title_changes_entry() {
    let db = db();
    db.add_visit("https://a.com/", "", 1000).unwrap();
    db.update_title("https://a.com/", "Alpha").unwrap();
    assert_eq!(db.search_history("alpha", 10).unwrap().len(), 1);
}

#[test]
fn search_escapes_wildcards() {
    let db = db();
    db.add_visit("https://x.com/100%_real", "t", 1).unwrap();
    db.add_visit("https://x.com/100abc", "t", 2).unwrap();
    let r = db.search_history("100%_", 10).unwrap();
    assert_eq!(r.len(), 1);
    assert!(r[0].url.contains("100%_real"));
}

#[test]
fn search_non_latin() {
    let db = db();
    db.add_visit("https://jp.example/", "日本語のページ", 1).unwrap();
    assert_eq!(db.search_history("日本", 10).unwrap().len(), 1);
}

#[test]
fn search_orders_newest_first_and_limits() {
    let db = db();
    for i in 0..5 {
        db.add_visit(&format!("https://s{i}.com/"), "", i).unwrap();
    }
    let r = db.search_history("", 3).unwrap();
    assert_eq!(r.len(), 3);
    assert_eq!(r[0].url, "https://s4.com/");
}

#[test]
fn clear_history_since() {
    let db = db();
    db.add_visit("https://old.com/", "", 1000).unwrap();
    db.add_visit("https://new.com/", "", 5000).unwrap();
    db.clear_history(Some(3000)).unwrap();
    let r = db.search_history("", 10).unwrap();
    assert_eq!(r.len(), 1);
    assert_eq!(r[0].url, "https://old.com/");
    db.clear_history(None).unwrap();
    assert!(db.search_history("", 10).unwrap().is_empty());
}

#[test]
fn delete_history_entry() {
    let db = db();
    db.add_visit("https://a.com/", "", 1).unwrap();
    let id = db.search_history("", 1).unwrap()[0].id;
    db.delete_history(id).unwrap();
    assert!(db.search_history("", 10).unwrap().is_empty());
}

#[test]
fn top_sites_by_visit_count() {
    let db = db();
    db.add_visit("https://once.com/", "", 1).unwrap();
    for t in 0..3 {
        db.add_visit("https://often.com/", "", t).unwrap();
    }
    assert_eq!(db.top_sites(1).unwrap()[0].url, "https://often.com/");
}

#[test]
fn bookmark_crud() {
    let db = db();
    let b = db.add_bookmark("https://a.com/", "A").unwrap();
    assert_eq!(db.bookmark_for_url("https://a.com/").unwrap().unwrap().id, b.id);
    db.rename_bookmark(b.id, "Alpha").unwrap();
    assert_eq!(db.list_bookmarks().unwrap()[0].title, "Alpha");
    db.remove_bookmark(b.id).unwrap();
    assert!(db.bookmark_for_url("https://a.com/").unwrap().is_none());
}

#[test]
fn session_roundtrip() {
    let db = db();
    let s = vec![
        SessionWindow { tabs: vec!["https://a.com/".into(), "https://b.com/".into()], active: 1 },
        SessionWindow { tabs: vec!["https://c.com/".into()], active: 0 },
    ];
    db.save_session(&s).unwrap();
    assert_eq!(db.load_session().unwrap(), s);
}

#[test]
fn suggest_ranks_bookmarks_first() {
    let db = db();
    for t in 0..5 {
        db.add_visit("https://wiki.example/", "Wiki history", t).unwrap();
    }
    db.add_bookmark("https://wikipedia.org/", "Wikipedia").unwrap();
    let s = db.suggest("wiki", 8).unwrap();
    assert_eq!(s[0].kind, SuggestionKind::Bookmark);
    assert_eq!(s[0].url, "https://wikipedia.org/");
    assert_eq!(s[1].kind, SuggestionKind::History);
}

#[test]
fn suggest_skips_history_already_bookmarked() {
    let db = db();
    db.add_visit("https://a.com/", "A", 1).unwrap();
    db.add_bookmark("https://a.com/", "A").unwrap();
    assert_eq!(db.suggest("a.com", 8).unwrap().len(), 1);
}

#[test]
fn open_file_persists() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("x.db");
    {
        let db = Db::open(&path).unwrap();
        db.add_visit("https://a.com/", "", 1).unwrap();
    }
    let db = Db::open(&path).unwrap();
    assert_eq!(db.search_history("", 10).unwrap().len(), 1);
}

#[test]
fn import_merges_history_and_skips_known_bookmarks() {
    use crate::import::{ImportedBookmark, ImportedHistory};
    let db = Db::open_in_memory().unwrap();
    db.add_visit("https://a.com/", "A", 100).unwrap();
    db.add_bookmark("https://a.com/", "A").unwrap();
    let h = |u: &str, at: i64| ImportedHistory { url: u.into(), title: "T".into(), visits: 3, last_ms: at };
    assert_eq!(db.import_history(&[h("https://a.com/", 50), h("https://b.com/", 200)]).unwrap(), 2);
    let all = db.search_history("", 10).unwrap();
    let a = all.iter().find(|e| e.url == "https://a.com/").unwrap();
    assert_eq!((a.visit_count, a.visited_at, a.title.as_str()), (4, 100, "A"));
    let b = |u: &str| ImportedBookmark { url: u.into(), title: "x".into() };
    assert_eq!(db.import_bookmarks(&[b("https://a.com/"), b("https://c.com/"), b("https://c.com/")]).unwrap(), 1);
    assert_eq!(db.list_bookmarks().unwrap().len(), 2);
}

#[test]
fn deleted_rows_are_wiped_from_disk() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("t.db");
    let db = Db::open(&path).unwrap();
    db.add_visit("https://secret-site.example/", "Secret Title", 1).unwrap();
    db.clear_history(None).unwrap();
    drop(db);
    let bytes: Vec<u8> = ["", "-wal"]
        .iter()
        .filter_map(|ext| std::fs::read(format!("{}{ext}", path.display())).ok())
        .flatten()
        .collect();
    assert!(!bytes.windows(12).any(|w| w == b"Secret Title"), "cleared history must not stay readable on disk");
}
