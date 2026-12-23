//! Updates from GitHub releases. The signed release information is checked first (`update`); only
//! then is the file downloaded, and it must carry its own signature and match the listed hash.
//! The window has no updater permission: everything happens here.

use crate::store::{R, now};
use crate::update::{self, ReleaseMeta};
use serde::{Deserialize, Serialize};
use std::{
    path::{Path, PathBuf},
    sync::Mutex,
    time::Duration,
};
use tauri::{AppHandle, Manager, utils::config::BundleType};
use tauri_plugin_updater::{Update, UpdaterExt};

/// This copy's version. The update rehearsal builds the same source as two different versions.
pub const VERSION: &str = match option_env!("SIMPLE_ID_REHEARSAL_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

/// The rehearsal builds with its own server and throwaway key. A release build with any of those
/// overrides set does not compile.
#[cfg(not(debug_assertions))]
const _: () = assert!(
    option_env!("SIMPLE_ID_UPDATE_BASE").is_none()
        && option_env!("SIMPLE_ID_UPDATE_KEY").is_none()
        && option_env!("SIMPLE_ID_REHEARSAL_VERSION").is_none(),
    "update rehearsal overrides must not be set in a release build"
);

/// Kept outside the encrypted database so that updates are found while the app is locked.
#[derive(Serialize, Deserialize)]
#[serde(default)]
struct Prefs {
    automatic: bool,
    checked: i64,
    /// The newest release information seen: anything older is a replay.
    seen: i64,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            automatic: true,
            checked: 0,
            seen: 0,
        }
    }
}

#[derive(Default)]
pub struct Pending(Mutex<Option<(ReleaseMeta, Update)>>);

#[derive(Serialize)]
pub struct Status {
    current: &'static str,
    version: Option<String>,
    /// Why this copy will not install it by itself.
    blocked: Option<String>,
    stale: bool,
}

#[derive(Serialize)]
pub struct Info {
    current: &'static str,
    automatic: bool,
}

fn fail(what: impl std::fmt::Display) -> impl Fn(tauri_plugin_updater::Error) -> String {
    move |e| format!("{what} ({e})")
}

fn prefs_file(app: &AppHandle) -> R<PathBuf> {
    Ok(app
        .path()
        .app_local_data_dir()
        .map_err(|_| "Storage unavailable")?
        .join("update.json"))
}

fn prefs(app: &AppHandle) -> Prefs {
    prefs_file(app)
        .ok()
        .and_then(|p| std::fs::read(p).ok())
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

fn save_prefs(app: &AppHandle, prefs: &Prefs) -> R<()> {
    let path = prefs_file(app)?;
    let parent = path.parent().ok_or("Storage unavailable")?;
    std::fs::create_dir_all(parent)
        .and_then(|()| std::fs::write(&path, serde_json::to_vec(prefs)?))
        .map_err(|_| "Couldn't save the update settings".into())
}

fn base() -> String {
    option_env!("SIMPLE_ID_UPDATE_BASE").map_or_else(update::feed, str::to_string)
}

fn keys() -> Vec<&'static str> {
    match option_env!("SIMPLE_ID_UPDATE_KEY") {
        Some(key) => vec![key],
        None => update::KEYS.to_vec(),
    }
}

