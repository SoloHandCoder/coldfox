//! Coldfox's local SQLite database: settings, history, bookmarks, session.
//! Lives in the user's app-data folder; nothing here ever leaves the PC.

mod bookmarks;
mod downloads;
mod history;
mod logins;
mod migrations;
mod session;
mod settings;

pub use bookmarks::{now_ms, Bookmark};
pub use history::{HistoryEntry, Suggestion};
pub use logins::Login;
#[cfg(test)]
pub use history::SuggestionKind;
pub use session::SessionWindow;
pub use settings::{Homepage, Settings, Tracking};
#[cfg(test)]
pub use settings::Theme;

use rusqlite::Connection;
use std::path::Path;
use std::sync::{Mutex, MutexGuard};

#[derive(Debug, thiserror::Error)]
pub enum DbError {
    #[error(transparent)]
    Sql(#[from] rusqlite::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}

pub type Result<T> = std::result::Result<T, DbError>;

pub struct Db(Mutex<Connection>);

impl Db {
    pub fn open(path: &Path) -> Result<Db> {
        let conn = Connection::open(path)?;
        conn.pragma_update(None, "journal_mode", "WAL")?;
        // Deleted history, logins etc. are overwritten, not left in free pages.
        conn.pragma_update(None, "secure_delete", "ON")?;
        Self::init(conn)
    }

    #[cfg(test)]
    pub fn open_in_memory() -> Result<Db> {
        Self::init(Connection::open_in_memory()?)
    }

    fn init(conn: Connection) -> Result<Db> {
        migrations::run(&conn)?;
        Ok(Db(Mutex::new(conn)))
    }

    /// Moves the write-ahead log into the database and empties it, so data
    /// just deleted doesn't linger in the log file.
    fn flush_log(&self) {
        let _ = self.conn().query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    }

    fn conn(&self) -> MutexGuard<'_, Connection> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Escapes `%`, `_` and `\` for a `LIKE ... ESCAPE '\'` pattern.
fn like_pattern(q: &str) -> String {
    let mut s = String::from("%");
    for c in q.chars() {
        if matches!(c, '%' | '_' | '\\') {
            s.push('\\');
        }
        s.push(c);
    }
    s.push('%');
    s
}

#[cfg(test)]
mod tests;
