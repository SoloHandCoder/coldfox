use super::{now_ms, Db, Result};
use rusqlite::{params, OptionalExtension};
use serde::Serialize;

/// A saved login without its password.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Login {
    pub id: i64,
    pub origin: String,
    pub username: String,
    pub used_at: i64,
}

fn row(r: &rusqlite::Row) -> rusqlite::Result<Login> {
    Ok(Login { id: r.get(0)?, origin: r.get(1)?, username: r.get(2)?, used_at: r.get(3)? })
}

impl Db {
    /// Saves (or updates the password of) `username` at `origin`.
    pub fn save_login(&self, origin: &str, username: &str, secret: &[u8]) -> Result<i64> {
        let now = now_ms();
        let conn = self.conn();
        conn.execute(
            "INSERT INTO logins (origin, username, secret, created_at, used_at) VALUES (?1, ?2, ?3, ?4, ?4)
             ON CONFLICT(origin, username) DO UPDATE SET secret = ?3, used_at = ?4",
            params![origin, username, secret, now],
        )?;
        Ok(conn.query_row("SELECT id FROM logins WHERE origin = ?1 AND username = ?2", params![origin, username], |r| r.get(0))?)
    }

    pub fn logins_for(&self, origin: &str) -> Result<Vec<Login>> {
        let conn = self.conn();
        let mut st = conn.prepare("SELECT id, origin, username, used_at FROM logins WHERE origin = ?1 ORDER BY used_at DESC")?;
        let rows = st.query_map([origin], row)?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    pub fn all_logins(&self) -> Result<Vec<Login>> {
        let conn = self.conn();
        let mut st = conn.prepare("SELECT id, origin, username, used_at FROM logins ORDER BY origin, username")?;
        let rows = st.query_map([], row)?.collect::<rusqlite::Result<_>>()?;
        Ok(rows)
    }

    /// The login and its encrypted password.
    pub fn login_secret(&self, id: i64) -> Result<Option<(Login, Vec<u8>)>> {
        Ok(self
            .conn()
            .query_row("SELECT id, origin, username, used_at, secret FROM logins WHERE id = ?1", [id], |r| {
                Ok((row(r)?, r.get(4)?))
            })
            .optional()?)
    }

    pub fn has_login(&self, origin: &str, username: &str) -> Result<bool> {
        Ok(self
            .conn()
            .query_row("SELECT 1 FROM logins WHERE origin = ?1 AND username = ?2", params![origin, username], |_| Ok(()))
            .optional()?
            .is_some())
    }

    pub fn update_login(&self, id: i64, username: &str, secret: Option<&[u8]>) -> Result<()> {
        let conn = self.conn();
        conn.execute("UPDATE logins SET username = ?2 WHERE id = ?1", params![id, username])?;
        if let Some(s) = secret {
            conn.execute("UPDATE logins SET secret = ?2 WHERE id = ?1", params![id, s])?;
        }
        Ok(())
    }

    pub fn delete_login(&self, id: i64) -> Result<()> {
        self.conn().execute("DELETE FROM logins WHERE id = ?1", [id])?;
        self.flush_log();
        Ok(())
    }

    pub fn touch_login(&self, id: i64) -> Result<()> {
        self.conn().execute("UPDATE logins SET used_at = ?2 WHERE id = ?1", params![id, now_ms()])?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use crate::db::Db;

    #[test]
    fn save_update_and_scope_by_origin() {
        let db = Db::open_in_memory().unwrap();
        let a = db.save_login("https://a.com", "ann", b"s1").unwrap();
        db.save_login("https://b.com", "ann", b"s2").unwrap();
        let again = db.save_login("https://a.com", "ann", b"s3").unwrap();
        assert_eq!(a, again, "same site + username updates");
        let at_a = db.logins_for("https://a.com").unwrap();
        assert_eq!(at_a.len(), 1);
        assert_eq!(db.login_secret(a).unwrap().unwrap().1, b"s3");
        assert!(db.logins_for("https://evil.a.com").unwrap().is_empty());
        assert!(db.has_login("https://a.com", "ann").unwrap());
        assert_eq!(db.all_logins().unwrap().len(), 2);
    }

    #[test]
    fn edit_and_delete() {
        let db = Db::open_in_memory().unwrap();
        let id = db.save_login("https://a.com", "ann", b"s1").unwrap();
        db.update_login(id, "anna", None).unwrap();
        let (l, s) = db.login_secret(id).unwrap().unwrap();
        assert_eq!((l.username.as_str(), s.as_slice()), ("anna", &b"s1"[..]));
        db.update_login(id, "anna", Some(b"s9")).unwrap();
        assert_eq!(db.login_secret(id).unwrap().unwrap().1, b"s9");
        db.delete_login(id).unwrap();
        assert!(db.login_secret(id).unwrap().is_none());
    }
}
