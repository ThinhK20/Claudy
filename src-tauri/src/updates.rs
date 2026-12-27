//! In-app updates: ask GitHub whether a newer release has been published,
//! then download and install it.
//!
//! The release workflow signs each installer and publishes a `latest.json` with
//! it. GitHub's `releases/latest` ignores drafts, so nothing is offered until
//! the draft release is published by hand.

use serde::Serialize;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::{Update, UpdaterExt};

use crate::{download, startup};

const PROGRESS_EVENT: &str = "update-progress";
const RELEASE_URL: &str = "https://github.com/ThinhK20/Claudy/releases/tag/v";
/// The updater has no timeout of its own, and a hung check would leave the UI
/// on "Checking…" for good.
const CHECK_TIMEOUT: Duration = Duration::from_secs(30);

#[derive(Default)]
pub struct UpdateState {
    /// What the last check found; `install_update` installs exactly this.
    found: Mutex<Option<Update>>,
    installing: AtomicBool,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AvailableUpdate {
    pub version: String,
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
struct Progress {
    downloaded: u64,
    /// `None` when the server doesn't say how big the installer is.
    total: Option<u64>,
}

/// `None` = already on the newest published release.
#[tauri::command]
pub async fn check_for_update(app: AppHandle) -> Result<Option<AvailableUpdate>, String> {
    // Installing over a `tauri dev` build would put a second Claudy on the
    // machine rather than update the one that is running.
    if cfg!(debug_assertions) {
        return Err("Updates only work in an installed copy of Claudy".into());
    }
    let updater = app
        .updater_builder()
        // Handed on to the relaunched app, after the arguments it has now.
        .installer_arg(startup::UPDATED_FLAG)
        .build()
        .map_err(|e| e.to_string())?;
    let update = tokio::time::timeout(CHECK_TIMEOUT, updater.check())
        .await
        .map_err(|_| "GitHub took too long to answer".to_string())?
        .map_err(|e| e.to_string())?;

    let available = update.as_ref().map(|u| AvailableUpdate { version: u.version.clone() });
    *app.state::<UpdateState>().found.lock().map_err(|_| "update state poisoned")? = update;
    Ok(available)
}

/// Download, verify the signature, install and restart. On success this never
/// returns: Windows closes the app so the installer can replace it.
#[tauri::command]
pub async fn install_update(app: AppHandle) -> Result<(), String> {
    let state = app.state::<UpdateState>();
    let update = state
        .found
        .lock()
        .map_err(|_| "update state poisoned")?
        .clone()
        .ok_or("Check for updates first")?;
    // The restart would throw away a half-finished model download.
    if download::any_in_progress(&app) {
        return Err("Wait for the model download to finish, then update".into());
    }
    if state.installing.swap(true, Ordering::SeqCst) {
        return Err("The update is already being installed".into());
    }

    let mut downloaded = 0u64;
    let result = update
        .download_and_install(
            |chunk, total| {
                downloaded += chunk as u64;
                let _ = app.emit_to("main", PROGRESS_EVENT, Progress { downloaded, total });
            },
            || {},
        )
        .await;
    state.installing.store(false, Ordering::SeqCst);
    result.map_err(|e| e.to_string())?;
    app.restart()
}

/// Open the GitHub page of the release the last check found.
#[tauri::command]
pub fn open_release_notes(app: AppHandle) -> Result<(), String> {
    use tauri_plugin_opener::OpenerExt;
    let version = app
        .state::<UpdateState>()
        .found
        .lock()
        .map_err(|_| "update state poisoned")?
        .as_ref()
        .map(|u| u.version.clone())
        .ok_or("Check for updates first")?;
    app.opener()
        .open_url(format!("{RELEASE_URL}{version}"), None::<&str>)
        .map_err(|e| e.to_string())
}
