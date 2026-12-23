//! Encrypted storage: one SQLCipher database holding saved reports and API keys. The database key
//! is wrapped twice, by the password and by a one-time recovery key.

use rusqlite::{Connection, OptionalExtension, params};
use serde_json::{Value, json};
use simple_vault_crypto::{Cipher, Kdf, Key, open, seal};
use std::{fs, io::Write, path::Path, time::Instant};
use zeroize::Zeroizing;

pub type R<T> = Result<T, String>;
const IO: &str = "Unable to read or write encrypted storage.";
const BAD: &str = "Incorrect password or damaged workspace.";
const CONTEXT: &[u8] = b"Simple-ID v2";
const MAX_REPORT: usize = 8 * 1024 * 1024;
pub const KEY_FILE: &str = "vault.keys";
const DB_FILE: &str = "reports.db";

fn io<E>(_: E) -> String {
    IO.into()
}

pub fn now() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .expect("UTC timestamp")
}

pub fn random() -> String {
    hex::encode(Key::random().bytes())
}

fn derive(password: &str, salt: &[u8]) -> R<Key> {
    Kdf::Argon2id {
        m_kib: 65536,
        t: 3,
        p: 4,
    }
    .derive(password.as_bytes(), salt)
    .map_err(|_| BAD.into())
}

fn wrap(password: &str, data: &[u8]) -> R<Vec<u8>> {
    let salt = Key::random();
    let key = derive(password, salt.bytes())?;
    let body = seal(Cipher::Aes256Gcm, &key, CONTEXT, data).map_err(io)?;
    Ok([salt.bytes().as_slice(), &body].concat())
}

fn unwrap_bytes(password: &str, bytes: &[u8]) -> R<Zeroizing<Vec<u8>>> {
    let (salt, body) = bytes.split_at_checked(32).ok_or(BAD)?;
    open(&derive(password, salt)?, CONTEXT, body).map_err(|_| BAD.into())
}

fn db(path: &Path, key: &Key, create: bool) -> R<Connection> {
    if !create && !path.is_file() {
        return Err(IO.into());
    }
    let c = Connection::open(path).map_err(io)?;
    let stmt = Zeroizing::new(format!(
        "PRAGMA cipher_log_level=NONE;PRAGMA key=\"x'{}'\";",
        hex::encode(key.bytes())
    ));
    c.execute_batch(&stmt).map_err(io)?;
    // Fails if this build has plain SQLite instead of SQLCipher.
    let _: String = c
        .query_row("pragma cipher_version", [], |r| r.get(0))
        .map_err(io)?;
    c.execute_batch("PRAGMA temp_store=MEMORY;PRAGMA secure_delete=ON;")
        .map_err(io)?;
    if create {
        c.execute_batch(
            "BEGIN;
             CREATE TABLE reports(id TEXT PRIMARY KEY,name TEXT NOT NULL,updated TEXT NOT NULL,body TEXT NOT NULL);
             CREATE TABLE config(key TEXT PRIMARY KEY,value TEXT NOT NULL);
             PRAGMA user_version=1;COMMIT;",
        )
        .map_err(io)?;
    }
    let v: i64 = c
        .query_row("pragma user_version", [], |r| r.get(0))
        .map_err(|_| BAD)?;
    if v != 1 {
        return Err("Unsupported database version.".into());
    }
    Ok(c)
}

pub struct Session {
    db: Connection,
    pub touched: Instant,
    pub token: String,
}

impl Session {
    pub fn unlock(dir: &Path, password: &str, create: bool) -> R<(Self, Option<String>)> {
        fs::create_dir_all(dir).map_err(io)?;
        let head = dir.join(KEY_FILE);
        let path = dir.join(DB_FILE);
        let (key, code, db) = if create {
            if password.chars().count() < 12 {
                return Err("Choose at least 12 characters.".into());
            }
            if path.exists() || head.exists() {
                return Err("Workspace already exists.".into());
            }
            let key = Key::random();
            let code = random();
            let slots = [wrap(password, key.bytes())?, wrap(&code, key.bytes())?];
            // The database first: a failure must not leave a key file without a database.
            let db = db(&path, &key, true)?;
            let mut file = fs::File::create_new(&head).map_err(io)?;
            file.write_all(&serde_json::to_vec(&slots).map_err(io)?)
                .and_then(|_| file.sync_all())
                .map_err(io)?;
            (key, Some(code), db)
        } else {
            let slots: [Vec<u8>; 2] =
                serde_json::from_slice(&fs::read(head).map_err(|_| BAD)?).map_err(|_| BAD)?;
            let raw =
                unwrap_bytes(password, &slots[0]).or_else(|_| unwrap_bytes(password, &slots[1]))?;
            let key = Key::from_slice(&raw).map_err(|_| BAD)?;
            let db = db(&path, &key, false)?;
            (key, None, db)
        };
        drop(key);
        Ok((
            Self {
                db,
                touched: Instant::now(),
                token: random(),
            },
            code,
        ))
    }

