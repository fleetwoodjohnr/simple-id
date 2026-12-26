#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
mod search;
mod sources;
mod store;
mod update;
mod updater;

use serde_json::{Value, json};
use std::{
    io::Write,
    sync::{Mutex, MutexGuard},
    time::{Duration, Instant},
};
use store::{R, Session};
use tauri::{AppHandle, Manager, State, ipc::Channel};
use tauri_plugin_dialog::DialogExt;
use tauri_plugin_opener::OpenerExt;

#[derive(Default)]
struct Work(Mutex<Option<Session>>);
/// One search at a time, so that a double click cannot double the requests sent to each source.
#[derive(Default)]
struct Searching(tauri::async_runtime::Mutex<()>);

const LOCK: &str = "Workspace locked";
const IDLE: Duration = Duration::from_secs(600);
const KEYS: [&str; 5] = [
    "courtlistener",
    "fec",
    "tavily",
    "enformion_name",
    "enformion_password",
];

fn dir(app: &AppHandle) -> R<std::path::PathBuf> {
    app.path()
        .app_local_data_dir()
        .map_err(|_| "Storage unavailable".into())
}

/// Drops an idle session, then checks the token.
fn session<'a>(w: &'a Work, token: &str) -> R<MutexGuard<'a, Option<Session>>> {
    let mut guard = w.0.lock().map_err(|_| LOCK)?;
    if guard.as_ref().is_some_and(|s| s.touched.elapsed() >= IDLE) {
        *guard = None;
    }
    if guard.as_ref().is_none_or(|s| s.token != token) {
        return Err(LOCK.into());
    }
    Ok(guard)
}

/// Runs `f` on the unlocked session and counts it as activity.
fn with<T>(w: &Work, token: &str, f: impl FnOnce(&Session) -> R<T>) -> R<T> {
    let mut guard = session(w, token)?;
    let s = guard.as_mut().ok_or(LOCK)?;
    s.touched = Instant::now();
    f(s)
}

pub fn lock_session(app: &AppHandle) {
    if let Ok(mut g) = app.state::<Work>().0.lock() {
        *g = None;
    }
}

#[tauri::command]
fn initialized(app: AppHandle) -> R<bool> {
    Ok(dir(&app)?.join(store::KEY_FILE).exists())
}

#[tauri::command]
async fn unlock(app: AppHandle, password: String, create: bool) -> R<Value> {
    let path = dir(&app)?;
    let password = zeroize::Zeroizing::new(password);
    let (s, recovery) =
        tauri::async_runtime::spawn_blocking(move || Session::unlock(&path, &password, create))
            .await
            .map_err(|_| LOCK)??;
    let view = json!({"token": s.token, "recovery": recovery});
    *app.state::<Work>().0.lock().map_err(|_| LOCK)? = Some(s);
    Ok(view)
}

#[tauri::command]
fn lock(app: AppHandle) {
    lock_session(&app);
}

#[tauri::command]
fn touch(w: State<Work>, token: String) -> R<()> {
    with(&w, &token, |_| Ok(()))
}

#[tauri::command]
fn report_list(w: State<Work>, token: String) -> R<Vec<Value>> {
    with(&w, &token, Session::list)
}

#[tauri::command]
fn report_get(w: State<Work>, token: String, id: String) -> R<Value> {
    with(&w, &token, |s| s.get(&id))
}

#[tauri::command]
fn report_save(w: State<Work>, token: String, id: String, name: String, body: Value) -> R<String> {
    with(&w, &token, |s| s.save(&id, &name, &body))
}

#[tauri::command]
fn report_delete(w: State<Work>, token: String, id: String) -> R<()> {
    with(&w, &token, |s| s.delete(&id))
}

/// Which API keys are set. The keys themselves never go back to the window.
#[tauri::command]
fn key_status(w: State<Work>, token: String) -> R<Value> {
    with(&w, &token, |s| {
        let mut out = json!({});
        for name in KEYS {
            out[name] = json!(!s.config(name)?.is_empty());
        }
        Ok(out)
    })
}

#[tauri::command]
fn key_set(w: State<Work>, token: String, name: String, value: String) -> R<()> {
    let value = value.trim();
    if !KEYS.contains(&name.as_str())
        || value.len() > 200
        || !value.chars().all(|c| c.is_ascii_graphic())
    {
        return Err("That does not look like an API key.".into());
    }
    with(&w, &token, |s| s.set_config(&name, value))
}

#[tauri::command]
fn source_list() -> &'static [sources::Source] {
    sources::SOURCES
}

