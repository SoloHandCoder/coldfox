use super::{Db, Result};
use rusqlite::OptionalExtension;
use crate::omnibox::SearchEngine;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Homepage {
    #[default]
    NewTab,
    Url(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Theme {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum Tracking {
    Basic,
    Balanced,
    #[default]
    Strict,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub search_engine: SearchEngine,
    pub homepage: Homepage,
    pub theme: Theme,
    pub tracking_prevention: Tracking,
    pub downloads_dir: Option<PathBuf>,
    pub restore_session: bool,
    pub live_search_suggestions: bool,
    pub show_bookmarks_bar: bool,
    pub check_for_updates: bool,
    pub offer_passwords: bool,
    /// The "bring your bookmarks from another browser" card was shown or dismissed.
    pub import_offered: bool,
}

impl Default for Settings {
    fn default() -> Self {
        Settings {
            search_engine: SearchEngine::DuckDuckGo,
            homepage: Homepage::NewTab,
            theme: Theme::System,
            tracking_prevention: Tracking::Strict,
            downloads_dir: None,
            restore_session: true,
            live_search_suggestions: false,
            show_bookmarks_bar: false,
            check_for_updates: true,
            offer_passwords: true,
            import_offered: false,
        }
    }
}

impl Db {
    pub fn settings(&self) -> Result<Settings> {
        let conn = self.conn();
        let json: Option<String> = conn
            .query_row("SELECT json FROM settings WHERE id = 1", [], |r| r.get(0))
            .optional()?;
        // Unreadable settings fall back to defaults rather than breaking startup.
        Ok(json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default())
    }

    pub fn save_settings(&self, s: &Settings) -> Result<()> {
        let json = serde_json::to_string(s)?;
        self.conn().execute(
            "INSERT INTO settings (id, json) VALUES (1, ?1) ON CONFLICT(id) DO UPDATE SET json = ?1",
            [json],
        )?;
        Ok(())
    }
}