    pub fn list(&self) -> R<Vec<Value>> {
        let mut s = self
            .db
            .prepare("SELECT id,name,updated FROM reports ORDER BY updated DESC")
            .map_err(io)?;
        s.query_map([], |r| {
            Ok(json!({"id": r.get::<_, String>(0)?, "name": r.get::<_, String>(1)?, "updated": r.get::<_, String>(2)?}))
        })
        .map_err(io)?
        .collect::<Result<_, _>>()
        .map_err(io)
    }

    pub fn get(&self, id: &str) -> R<Value> {
        let body: String = self
            .db
            .query_row("SELECT body FROM reports WHERE id=?", [id], |r| r.get(0))
            .map_err(|_| "Report not found.")?;
        serde_json::from_str(&body).map_err(io)
    }

    /// Inserts when `id` is empty, replaces otherwise. Returns the id.
    pub fn save(&self, id: &str, name: &str, body: &Value) -> R<String> {
        let text = body.to_string();
        if name.trim().is_empty()
            || name.len() > 300
            || !body.is_object()
            || text.len() > MAX_REPORT
        {
            return Err("This report cannot be saved: it is unnamed or too large.".into());
        }
        let id = if id.is_empty() {
            random()
        } else {
            id.to_string()
        };
        self.db
            .execute(
                "INSERT INTO reports(id,name,updated,body) VALUES(?1,?2,?3,?4)
                 ON CONFLICT(id) DO UPDATE SET name=?2,updated=?3,body=?4",
                params![id, name, now(), text],
            )
            .map_err(io)?;
        Ok(id)
    }

    pub fn delete(&self, id: &str) -> R<()> {
        self.db
            .execute("DELETE FROM reports WHERE id=?", [id])
            .map_err(io)?;
        Ok(())
    }

    pub fn config(&self, key: &str) -> R<String> {
        Ok(self
            .db
            .query_row("SELECT value FROM config WHERE key=?", [key], |r| r.get(0))
            .optional()
            .map_err(io)?
            .unwrap_or_default())
    }

    /// An empty value removes the entry.
    pub fn set_config(&self, key: &str, value: &str) -> R<()> {
        if value.is_empty() {
            self.db.execute("DELETE FROM config WHERE key=?", [key])
        } else {
            self.db.execute(
                "INSERT INTO config(key,value) VALUES(?1,?2) ON CONFLICT(key) DO UPDATE SET value=?2",
                [key, value],
            )
        }
        .map_err(io)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lifecycle() {
        let dir = std::env::temp_dir().join(random());
        let password = "a synthetic password";
        assert!(Session::unlock(&dir, "short", true).is_err());
        let (s, code) = Session::unlock(&dir, password, true).expect("create");
        let id = s
            .save("", "Synthetic Person", &json!({"n": 1}))
            .expect("save");
        s.save(&id, "Synthetic Person", &json!({"n": 2}))
            .expect("update");
        s.set_config("fec", "synthetic-token").expect("config");
        assert_eq!(s.list().expect("list").len(), 1);
        drop(s);
        let bytes = fs::read(dir.join(DB_FILE)).expect("db");
        assert!(!bytes.starts_with(b"SQLite format"));
        let text = String::from_utf8_lossy(&bytes);
        assert!(!text.contains("Synthetic Person") && !text.contains("synthetic-token"));
        assert!(Session::unlock(&dir, "wrong password here", false).is_err());
        assert!(Session::unlock(&dir, password, true).is_err());
        for secret in [password, code.as_deref().expect("recovery key")] {
            let (s, _) = Session::unlock(&dir, secret, false).expect("unlock");
            assert_eq!(s.get(&id).expect("get")["n"], 2);
            assert_eq!(s.config("fec").expect("config"), "synthetic-token");
        }
        let (s, _) = Session::unlock(&dir, password, false).expect("unlock");
        s.set_config("fec", "").expect("unset");
        s.delete(&id).expect("delete");
        assert!(s.get(&id).is_err() && s.config("fec").expect("config").is_empty());
        fs::remove_dir_all(dir).expect("cleanup");
    }
}