async fn get(url: String, limit: usize) -> R<Vec<u8>> {
    // Plain HTTP is accepted only for the update rehearsal's local server.
    let local =
        option_env!("SIMPLE_ID_UPDATE_BASE").is_some() && url.starts_with("http://127.0.0.1:");
    let response = reqwest::Client::builder()
        .https_only(!local)
        .timeout(Duration::from_secs(30))
        .user_agent(crate::sources::AGENT)
        .build()
        .map_err(|_| "Network setup failed")?
        .get(url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .map_err(|e| format!("Couldn't check for updates ({})", e.without_url()))?;
    crate::sources::read(response, limit).await
}

/// deb and rpm installs are replaced by the system's package manager, which asks for the password
/// through polkit. Not the plugin's own `rpm -U`: rpm refuses unsigned packages where signatures
/// are required (Fedora), and the download's own signature has been checked by then. Programs are
/// looked for only in system folders, never on the person's PATH, since they run as root.
fn package_command(
    kind: &BundleType,
    find: impl Fn(&str) -> Option<PathBuf>,
) -> Option<(PathBuf, PathBuf, &'static [&'static str])> {
    let commands: &[(&str, &'static [&'static str])] = match kind {
        BundleType::Rpm => &[
            ("dnf", &["install", "--nogpgcheck", "-y"]),
            (
                "zypper",
                &["--non-interactive", "install", "--allow-unsigned-rpm", "-f"],
            ),
            ("yum", &["install", "--nogpgcheck", "-y"]),
        ],
        BundleType::Deb => &[("apt-get", &["install", "-y"])],
        _ => return None,
    };
    let pkexec = find("pkexec")?;
    commands
        .iter()
        .find_map(|(program, args)| Some((pkexec.clone(), find(program)?, *args)))
}

fn system_program(name: &str) -> Option<PathBuf> {
    ["/usr/bin", "/bin", "/usr/sbin", "/sbin"]
        .iter()
        .map(|dir| Path::new(dir).join(name))
        .find(|p| p.is_file())
}

fn install_package(kind: &BundleType, file: &Path) -> R<()> {
    let (pkexec, program, args) = package_command(kind, system_program)
        .ok_or("Update Simple-ID with your package manager.")?;
    let status = std::process::Command::new(pkexec)
        .arg(program)
        .args(args)
        .arg(file)
        .status()
        .map_err(|e| format!("The update could not be installed ({e}). Nothing was changed"))?;
    match status.code() {
        Some(0) => Ok(()),
        Some(126 | 127) => Err(
            "The update was not installed: your password was not given. Nothing was changed".into(),
        ),
        _ => Err(format!(
            "The package manager could not install the update ({status}). Nothing was changed"
        )),
    }
}

fn cannot_install() -> Option<&'static str> {
    if std::env::var_os("FLATPAK_ID").is_some() {
        return Some("Flatpak keeps this app up to date: use your software center.");
    }
    match tauri::utils::platform::bundle_type() {
        Some(BundleType::AppImage | BundleType::Nsis | BundleType::Msi | BundleType::App) => None,
        Some(ref kind @ (BundleType::Deb | BundleType::Rpm))
            if package_command(kind, system_program).is_some() =>
        {
            None
        }
        _ => Some(
            "This copy cannot replace itself. Download the new version from the releases page.",
        ),
    }
}

#[tauri::command]
pub fn update_info(app: AppHandle) -> Info {
    Info {
        current: VERSION,
        automatic: prefs(&app).automatic,
    }
}

#[tauri::command]
pub fn update_automatic(app: AppHandle, on: bool) -> R<()> {
    save_prefs(
        &app,
        &Prefs {
            automatic: on,
            ..prefs(&app)
        },
    )
}

