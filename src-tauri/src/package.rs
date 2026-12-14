use crate::{
    Work, dir, session,
    store::{R, Session, unwrap_bytes, wrap},
};
use serde_json::{Value, json};
use std::{
    fs::File,
    io::{Read, Write},
    path::Path,
};
use tauri::{AppHandle, Manager};
use tauri_plugin_dialog::DialogExt;
const INVALID: &str = "Unsupported or malformed investigation package.";
const LIMIT: usize = 16 * 1024 * 1024;
fn encode(s: &Session, password: &str) -> R<Vec<u8>> {
    let view = s.snapshot()?;
    let case = view["cases"]
        .as_array()
        .and_then(|a| a.iter().find(|c| c["id"] == view["active"]))
        .ok_or("Select a case.")?;
    let payload = json!({"format":"sidcase-1","name":case["name"],"purpose":case["purpose"],"entries":view["rows"]});
    let data = zeroize::Zeroizing::new(serde_json::to_vec(&payload).map_err(|_| INVALID)?);
    if data.len() > LIMIT - 65536 {
        return Err("Case exceeds the package size limit.");
    }
    wrap(password, &data)
}
fn restore(s: &mut Session, root: &Path, password: &str, bytes: &[u8]) -> R<()> {
    if bytes.len() > LIMIT {
        return Err(INVALID);
    }
    let data =
        unwrap_bytes(password, bytes).map_err(|_| "Incorrect package password or damaged file.")?;
    let payload: Value = serde_json::from_slice(&data).map_err(|_| INVALID)?;
    if payload["format"] != "sidcase-1" {
        return Err(INVALID);
    }
    let name = payload["name"].as_str().ok_or(INVALID)?;
    let purpose = payload["purpose"].as_str().ok_or(INVALID)?;
    let rows = payload["entries"].as_array().ok_or(INVALID)?;
    let mut evidence = std::collections::HashSet::new();
    for (i, row) in rows.iter().rev().enumerate() {
        let id = (i + 1) as u64;
        if row["id"] != id
            || !row["text"].is_string()
            || !row["created"].is_string()
            || row.to_string().len() > 110000
        {
            return Err(INVALID);
        }
        for (k, v) in row.as_object().ok_or(INVALID)? {
            if !v.is_null()
                && !v.is_string()
                && !(matches!(k.as_str(), "id" | "evidence") && v.is_u64())
            {
                return Err(INVALID);
            }
        }
        match row["kind"].as_str() {
            Some("manual" | "source") if row["name"].is_string() => {
                evidence.insert(id);
            }
            Some("review" | "link")
                if evidence.contains(&row["evidence"].as_u64().ok_or(INVALID)?) => {}
            Some("note" | "task") => {}
            _ => return Err(INVALID),
        }
    }
    let id = s.create(root, &format!("Imported · {name}"), purpose)?;
    let result = (|| -> R<()> {
        let c = &mut s.active.as_mut().ok_or(INVALID)?.1;
        let tx = c.transaction().map_err(|_| INVALID)?;
        for original in rows.iter().rev() {
            let mut row = original.clone();
            if row["kind"] == "review" && row["confidence"] == "Verified" {
                row["confidence"] = json!("Unverified");
                row["text"] = json!(format!(
                    "Imported verification requires fresh review. {}",
                    row["text"].as_str().unwrap_or_default()
                ));
            }
            tx.execute(
                "INSERT INTO entries(kind,body,created) VALUES(?,?,?)",
                rusqlite::params![
                    row["kind"].as_str(),
                    row.to_string(),
                    row["created"].as_str()
                ],
            )
            .map_err(|_| INVALID)?;
        }
        tx.commit().map_err(|_| INVALID)
    })();
    if result.is_err() {
        s.discard_failed_import(root, &id);
    }
    result
}
#[tauri::command]
pub async fn package_case(
    app: AppHandle,
    token: String,
    password: String,
    importing: bool,
) -> R<Value> {
    let password = zeroize::Zeroizing::new(password);
    if password.chars().count() < 12 {
        return Err("Choose a password with at least 12 characters.");
    }
    let w = app.state::<Work>();
    drop(session(&w, &token)?);
    let dialog = app
        .dialog()
        .file()
        .add_filter("Encrypted investigation", &["sidcase"]);
    let path = if importing {
        dialog.blocking_pick_file()
    } else {
        dialog
            .set_file_name("Investigation.sidcase")
            .blocking_save_file()
    }
    .ok_or("Cancelled")?
    .into_path()
    .map_err(|_| INVALID)?;
    if path.extension().and_then(|e| e.to_str()) != Some("sidcase") {
        return Err(INVALID);
    }
    let mut bytes = vec![];
    if importing {
        let f = File::open(&path).map_err(|_| INVALID)?;
        if !f.metadata().map_err(|_| INVALID)?.is_file() {
            return Err(INVALID);
        }
        f.take((LIMIT + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| INVALID)?;
    }
    let mut guard = session(&w, &token)?;
    let s = guard.as_mut().ok_or(INVALID)?;
    if importing {
        restore(s, &dir(&app)?, &password, &bytes)?;
    } else {
        let data = encode(s, &password)?;
        let mut f = File::create_new(path).map_err(|_| "Select a new filename.")?;
        f.write_all(&data)
            .and_then(|_| f.sync_all())
            .map_err(|_| "Backup failed.")?;
    }
    s.snapshot()
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn round_trip() {
        let dir = std::env::temp_dir().join(crate::store::random());
        let p = "test-password-only";
        let (mut s, _) = Session::unlock(&dir, p, true).unwrap();
        let id = s.create(&dir, "Example", "Test").unwrap();
        s.append(&id, "manual", json!({"name":"Synthetic","text":"Example"}))
            .unwrap();
        let mut bytes = encode(&s, p).unwrap();
        restore(&mut s, &dir, p, &bytes).unwrap();
        let v = s.snapshot().unwrap();
        assert_ne!(v["active"], id);
        assert_eq!(v["rows"][0]["name"], "Synthetic");
        *bytes.last_mut().unwrap() ^= 1;
        assert!(restore(&mut s, &dir, p, &bytes).is_err());
        drop(s);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
