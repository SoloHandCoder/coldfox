use super::{Db, Result};
use rusqlite::OptionalExtension;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct SessionWindow {
    pub tabs: Vec<String>,
    pub active: usize,
}

impl Db {
    pub fn save_session(&self, windows: &[SessionWindow]) -> Result<()> {
        let json = serde_json::to_string(windows)?;
        self.conn().execute(
            "INSERT INTO session (id, json) VALUES (1, ?1) ON CONFLICT(id) DO UPDATE SET json = ?1",
            [json],
        )?;
        Ok(())
    }

    pub fn load_session(&self) -> Result<Vec<SessionWindow>> {
        let json: Option<String> = self
            .conn()
            .query_row("SELECT json FROM session WHERE id = 1", [], |r| r.get(0))
            .optional()?;
        Ok(json.and_then(|j| serde_json::from_str(&j).ok()).unwrap_or_default())
    }
}
