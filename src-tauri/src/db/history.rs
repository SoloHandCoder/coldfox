use super::{like_pattern, Db, Result};
use rusqlite::params;
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct HistoryEntry {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub visited_at: i64,
    pub visit_count: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum SuggestionKind {
    Bookmark,
    History,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Suggestion {
    pub url: String,
    pub title: String,
    pub kind: SuggestionKind,
}

const COLS: &str = "id, url, title, visited_at, visit_count";

fn row(r: &rusqlite::Row) -> rusqlite::Result<HistoryEntry> {
    Ok(HistoryEntry {
        id: r.get(0)?,
        url: r.get(1)?,
        title: r.get(2)?,
        visited_at: r.get(3)?,
        visit_count: r.get(4)?,
    })
}

impl Db {
    pub fn add_visit(&self, url: &str, title: &str, at_ms: i64) -> Result<()> {
        self.conn().execute(
            "INSERT INTO history (url, title, visited_at, visit_count) VALUES (?1, ?2, ?3, 1)
             ON CONFLICT(url) DO UPDATE SET
               visit_count = visit_count + 1,
               visited_at = MAX(visited_at, excluded.visited_at),
               title = CASE WHEN excluded.title = '' THEN title ELSE excluded.title END",
            params![url, title, at_ms],
        )?;
        Ok(())
    }

    pub fn update_title(&self, url: &str, title: &str) -> Result<()> {
        self.conn().execute("UPDATE history SET title = ?2 WHERE url = ?1", params![url, title])?;
        Ok(())
    }

    pub fn search_history(&self, query: &str, limit: u32) -> Result<Vec<HistoryEntry>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLS} FROM history
             WHERE ?1 = '' OR url LIKE ?2 ESCAPE '\\' OR title LIKE ?2 ESCAPE '\\'
             ORDER BY visited_at DESC LIMIT ?3"
        ))?;
        let rows = stmt
            .query_map(params![query.trim(), like_pattern(query.trim()), limit], row)?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn delete_history(&self, id: i64) -> Result<()> {
        self.conn().execute("DELETE FROM history WHERE id = ?1", [id])?;
        self.flush_log();
        Ok(())
    }

    /// Deletes entries visited at or after `since_ms`; `None` deletes everything.
    pub fn clear_history(&self, since_ms: Option<i64>) -> Result<()> {
        self.conn()
            .execute("DELETE FROM history WHERE visited_at >= ?1", [since_ms.unwrap_or(i64::MIN)])?;
        self.flush_log();
        Ok(())
    }

    pub fn top_sites(&self, limit: u32) -> Result<Vec<HistoryEntry>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!(
            "SELECT {COLS} FROM history ORDER BY visit_count DESC, visited_at DESC LIMIT ?1"
        ))?;
        let rows = stmt.query_map([limit], row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    /// Address-bar suggestions from local data only: bookmarks first, then history.
    pub fn suggest(&self, query: &str, limit: u32) -> Result<Vec<Suggestion>> {
        let q = query.trim();
        if q.is_empty() {
            return Ok(vec![]);
        }
        let pattern = like_pattern(q);
        let conn = self.conn();
        let mut out: Vec<Suggestion> = Vec::new();
        let mut stmt = conn.prepare(
            "SELECT url, title FROM bookmarks
             WHERE url LIKE ?1 ESCAPE '\\' OR title LIKE ?1 ESCAPE '\\'
             ORDER BY position LIMIT ?2",
        )?;
        for r in stmt.query_map(params![pattern, limit], |r| Ok((r.get(0)?, r.get(1)?)))? {
            let (url, title) = r?;
            out.push(Suggestion { url, title, kind: SuggestionKind::Bookmark });
        }
        let mut stmt = conn.prepare(
            "SELECT url, title FROM history
             WHERE url LIKE ?1 ESCAPE '\\' OR title LIKE ?1 ESCAPE '\\'
             ORDER BY visit_count DESC, visited_at DESC LIMIT ?2",
        )?;
        for r in stmt.query_map(params![pattern, limit], |r| Ok((r.get(0)?, r.get(1)?)))? {
            let (url, title): (String, String) = r?;
            if !out.iter().any(|s| s.url == url) {
                out.push(Suggestion { url, title, kind: SuggestionKind::History });
            }
        }
        out.truncate(limit as usize);
        Ok(out)
    }
}

impl Db {
    /// Adds imported visits: new pages are added, known pages keep the larger
    /// visit time and add up their visit counts. Returns pages added or updated.
    pub fn import_history(&self, items: &[crate::import::ImportedHistory]) -> Result<usize> {
        let mut conn = self.conn();
        let tx = conn.transaction()?;
        let mut n = 0;
        for h in items {
            n += tx.execute(
                "INSERT INTO history (url, title, visited_at, visit_count) VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(url) DO UPDATE SET visited_at = MAX(visited_at, ?3), visit_count = visit_count + ?4,
                 title = CASE WHEN title = '' THEN ?2 ELSE title END",
                rusqlite::params![h.url, h.title, h.last_ms, h.visits.max(1)],
            )?;
        }
        tx.commit()?;
        Ok(n)
    }
}