/// With `automatic`, only if the setting allows it and a day has passed.
#[tauri::command]
pub async fn update_check(app: AppHandle, automatic: bool) -> R<Option<Status>> {
    let mut saved = prefs(&app);
    let time = time::OffsetDateTime::now_utc().unix_timestamp();
    if automatic && (!saved.automatic || time - saved.checked < 86_400) {
        return Ok(None);
    }
    let base = base();
    let meta = get(format!("{base}/release-meta.json"), 64 << 10).await?;
    let signature = get(format!("{base}/release-meta.json.sig"), 4 << 10).await?;
    let (meta, signer) = update::verify(&meta, &String::from_utf8_lossy(&signature), &keys())?;
    let offer = update::evaluate(&meta, VERSION, saved.seen, time)?;
    (saved.checked, saved.seen) = (time, meta.issued);
    save_prefs(&app, &saved)?;

    let mut status = Status {
        current: VERSION,
        version: offer.version,
        blocked: offer.blocked.map(Into::into),
        stale: offer.stale,
    };
    *app.state::<Pending>().0.lock().map_err(|_| "Unavailable")? = None;
    if status.version.is_some() && status.blocked.is_none() {
        status.blocked = cannot_install().map(Into::into);
    }
    if status.version.is_some() && status.blocked.is_none() {
        let offline = "Couldn't read the update feed";
        let endpoint = format!("{base}/latest.json")
            .parse()
            .map_err(|_| "Bad update address")?;
        let found = app
            .updater_builder()
            .pubkey(keys()[signer].trim())
            .endpoints(vec![endpoint])
            .map_err(fail(offline))?
            .build()
            .map_err(fail(offline))?
            .check()
            .await
            .map_err(fail(offline))?;
        match found {
            // The feed must announce exactly what the signed information names.
            Some(found) if found.version == meta.version => {
                *app.state::<Pending>().0.lock().map_err(|_| "Unavailable")? = Some((meta, found));
            }
            _ => status.blocked = Some(
                "The update feed does not match the signed release information. Try again later."
                    .into(),
            ),
        }
    }
    Ok(Some(status))
}

#[tauri::command]
pub async fn update_install(app: AppHandle) -> R<()> {
    if let Some(why) = cannot_install() {
        return Err(why.into());
    }
    let (meta, found) = app
        .state::<Pending>()
        .0
        .lock()
        .map_err(|_| "Unavailable")?
        .clone()
        .ok_or("Check for updates first.")?;
    // Nothing is returned unless the download's own signature checks out.
    let bytes = found.download(|_, _| {}, || {}).await.map_err(fail(
        "The update could not be downloaded or is not signed by Simple-ID. Nothing was changed",
    ))?;
    let name = found
        .download_url
        .path_segments()
        .and_then(Iterator::last)
        .unwrap_or_default()
        .to_string();
    update::check_artifact(&meta, &name, &bytes)?;
    // Lock before any file is replaced.
    crate::lock_session(&app);
    let folder = prefs_file(&app)?.with_file_name("update");
    tauri::async_runtime::spawn_blocking(move || match tauri::utils::platform::bundle_type() {
        Some(kind @ (BundleType::Deb | BundleType::Rpm)) => {
            std::fs::create_dir_all(&folder).map_err(|_| "Storage unavailable")?;
            let file = folder.join(format!(
                "{}-{}",
                now().replace(':', ""),
                name.replace(['/', '\\'], "")
            ));
            std::fs::write(&file, &bytes).map_err(|_| "Storage unavailable")?;
            let installed = install_package(&kind, &file);
            let _ = std::fs::remove_file(&file);
            installed
        }
        _ => found.install(bytes).map_err(fail(
            "The update could not be installed. Nothing was changed",
        )),
    })
    .await
    .map_err(|_| "The update could not be installed.")??;
    app.restart()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn packages_are_installed_by_the_package_manager_found_in_system_folders() {
        let only = |names: &'static [&'static str]| {
            move |name: &str| {
                names
                    .contains(&name)
                    .then(|| PathBuf::from("/usr/bin").join(name))
            }
        };
        let (pkexec, program, args) =
            package_command(&BundleType::Rpm, only(&["pkexec", "zypper", "dnf"])).expect("dnf");
        assert_eq!(
            (pkexec, program, args),
            (
                "/usr/bin/pkexec".into(),
                "/usr/bin/dnf".into(),
                &["install", "--nogpgcheck", "-y"][..]
            )
        );
        assert_eq!(
            package_command(&BundleType::Deb, only(&["pkexec", "apt-get"])).map(|c| c.2),
            Some(&["install", "-y"][..])
        );
        assert!(package_command(&BundleType::Deb, only(&["pkexec", "pacman"])).is_none());
        assert!(package_command(&BundleType::Rpm, only(&["dnf"])).is_none());
        assert!(package_command(&BundleType::AppImage, only(&["pkexec", "dnf"])).is_none());
    }
}
