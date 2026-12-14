#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod package;
mod sources;
mod store;
use serde_json::{Value, json};
use std::{
    io::Write,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};
use store::{R, Session};
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;

#[derive(Default)]
struct Work(Mutex<Option<Session>>);
const LOCK: &str = "Workspace locked";
fn dir(app: &AppHandle) -> R<std::path::PathBuf> {
    app.path()
        .app_local_data_dir()
        .map_err(|_| "Storage unavailable")
}
fn session<'a>(w: &'a Work, token: &str) -> R<MutexGuard<'a, Option<Session>>> {
    let mut guard = w.0.lock().map_err(|_| LOCK)?;
    if guard
        .as_ref()
        .is_some_and(|s| s.touched.elapsed() >= Duration::from_secs(600))
    {
        *guard = None;
    }
    if guard.as_ref().is_none_or(|s| s.token != token) {
        return Err(LOCK);
    }
    Ok(guard)
}
#[tauri::command]
fn initialized(app: AppHandle) -> R<bool> {
    Ok(dir(&app)?.join("keys").exists())
}
#[tauri::command]
async fn unlock(app: AppHandle, password: String, create: bool) -> R<Value> {
    let path = dir(&app)?;
    let password = zeroize::Zeroizing::new(password);
    let (s, recovery) =
        tauri::async_runtime::spawn_blocking(move || Session::unlock(&path, &password, create))
            .await
            .map_err(|_| LOCK)??;
    let mut view = s.snapshot()?;
    view["recovery"] = json!(recovery);
    *app.state::<Work>().0.lock().map_err(|_| LOCK)? = Some(s);
    Ok(view)
}
#[tauri::command]
fn lock(w: State<Work>) {
    if let Ok(mut g) = w.0.lock() {
        *g = None
    }
}
#[tauri::command]
async fn action(app: AppHandle, token: String, case: String, op: String, data: Value) -> R<Value> {
    let w = app.state::<Work>();
    let get = |k: &str| data[k].as_str().unwrap_or("").trim();
    let fetched = if op == "lookup" {
        {
            let guard = session(&w, &token)?;
            if guard
                .as_ref()
                .and_then(|s| s.active.as_ref())
                .is_none_or(|(id, _)| id != &case)
                || data["organization"] != true
            {
                return Err("Confirm organization research first.");
            }
        }
        Some(sources::lookup(get("provider"), get("identifier"), get("contact")).await?)
    } else {
        None
    };
    let mut guard = session(&w, &token)?;
    let s = guard.as_mut().ok_or(LOCK)?;
    s.touched = Instant::now();
    let dir = dir(&app)?;
    match op.as_str() {
        "create" => {
            s.create(&dir, get("name"), get("purpose"))?;
        }
        "select" => s.select(&dir, get("id"))?,
        "archive" => s.archive(get("id"))?,
        "touch" => return Ok(Value::Null),
        "lookup" => s.append(&case, "source", fetched.ok_or("No result")?)?,
        "manual" | "note" | "link" | "review" | "task" => {
            if get("text").is_empty() {
                return Err("Details required.");
            }
            s.append(&case, &op, data)?
        }
        _ => return Err("Unsupported action"),
    }
    s.snapshot()
}
#[tauri::command]
async fn export(app: AppHandle, token: String, ext: String, bytes: Vec<u8>) -> R<()> {
    let w = app.state::<Work>();
    drop(session(&w, &token)?);
    if !matches!(
        ext.as_str(),
        "pdf" | "docx" | "md" | "csv" | "html" | "json" | "png" | "svg"
    ) || bytes.len() > 25000000
    {
        return Err("Unsupported export");
    }
    let path = app
        .dialog()
        .file()
        .set_file_name(format!("Report.{ext}"))
        .blocking_save_file()
        .ok_or("Cancelled")?
        .into_path()
        .map_err(|_| "Invalid path")?;
    if path.extension().and_then(|v| v.to_str()) != Some(ext.as_str()) {
        return Err("Keep the chosen extension.");
    }
    let _guard = session(&w, &token)?;
    let mut options = std::fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut f = options
        .create_new(true)
        .open(path)
        .map_err(|_| "Choose a new filename in a writable directory.")?;
    f.write_all(&bytes)
        .and_then(|_| f.sync_all())
        .map_err(|_| "Export failed")
}
fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .manage(Work::default())
        .setup(|app| {
            let a = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(2));
                    let _ = session(&a.state::<Work>(), "").is_ok();
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            initialized,
            package::package_case,
            unlock,
            lock,
            action,
            export
        ])
        .run(tauri::generate_context!())
        .expect("Desktop initialization failed");
}
