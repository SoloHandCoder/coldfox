use super::{Db, Result};
use crate::downloads::{DownloadItem, DownloadState};
use rusqlite::{params, OptionalExtension};

fn state_str(s: &DownloadState) -> &'static str {
    match s {
        DownloadState::InProgress => "in_progress",
        DownloadState::Completed => "completed",
        DownloadState::Interrupted => "interrupted",
        DownloadState::Cancelled => "cancelled",
    }
}

impl Db {
    /// Records a finished download from a normal window.
    pub fn save_download(&self, d: &DownloadItem) -> Result<()> {
        self.conn().execute(
            "INSERT INTO downloads (id, url, path, total, received, state, started_at) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)
             ON CONFLICT(id) DO UPDATE SET received = ?5, state = ?6, total = ?4",
            params![d.id, d.url, d.path, d.total, d.received, state_str(&d.state), d.started_at],
        )?;
        Ok(())
    }

    pub fn list_downloads(&self, limit: u32) -> Result<Vec<DownloadItem>> {
        let conn = self.conn();
        let mut st = conn.prepare(
            "SELECT id, url, path, total, received, state, started_at FROM downloads ORDER BY started_at DESC LIMIT ?1",
        )?;
        let rows = st
            .query_map([limit], |r| {
                let path: String = r.get(2)?;
                let state: String = r.get(5)?;
                Ok(DownloadItem {
                    id: r.get(0)?,
                    url: r.get(1)?,
                    file_name: std::path::Path::new(&path).file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default(),
                    path,
                    total: r.get(3)?,
                    received: r.get(4)?,
                    state: match state.as_str() {
                        "completed" => DownloadState::Completed,
                        "cancelled" => DownloadState::Cancelled,
                        _ => DownloadState::Interrupted,
                    },
                    started_at: r.get(6)?,
                    window: None,
                })
            })?
            .collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn download_path(&self, id: &str) -> Result<Option<String>> {
        Ok(self.conn().query_row("SELECT path FROM downloads WHERE id = ?1", [id], |r| r.get(0)).optional()?)
    }

    pub fn clear_downloads(&self) -> Result<()> {
        self.conn().execute("DELETE FROM downloads", [])?;
        self.flush_log();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::db::Db;
    use crate::downloads::{DownloadItem, DownloadState};

    #[test]
    fn saves_lists_and_clears() {
        let db = Db::open_in_memory().unwrap();
        let mut d = DownloadItem {
            id: "a".into(),
            url: "https://x/f.zip".into(),
            file_name: "f.zip".into(),
            path: "C:/d/f.zip".into(),
            received: 10,
            total: Some(10),
            state: DownloadState::Completed,
            started_at: 5,
            window: None,
        };
        db.save_download(&d).unwrap();
        d.state = DownloadState::Cancelled;
        db.save_download(&d).unwrap();
        let l = db.list_downloads(10).unwrap();
        assert_eq!(l.len(), 1);
        assert_eq!((l[0].file_name.as_str(), &l[0].state), ("f.zip", &DownloadState::Cancelled));
        assert_eq!(db.download_path("a").unwrap().as_deref(), Some("C:/d/f.zip"));
        db.clear_downloads().unwrap();
        assert!(db.list_downloads(10).unwrap().is_empty());
    }
}
