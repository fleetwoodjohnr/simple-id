use rusqlite::{Connection, params};
use serde_json::{Value, json};
use simple_vault_crypto::{Cipher, Kdf, Key, open, seal};
use std::{fs, io::Write, path::Path, time::Instant};
use zeroize::Zeroizing;
pub type R<T> = Result<T, &'static str>;
const IO: &str = "Unable to read or write encrypted storage.";
const BAD: &str = "Incorrect password or damaged workspace.";
pub fn now() -> String {
    time::OffsetDateTime::now_utc()
        .format(&time::format_description::well_known::Rfc3339)
        .expect("UTC timestamp")
}
pub fn random() -> String {
    hex::encode(Key::random().bytes())
}
pub fn wrap(password: &str, data: &[u8]) -> R<Vec<u8>> {
    let salt = Key::random();
    let key = derive(password, salt.bytes())?;
    let body = seal(Cipher::Aes256Gcm, &key, b"Simple-ID v1", data).map_err(|_| IO)?;
    Ok([salt.bytes().as_slice(), &body].concat())
}
fn derive(password: &str, salt: &[u8]) -> R<Key> {
    Kdf::Argon2id {
        m_kib: 65536,
        t: 3,
        p: 4,
    }
    .derive(password.as_bytes(), salt)
    .map_err(|_| BAD)
}
pub fn unwrap_bytes(password: &str, bytes: &[u8]) -> R<Zeroizing<Vec<u8>>> {
    let (salt, body) = bytes.split_at_checked(32).ok_or(BAD)?;
    open(&derive(password, salt)?, b"Simple-ID v1", body).map_err(|_| BAD)
}
fn db(path: &Path, key: &Key, init: &str, create: bool) -> R<Connection> {
    if !create && !path.is_file() {
        return Err(IO);
    }
    let c = Connection::open(path).map_err(|_| IO)?;
    let stmt = Zeroizing::new(format!(
        "PRAGMA cipher_log_level=NONE;PRAGMA key=\"x'{}'\";",
        hex::encode(key.bytes())
    ));
    c.execute_batch(&stmt).map_err(|_| IO)?;
    let _: String = c
        .query_row("pragma cipher_version", [], |r| r.get(0))
        .map_err(|_| IO)?;
    c.execute_batch("PRAGMA temp_store=MEMORY;PRAGMA secure_delete=ON;PRAGMA foreign_keys=ON;")
        .map_err(|_| IO)?;
    if create {
        c.execute_batch(&format!("BEGIN;{init} PRAGMA user_version=1;COMMIT;"))
            .map_err(|_| IO)?
    }
    let v: i64 = c
        .query_row("pragma user_version", [], |r| r.get(0))
        .map_err(|_| BAD)?;
    if v != 1 {
        return Err("Unsupported database version.");
    }
    Ok(c)
}
pub struct Session {
    catalog: Connection,
    pub active: Option<(String, Connection)>,
    pub touched: Instant,
    pub token: String,
}
impl Session {
    pub fn discard_failed_import(&mut self, dir: &Path, id: &str) {
        self.active = None;
        if self
            .catalog
            .execute("DELETE FROM cases WHERE id=?", [id])
            .ok()
            == Some(1)
        {
            let _ = fs::remove_file(dir.join(id));
        }
    }
    pub fn unlock(dir: &Path, password: &str, create: bool) -> R<(Self, Option<String>)> {
        fs::create_dir_all(dir).map_err(|_| IO)?;
        let head = dir.join("keys");
        let path = dir.join("index.db");
        let (key, code) = if create {
            if password.chars().count() < 12 {
                return Err("Choose at least 12 characters.");
            }
            if path.exists() || head.exists() {
                return Err("Workspace already exists.");
            }
            let key = Key::random();
            let code = random();
            let slots = [wrap(password, key.bytes())?, wrap(&code, key.bytes())?];
            let mut file = fs::File::create_new(&head).map_err(|_| IO)?;
            file.write_all(&serde_json::to_vec(&slots).map_err(|_| IO)?)
                .and_then(|_| file.sync_all())
                .map_err(|_| IO)?;
            (key, Some(code))
        } else {
            let slots: [Vec<u8>; 2] =
                serde_json::from_slice(&fs::read(head).map_err(|_| BAD)?).map_err(|_| BAD)?;
            let raw =
                unwrap_bytes(password, &slots[0]).or_else(|_| unwrap_bytes(password, &slots[1]))?;
            (Key::from_slice(&raw).map_err(|_| BAD)?, None)
        };
        let catalog = db(
            &path,
            &key,
            "CREATE TABLE cases(id TEXT PRIMARY KEY,name TEXT,purpose TEXT,secret BLOB,archived INTEGER DEFAULT 0);",
            create,
        )?;
        Ok((
            Self {
                catalog,
                active: None,
                touched: Instant::now(),
                token: random(),
            },
            code,
        ))
    }
    pub fn create(&mut self, dir: &Path, name: &str, purpose: &str) -> R<String> {
        if name.trim().is_empty() || purpose.trim().is_empty() {
            return Err("Name and purpose required.");
        }
        let id = random();
        let key = Key::random();
        let c = db(&dir.join(&id), &key, include_str!("schema.sql"), true)?;
        self.catalog
            .execute(
                "INSERT INTO cases(id,name,purpose,secret) VALUES(?,?,?,?)",
                params![id, name, purpose, key.bytes().as_slice()],
            )
            .map_err(|_| IO)?;
        self.active = Some((id.clone(), c));
        Ok(id)
    }
    pub fn select(&mut self, dir: &Path, id: &str) -> R<()> {
        let raw: Vec<u8> = self
            .catalog
            .query_row(
                "SELECT secret FROM cases WHERE id=? AND archived=0",
                [id],
                |r| r.get(0),
            )
            .map_err(|_| IO)?;
        let key = Key::from_slice(&Zeroizing::new(raw)).map_err(|_| BAD)?;
        self.active = Some((id.into(), db(&dir.join(id), &key, "", false)?));
        Ok(())
    }
    pub fn archive(&mut self, id: &str) -> R<()> {
        self.catalog
            .execute("UPDATE cases SET archived=1-archived WHERE id=?", [id])
            .map_err(|_| IO)?;
        self.active = None;
        Ok(())
    }
    pub fn snapshot(&self) -> R<Value> {
        let mut s = self
            .catalog
            .prepare("SELECT id,name,purpose,archived FROM cases ORDER BY rowid DESC")
            .map_err(|_| IO)?;
        let cases=s.query_map([],|r|Ok(json!({"id":r.get::<_,String>(0)?,"name":r.get::<_,String>(1)?,"purpose":r.get::<_,String>(2)?,"archived":r.get::<_,bool>(3)?}))).map_err(|_|IO)?.collect::<Result<Vec<_>,_>>().map_err(|_|IO)?;
        let mut out = json!({"cases":cases,"rows":[],"token":self.token});
        if let Some((id, c)) = &self.active {
            out["active"] = json!(id);
            let mut q = c
                .prepare("SELECT id,kind,body,created FROM entries ORDER BY id DESC")
                .map_err(|_| IO)?;
            let mut rows = q.query([]).map_err(|_| IO)?;
            while let Some(r) = rows.next().map_err(|_| IO)? {
                let body: String = r.get(2).map_err(|_| IO)?;
                let mut v: Value = serde_json::from_str(&body).map_err(|_| IO)?;
                v["id"] = json!(r.get::<_, i64>(0).map_err(|_| IO)?);
                v["kind"] = json!(r.get::<_, String>(1).map_err(|_| IO)?);
                v["created"] = json!(r.get::<_, String>(3).map_err(|_| IO)?);
                out["rows"].as_array_mut().ok_or(IO)?.push(v);
            }
        }
        Ok(out)
    }
    pub fn append(&mut self, case: &str, kind: &str, body: Value) -> R<()> {
        let (_, c) = self
            .active
            .as_mut()
            .filter(|(id, _)| id == case)
            .ok_or("Select an investigation.")?;
        if !body.is_object() || body.to_string().len() > 100000 {
            return Err("Invalid record.");
        }
        if kind == "review"
            && body["confidence"] == "Verified"
            && (!body["quality"]
                .as_str()
                .is_some_and(|v| v.starts_with("A ·") || v.starts_with("B ·"))
                || body["credibility"] != "1 · Confirmed independently"
                || body["text"].as_str().is_none_or(|v| v.trim().is_empty()))
        {
            return Err(
                "Verification requires reliable evidence, independent confirmation and a written rationale.",
            );
        }
        if matches!(kind, "review" | "link") {
            let evidence = body["evidence"].as_i64().ok_or("Evidence required.")?;
            c.query_row(
                "SELECT id FROM entries WHERE id=? AND kind IN ('source','manual')",
                [evidence],
                |_| Ok(()),
            )
            .map_err(|_| "Evidence required.")?;
        }
        c.execute(
            "INSERT INTO entries(kind,body,created) VALUES(?,?,?)",
            params![kind, body.to_string(), now()],
        )
        .map_err(|_| IO)?;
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
        let (mut s, code) = Session::unlock(&dir, password, true).unwrap();
        let a = s
            .create(&dir, "Synthetic Research", "Test purpose")
            .unwrap();
        s.append(&a, "manual", json!({"text":"Synthetic Research"}))
            .unwrap();
        assert!(s.append(&a, "review", json!({"evidence":5})).is_err());
        assert!(
            s.append(&a, "review", json!({"evidence":1,"confidence":"Verified"}))
                .is_err()
        );
        s.append(&a, "review", json!({"evidence":1})).unwrap();
        let b = s.create(&dir, "Second", "Test purpose").unwrap();
        assert!(s.append(&a, "manual", json!({})).is_err());
        assert_eq!(s.snapshot().unwrap()["rows"], json!([]));
        s.archive(&b).unwrap();
        assert!(s.select(&dir, &b).is_err());
        drop(s);
        for file in [dir.join("index.db"), dir.join(&a)] {
            let bytes = fs::read(file).unwrap();
            assert!(!bytes.starts_with(b"SQLite format"));
            assert!(!String::from_utf8_lossy(&bytes).contains("Synthetic Research"));
        }
        assert!(Session::unlock(&dir, "bad", false).is_err());
        for secret in [password, code.as_deref().unwrap()] {
            let (mut s, _) = Session::unlock(&dir, secret, false).unwrap();
            s.select(&dir, &a).unwrap();
            assert_eq!(
                s.snapshot().unwrap()["rows"][1]["text"],
                "Synthetic Research"
            );
        }
        fs::remove_dir_all(dir).unwrap();
    }
}