#[tauri::command]
async fn search(
    app: AppHandle,
    token: String,
    query: search::Query,
    on_event: Channel<search::Event>,
) -> R<()> {
    let query = query.checked()?;
    let cache = app
        .path()
        .app_cache_dir()
        .map_err(|_| "Storage unavailable")?;
    let keys = with(&app.state::<Work>(), &token, |s| {
        Ok(sources::Keys {
            courtlistener: s.config("courtlistener")?,
            fec: s.config("fec")?,
            tavily: s.config("tavily")?,
            enformion_name: s.config("enformion_name")?,
            enformion_password: s.config("enformion_password")?,
        })
    })?;
    let searching = app.state::<Searching>();
    let _one = searching
        .0
        .try_lock()
        .map_err(|_| "A search is already running.")?;
    let ctx = sources::Ctx::new(cache, keys)?;
    search::run(&ctx, &query, |event| {
        // Results are not delivered once the workspace has locked.
        if session(&app.state::<Work>(), &token).is_ok() {
            let _ = on_event.send(event);
        }
    })
    .await;
    Ok(())
}

/// Creates a file only its owner can read, never replacing one that is there.
fn new_file(path: &std::path::Path) -> std::io::Result<std::fs::File> {
    let mut options = std::fs::OpenOptions::new();
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.write(true).create_new(true).open(path)
}

/// Saves an export to a new file the person chooses.
#[tauri::command]
async fn export(app: AppHandle, token: String, ext: String, bytes: Vec<u8>) -> R<()> {
    let w = app.state::<Work>();
    drop(session(&w, &token)?);
    if !matches!(ext.as_str(), "pdf" | "html" | "json") || bytes.len() > 25_000_000 {
        return Err("Unsupported export".into());
    }
    let path = app
        .dialog()
        .file()
        .set_file_name(format!("Simple ID report.{ext}"))
        .blocking_save_file()
        .ok_or("Cancelled")?
        .into_path()
        .map_err(|_| "Invalid path")?;
    if path.extension().and_then(|v| v.to_str()) != Some(ext.as_str()) {
        return Err("Keep the chosen extension.".into());
    }
    let _guard = session(&w, &token)?;
    let mut f = new_file(&path).map_err(|_| "Choose a new filename in a writable folder.")?;
    f.write_all(&bytes)
        .and_then(|()| f.sync_all())
        .map_err(|_| "Export failed".into())
}

fn web_address(url: &str) -> bool {
    url.len() <= 4000
        && reqwest::Url::parse(url)
            .is_ok_and(|u| matches!(u.scheme(), "http" | "https") && u.host().is_some())
}

/// Opens a link in the browser. Addresses come from providers, so only web ones are opened.
#[tauri::command]
fn open_url(app: AppHandle, url: String) -> R<()> {
    if !web_address(&url) {
        return Err("Only web addresses can be opened.".into());
    }
    app.opener()
        .open_url(url, None::<&str>)
        .map_err(|_| "Couldn't open the browser.".into())
}

fn main() {
    tauri::Builder::default()
        .plugin(tauri_plugin_single_instance::init(|app, _, _| {
            if let Some(w) = app.get_webview_window("main") {
                let _ = w.set_focus();
            }
        }))
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(Work::default())
        .manage(Searching::default())
        .manage(updater::Pending::default())
        .setup(|app| {
            let a = app.handle().clone();
            std::thread::spawn(move || {
                loop {
                    std::thread::sleep(Duration::from_secs(2));
                    // Locks an idle session even when the window sends nothing.
                    let _ = session(&a.state::<Work>(), "").is_ok();
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            initialized,
            unlock,
            lock,
            touch,
            report_list,
            report_get,
            report_save,
            report_delete,
            key_status,
            key_set,
            source_list,
            search,
            export,
            open_url,
            updater::update_info,
            updater::update_automatic,
            updater::update_check,
            updater::update_install,
        ])
        .run(tauri::generate_context!())
        .expect("Desktop initialization failed");
}

#[cfg(test)]
mod tests {
    #[test]
    fn an_export_is_written_and_never_replaces_a_file() {
        use std::io::Write;
        let path = std::env::temp_dir().join(format!("simple-id-export-{}", std::process::id()));
        super::new_file(&path)
            .unwrap()
            .write_all(b"report")
            .unwrap();
        assert!(super::new_file(&path).is_err());
        assert_eq!(std::fs::read(&path).unwrap(), b"report");
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn only_web_addresses_open() {
        assert!(super::web_address("https://example.com/a?b=1"));
        for bad in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "smb://host/x",
            "not a url",
        ] {
            assert!(!super::web_address(bad), "{bad}");
        }
    }
}
