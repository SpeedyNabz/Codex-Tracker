//! Signed desktop updates from GitHub Releases.

use serde::Serialize;
use std::{
    sync::RwLock,
    time::{Duration, Instant},
};
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_updater::{Update, UpdaterExt};
use tokio::sync::Mutex;

const UPDATE_EVENT: &str = "tracker-update-state";
const CHECK_INTERVAL: Duration = Duration::from_secs(24 * 60 * 60);
const DOWNLOAD_PREFIX: &str = "https://github.com/SpeedyNabz/Codex-Tracker/releases/download/";

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateState {
    current_version: String,
    status: &'static str,
    version: Option<String>,
    bytes: u64,
    size: Option<u64>,
    message: Option<&'static str>,
}

pub struct Updates {
    data: RwLock<UpdateState>,
    active: Mutex<Option<Update>>,
    enabled: bool,
}

impl Updates {
    fn publish(&self, app: &AppHandle, update: impl FnOnce(&mut UpdateState)) {
        let mut state = self.data.write().unwrap();
        update(&mut state);
        let snapshot = state.clone();
        drop(state);
        let _ = app.emit(UPDATE_EVENT, snapshot);
    }

    fn stage(&self, app: &AppHandle, status: &'static str, message: Option<&'static str>) {
        self.publish(app, |state| {
            state.status = status;
            state.message = message;
        });
    }
}

pub fn start(app: &AppHandle) {
    let configured = app.config().plugins.0.get("updater").is_some_and(|config| {
        config
            .get("pubkey")
            .and_then(serde_json::Value::as_str)
            .is_some_and(|key| !key.is_empty())
    });
    let packaged = tauri::utils::platform::bundle_type().is_some();
    let enabled = configured && packaged;
    app.manage(Updates {
        data: RwLock::new(UpdateState {
            current_version: app.package_info().version.to_string(),
            status: if enabled { "idle" } else { "manual" },
            version: None,
            bytes: 0,
            size: None,
            message: None,
        }),
        active: Mutex::new(None),
        enabled,
    });
    if enabled {
        let app = app.clone();
        tauri::async_runtime::spawn(async move {
            check_release(&app, true).await;
            loop {
                tokio::time::sleep(CHECK_INTERVAL).await;
                check(&app).await;
            }
        });
    }
}

#[tauri::command]
pub fn get_update_state(updates: State<'_, Updates>) -> UpdateState {
    updates.data.read().unwrap().clone()
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle) {
    check(&app).await;
}

pub async fn check(app: &AppHandle) {
    check_release(app, false).await;
}

async fn check_release(app: &AppHandle, install_on_startup: bool) {
    let updates = app.state::<Updates>();
    if !updates.enabled {
        return;
    }
    let mut cached = if install_on_startup {
        updates.active.lock().await
    } else {
        let Ok(cached) = updates.active.try_lock() else {
            return;
        };
        cached
    };
    updates.stage(app, "checking", None);
    let builder = app
        .updater_builder()
        .timeout(Duration::from_secs(20))
        .version_comparator(|current, release| {
            release.version.pre.is_empty() && release.version > current
        });
    let result = match builder.build() {
        Ok(updater) => updater.check().await,
        Err(error) => Err(error),
    };
    match result {
        Ok(Some(candidate)) if is_expected_asset(app, &candidate) => {
            *cached = Some(candidate.clone());
            if install_on_startup {
                install(app, &updates, candidate).await;
            } else {
                updates.publish(app, |state| {
                    state.status = "available";
                    state.version = Some(candidate.version);
                    state.message = None;
                });
            }
        }
        Ok(None) => {
            *cached = None;
            updates.publish(app, |state| {
                state.status = "current";
                state.version = None;
                state.message = None;
            });
        }
        Ok(Some(_)) => {
            *cached = None;
            updates.publish(app, |state| {
                state.status = "error";
                state.version = None;
                state.message = Some("GitHub returned an unexpected update download link.");
            });
        }
        Err(error) => {
            eprintln!("Update check failed: {error}");
            updates.stage(
                app,
                "error",
                Some("Could not check GitHub Releases. Try again."),
            );
        }
    }
}

fn is_expected_asset(app: &AppHandle, candidate: &Update) -> bool {
    let release = format!("v{}/", candidate.version);
    if candidate
        .download_url
        .as_str()
        .starts_with(&format!("{DOWNLOAD_PREFIX}{release}"))
    {
        return true;
    }
    let origin = app
        .config()
        .plugins
        .0
        .get("trackerUpdateTest")
        .and_then(|config| config.get("origin"))
        .and_then(serde_json::Value::as_str);
    origin.is_some_and(|origin| {
        candidate
            .download_url
            .as_str()
            .starts_with(&format!("{origin}/releases/download/{release}"))
    })
}

#[tauri::command]
pub async fn install_update(app: AppHandle) {
    let updates = app.state::<Updates>();
    let Ok(cached) = updates.active.try_lock() else {
        return;
    };
    let Some(candidate) = cached.clone() else {
        return;
    };
    install(&app, &updates, candidate).await;
}

// Callers retain the update lock through download, verification and install.
async fn install(app: &AppHandle, updates: &Updates, mut candidate: Update) {
    candidate.timeout = Some(Duration::from_secs(300));
    updates.publish(app, |state| {
        state.status = "downloading";
        state.version = Some(candidate.version.clone());
        state.bytes = 0;
        state.size = None;
        state.message = None;
    });
    let mut bytes = 0;
    let mut last = None::<Instant>;
    let downloaded = candidate
        .download(
            |chunk, size| {
                bytes += chunk as u64;
                if last.map_or(true, |last| last.elapsed() >= Duration::from_millis(100)) {
                    updates.publish(app, |state| {
                        state.bytes = bytes;
                        state.size = size;
                    });
                    last = Some(Instant::now());
                }
            },
            || {},
        )
        .await;
    let payload = match downloaded {
        Ok(payload) => payload,
        Err(error) => {
            eprintln!("Update download or verification failed: {error}");
            updates.stage(
                app,
                "error",
                Some("Could not download or verify the update. Try again."),
            );
            return;
        }
    };
    updates.stage(app, "installing", None);
    match tauri::async_runtime::spawn_blocking(move || candidate.install(payload)).await {
        Ok(Ok(())) => app.restart(),
        result => {
            eprintln!("Update installation failed: {result:?}");
            updates.stage(
                app,
                "error",
                Some("Could not install the update. Try again."),
            );
        }
    }
}
