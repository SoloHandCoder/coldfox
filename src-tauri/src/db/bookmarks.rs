use super::{Db, Result};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Bookmark {
    pub id: i64,
    pub url: String,
    pub title: String,
    pub folder: Option<String>,
    pub created_at: i64,
    pub position: i64,
}

const COLS: &str = "id, url, title, folder, created_at, position";

fn row(r: &rusqlite::Row) -> rusqlite::Result<Bookmark> {
    Ok(Bookmark {
        id: r.get(0)?,
        url: r.get(1)?,
        title: r.get(2)?,
        folder: r.get(3)?,
        created_at: r.get(4)?,
        position: r.get(5)?,
    })
}

pub fn now_ms() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as i64)
        .unwrap_or(0)
}

impl Db {
    pub fn add_bookmark(&self, url: &str, title: &str) -> Result<Bookmark> {
        let conn = self.conn();
        let position: i64 =
            conn.query_row("SELECT COALESCE(MAX(position), -1) + 1 FROM bookmarks", [], |r| r.get(0))?;
        conn.execute(
            "INSERT INTO bookmarks (url, title, folder, created_at, position) VALUES (?1, ?2, NULL, ?3, ?4)",
            params![url, title, now_ms(), position],
        )?;
        let id = conn.last_insert_rowid();
        Ok(conn.query_row(&format!("SELECT {COLS} FROM bookmarks WHERE id = ?1"), [id], row)?)
    }

    pub fn remove_bookmark(&self, id: i64) -> Result<()> {
        self.conn().execute("DELETE FROM bookmarks WHERE id = ?1", [id])?;
        Ok(())
    }

    pub fn bookmark_for_url(&self, url: &str) -> Result<Option<Bookmark>> {
        Ok(self
            .conn()
            .query_row(&format!("SELECT {COLS} FROM bookmarks WHERE url = ?1 LIMIT 1"), [url], row)
            .optional()?)
    }

    pub fn list_bookmarks(&self) -> Result<Vec<Bookmark>> {
        let conn = self.conn();
        let mut stmt = conn.prepare(&format!("SELECT {COLS} FROM bookmarks ORDER BY position"))?;
        let rows = stmt.query_map([], row)?.collect::<rusqlite::Result<Vec<_>>>()?;
        Ok(rows)
    }

    pub fn rename_bookmark(&self, id: i64, title: &str) -> Result<()> {
        self.conn().execute("UPDATE bookmarks SET title = ?2 WHERE id = ?1", params![id, title])?;
        Ok(())
    }
}

impl Db {
    /// Adds imported bookmarks that aren't bookmarked yet. Returns how many.
    pub fn import_bookmarks(&self, items: &[crate::import::ImportedBookmark]) -> Result<usize> {
        let mut n = 0;
        for b in items {
            if self.bookmark_for_url(&b.url)?.is_none() {
                self.add_bookmark(&b.url, &b.title)?;
                n += 1;
            }
        }
        Ok(n)
    }
}
