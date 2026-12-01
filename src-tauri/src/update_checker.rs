use parking_lot::Mutex;
use reqwest::Url;
use serde::Serialize;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_updater::UpdaterExt;
use tracing::{debug, error, info, warn};

use crate::analytics::Activity;
use crate::pill::PillStatus;
use crate::{AppRuntime, AppState, toast};

const CHECK_INTERVAL_HOURS: u64 = 6;
const INITIAL_DELAY_SECS: u64 = 30;
const AUTO_UPDATE_IDLE_MINS: u64 = 10;
const AUTO_UPDATE_POLL_SECS: u64 = 30;
const AUTO_UPDATE_IDLE_POLL_SECS: u64 = 5 * 60;
const AUTO_UPDATE_MARKER_FILE: &str = ".auto_updated";
const STABLE_UPDATE_ENDPOINT: &str =
    "https://github.com/glimpse-hq/Glimpse/releases/latest/download/latest.json";
const EVENT_UPDATE_DOWNLOAD_PROGRESS: &str = "update:download-progress";
const UPDATE_READ_TIMEOUT: Duration = Duration::from_secs(60);

// One download and install at a time; true once an update is installed and waiting to restart.
static INSTALL_LOCK: tokio::sync::Mutex<bool> = tokio::sync::Mutex::const_new(false);

#[derive(Default)]
pub struct UpdateState {
    available_version: Option<String>,
    toast_shown_this_session: bool,
}

impl UpdateState {
    pub fn set_available(&mut self, version: String) {
        self.available_version = Some(version);
    }

    pub fn is_available(&self) -> bool {
        self.available_version.is_some()
    }

    pub fn available_version(&self) -> Option<&String> {
        self.available_version.as_ref()
    }

    pub fn mark_toast_shown(&mut self) {
        self.toast_shown_this_session = true;
    }

    pub fn should_show_toast(&self) -> bool {
        self.is_available() && !self.toast_shown_this_session
    }

    pub fn clear(&mut self) {
        self.available_version = None;
        self.toast_shown_this_session = false;
    }
}

pub type SharedUpdateState = Arc<Mutex<UpdateState>>;

pub fn create_state() -> SharedUpdateState {
    Arc::new(Mutex::new(UpdateState::default()))
}

fn clear_update_state_and_emit(app: &AppHandle<AppRuntime>) {
    app.state::<AppState>().update_state().lock().clear();
    let _ = app.emit("update:cleared", ());
}

fn marker_path(app: &AppHandle<AppRuntime>) -> Option<PathBuf> {
    app.path()
        .app_data_dir()
        .ok()
        .map(|d| d.join(AUTO_UPDATE_MARKER_FILE))
}

/// `source` is `auto` or `manual`.
fn write_marker(app: &AppHandle<AppRuntime>, source: &str) -> bool {
    let Some(path) = marker_path(app) else {
        warn!("auto-update: failed to resolve restart marker path");
        return false;
    };

    if let Some(parent) = path.parent()
        && let Err(err) = std::fs::create_dir_all(parent)
    {
        warn!(
            path = %parent.display(),
            error = %err,
            "auto-update: failed to create marker directory"
        );
    }

    let contents = format!(
        "from_version={}\nsource={source}\n",
        env!("CARGO_PKG_VERSION")
    );
    if let Err(err) = std::fs::write(&path, contents) {
        error!(
            path = %path.display(),
            error = %err,
            "auto-update: failed to write restart marker"
        );
        return false;
    }

    true
}

/// Called on startup: if a marker file exists, the app was just updated.
pub fn check_post_auto_update(app: &AppHandle<AppRuntime>) {
    if let Some(path) = marker_path(app)
        && path.is_file()
    {
        let contents = std::fs::read_to_string(&path).unwrap_or_default();
        match std::fs::remove_file(&path) {
            Ok(()) => {
                let field = |key: &str| {
                    contents
                        .lines()
                        .find_map(|line| line.strip_prefix(key)?.strip_prefix('='))
                        .map(str::trim)
                };
                // Markers from before 1.2.0 hold no fields and only came from auto-update.
                let source = match field("source") {
                    Some("manual") => "manual",
                    _ => "auto",
                };
                crate::analytics::track_update_installed(
                    app,
                    field("from_version").unwrap_or_default(),
                    source,
                );
            }
            Err(err) => {
                warn!(
                    path = %path.display(),
                    error = %err,
                    "auto-update: failed to clear post-restart marker"
                );
            }
        }
    }
}

pub fn start_background_checker(app: AppHandle<AppRuntime>, state: SharedUpdateState) {
    let auto_update_app = app.clone();
    let auto_update_state = state.clone();

    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(Duration::from_secs(INITIAL_DELAY_SECS)).await;

        loop {
            if let Err(err) = check_for_update(&app, &state).await {
                warn!(error = ?err, "background update check failed");
            }
            tokio::time::sleep(Duration::from_secs(CHECK_INTERVAL_HOURS * 60 * 60)).await;
        }
    });

    tauri::async_runtime::spawn(async move {
        // Stagger after the background checker's initial delay so it has time to
        // populate `state` with any available update before the auto-update loop starts.
        tokio::time::sleep(Duration::from_secs(INITIAL_DELAY_SECS + 10)).await;
        run_auto_update_loop(auto_update_app, auto_update_state).await;
    });
}

/// Runs the auto-update loop. When enabled, the settings window is hidden, and
/// the app has been idle for 10 minutes, downloads and installs the update then
/// restarts the app silently. A marker file is written before restart so a toast
/// can be shown when the user next opens the settings window.
async fn run_auto_update_loop(app: AppHandle<AppRuntime>, state: SharedUpdateState) {
    let idle_duration = Duration::from_secs(AUTO_UPDATE_IDLE_MINS * 60);

    loop {
        if !app.state::<AppState>().is_auto_update_enabled() {
            tokio::time::sleep(Duration::from_secs(AUTO_UPDATE_IDLE_POLL_SECS)).await;
            continue;
        }

        if !state.lock().is_available() {
            tokio::time::sleep(Duration::from_secs(AUTO_UPDATE_IDLE_POLL_SECS)).await;
            continue;
        }

        tokio::time::sleep(Duration::from_secs(AUTO_UPDATE_POLL_SECS)).await;

        if is_settings_window_visible(&app) {
            continue;
        }

        if !wait_for_idle(&app, idle_duration).await {
            continue;
        }

        if !should_restart_for_auto_update(&app, &state) {
            continue;
        }

        info!("auto-update: app is idle and window hidden, downloading update");

        // A manual install is already running.
        let Ok(mut install) = INSTALL_LOCK.try_lock() else {
            continue;
        };

        match resolve_available_update(&app, "auto").await {
            Ok(Some(update)) => {
                let version = update.version.clone();
                crate::analytics::replace_activity(Activity::Idle, Activity::Updating);
                let downloaded = update.download(|_, _| {}, || {}).await;
                // Windows quits into the installer, so recheck after the download.
                let busy = {
                    let state = app.state::<AppState>();
                    !state.is_backend_idle()
                        || state.pill().status() != crate::pill::PillStatus::Idle
                        || is_settings_window_visible(&app)
                };
                if downloaded.is_ok() && busy {
                    crate::analytics::replace_activity(Activity::Updating, Activity::Idle);
                    continue;
                }
                let installed = downloaded.and_then(|bytes| update.install(bytes));
                crate::analytics::replace_activity(Activity::Updating, Activity::Idle);
                match installed {
                    Ok(()) => {
                        if !write_marker(&app, "auto") {
                            crate::analytics::track_update_failed(
                                &app,
                                "automatic",
                                "restart_marker",
                                Some(&version),
                                "storage",
                            );
                        }
                        *install = true;
                        drop(install);
                        // macOS gives the replaced binary silent mic audio until it restarts.
                        wait_until_quiet(&app, true).await;
                        state.lock().clear();
                        info!("auto-update: installed, restarting");
                        app.request_restart();
                        return;
                    }
                    Err(err) => {
                        warn!(error = %err, "auto-update: download/install failed");
                        crate::analytics::track_update_failed(
                            &app,
                            "automatic",
                            "download_install",
                            Some(&version),
                            crate::analytics::error_detail(&err.into()),
                        );
                    }
                }
            }
            Ok(None) => {}
            Err(err) => {
                warn!(error = %err, "auto-update: failed to resolve update");
                crate::analytics::track_update_failed(
                    &app,
                    "automatic",
                    "resolve",
                    None,
                    crate::analytics::error_detail(&err.into()),
                );
            }
        }
        drop(install);
        tokio::time::sleep(Duration::from_secs(CHECK_INTERVAL_HOURS * 60 * 60)).await;
    }
}

/// Returns true only if the pill stays idle for the entire `required` duration
/// while auto-update remains enabled, the backend stays idle, and the settings
/// window stays hidden throughout the wait.
async fn wait_for_idle(app: &AppHandle<AppRuntime>, required: Duration) -> bool {
    let poll = Duration::from_secs(10);
    let mut elapsed = Duration::ZERO;

    while elapsed < required {
        tokio::time::sleep(poll).await;

        let state = app.state::<AppState>();

        if state.pill().status() != PillStatus::Idle {
            return false;
        }

        if !state.is_auto_update_enabled() {
            return false;
        }

        if !state.is_backend_idle() {
            return false;
        }

        if is_settings_window_visible(app) {
            return false;
        }

        elapsed += poll;
    }

    true
}

fn should_restart_for_auto_update(app: &AppHandle<AppRuntime>, state: &SharedUpdateState) -> bool {
    let app_state = app.state::<AppState>();
    app_state.is_auto_update_enabled()
        && app_state.pill().status() == PillStatus::Idle
        && state.lock().is_available()
        && !is_settings_window_visible(app)
        && app_state.is_backend_idle()
}

/// Waits for any dictation or background work to finish, and for Settings to close when `settings_closed`.
async fn wait_until_quiet(app: &AppHandle<AppRuntime>, settings_closed: bool) {
    loop {
        let state = app.state::<AppState>();
        if matches!(state.pill().status(), PillStatus::Idle | PillStatus::Error)
            && state.is_backend_idle()
            && !(settings_closed && is_settings_window_visible(app))
        {
            return;
        }
        tokio::time::sleep(Duration::from_millis(500)).await;
    }
}

fn is_settings_window_visible(app: &AppHandle<AppRuntime>) -> bool {
    app.get_webview_window(crate::SETTINGS_WINDOW_LABEL)
        .and_then(|w| w.is_visible().ok())
        .unwrap_or(false)
}

/// `source` is written to the restart marker if this update gets installed.
async fn resolve_available_update(
    app: &AppHandle<AppRuntime>,
    source: &'static str,
) -> tauri_plugin_updater::Result<Option<tauri_plugin_updater::Update>> {
    let endpoint = Url::parse(STABLE_UPDATE_ENDPOINT)?;
    let marker_app = app.clone();
    app.updater_builder()
        .endpoints(vec![endpoint])?
        // A stalled download would otherwise hold the install lock until restart.
        .configure_client(|client| client.read_timeout(UPDATE_READ_TIMEOUT))
        // Windows exits into the installer inside `download_and_install`, so
        // code after it never runs there.
        .on_before_exit(move || {
            write_marker(&marker_app, source);
            // Quitting into the installer is a clean exit, not a crash.
            crate::analytics::end_session();
        })
        .build()?
        .check()
        .await
}

async fn check_for_update(
    app: &AppHandle<AppRuntime>,
    state: &SharedUpdateState,
) -> anyhow::Result<()> {
    debug!("checking for updates");

    match resolve_available_update(app, "auto").await? {
        Some(update) => {
            let version = update.version.clone();
            info!(version = %version, "update available");

            {
                let mut guard = state.lock();
                if guard.available_version.as_ref() != Some(&version) {
                    guard.set_available(version.clone());
                    guard.toast_shown_this_session = false;
                }
            }

            let _ = app.emit("update:available", version);
        }
        None => {
            debug!("no updates available");
            clear_update_state_and_emit(app);
        }
    }

    Ok(())
}

// Auto-update installs silently when the app is idle, so the toast is
// only useful to users who opted out of it.
pub fn maybe_show_update_toast(app: &AppHandle<AppRuntime>, state: &SharedUpdateState) -> bool {
    if app.state::<AppState>().is_auto_update_enabled() {
        return false;
    }

    let version = {
        let guard = state.lock();
        if !guard.should_show_toast() {
            return false;
        }
        guard.available_version().cloned().unwrap_or_default()
    };

    state.lock().mark_toast_shown();
    show_update_toast(app, &version);
    true
}

pub(crate) fn show_update_toast(app: &AppHandle<AppRuntime>, version: &str) {
    let current_version = env!("CARGO_PKG_VERSION");
    toast::emit_toast(
        app,
        toast::Payload {
            toast_type: "update".to_string(),
            message: format!(
                "{}\n{current_version} \u{2192} {version}",
                toast::native(app, "native.toast.has_update")
            ),
            auto_dismiss: Some(false),
            action: Some(crate::toast::Action::OpenSettings(
                crate::tray::SettingsPage::About,
            )),
            action_label: Some(toast::native(app, "native.toast.update_action")),
            ..Default::default()
        },
    );
}

#[derive(Serialize)]
pub struct UpdateStatus {
    pub available: bool,
    pub version: Option<String>,
}

impl UpdateStatus {
    fn snapshot(state: &UpdateState) -> Self {
        Self {
            available: state.is_available(),
            version: state.available_version().cloned(),
        }
    }
}

#[derive(Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateDownloadProgress {
    pub downloaded: u64,
    pub total: Option<u64>,
    pub progress: Option<u8>,
}

#[tauri::command]
pub fn get_update_status(app: AppHandle<AppRuntime>) -> UpdateStatus {
    let state = app.state::<AppState>();
    UpdateStatus::snapshot(&state.update_state().lock())
}

#[tauri::command]
pub async fn check_for_updates(app: AppHandle<AppRuntime>) -> Result<UpdateStatus, String> {
    if crate::platform::is_store_build() {
        return Err("Updates are managed by the Microsoft Store.".to_string());
    }
    let update_state = app.state::<AppState>().update_state().clone();
    // The sandbox always reads as up to date.
    if !crate::integrations::dev_sandbox() {
        check_for_update(&app, &update_state)
            .await
            .map_err(|err| err.to_string())?;
    }

    let status = UpdateStatus::snapshot(&update_state.lock());
    Ok(status)
}

#[tauri::command]
pub async fn download_and_install_update(app: AppHandle<AppRuntime>) -> Result<(), String> {
    if crate::platform::is_store_build() {
        return Err("Updates are managed by the Microsoft Store.".to_string());
    }
    // A second request waits for the running install, which restarts the app on success.
    let install = INSTALL_LOCK.lock().await;
    if *install {
        let _ = app.emit(
            EVENT_UPDATE_DOWNLOAD_PROGRESS,
            UpdateDownloadProgress {
                downloaded: 0,
                total: None,
                progress: Some(100),
            },
        );
        wait_until_quiet(&app, false).await;
        app.request_restart();
        return Ok(());
    }
    let update = match resolve_available_update(&app, "manual").await {
        Ok(Some(update)) => update,
        Ok(None) => {
            crate::analytics::track_update_failed(&app, "manual", "resolve", None, "not_found");
            return Err("No update is currently available.".to_string());
        }
        Err(err) => {
            let err = anyhow::Error::from(err);
            crate::analytics::track_update_failed(
                &app,
                "manual",
                "resolve",
                None,
                crate::analytics::error_detail(&err),
            );
            return Err(err.to_string());
        }
    };
    let version = update.version.clone();

    let mut downloaded = 0_u64;
    let mut total: Option<u64> = None;
    let progress_app = app.clone();

    crate::analytics::replace_activity(Activity::Idle, Activity::Updating);
    let bytes = update
        .download(
            |chunk_length, content_length| {
                if total.is_none() {
                    total = content_length;
                }

                downloaded = downloaded.saturating_add(chunk_length as u64);
                let progress = total.and_then(|value| {
                    downloaded
                        .saturating_mul(100)
                        .checked_div(value)
                        .map(|pct| pct.min(100) as u8)
                });

                let _ = progress_app.emit(
                    EVENT_UPDATE_DOWNLOAD_PROGRESS,
                    UpdateDownloadProgress {
                        downloaded,
                        total,
                        progress,
                    },
                );
            },
            || {},
        )
        .await;
    // Windows quits into the installer, and a restart would cut the recording off.
    if bytes.is_ok() && app.state::<AppState>().recording().is_active() {
        crate::analytics::replace_activity(Activity::Updating, Activity::Idle);
        return Err(toast::native(&app, "native.update.recording"));
    }
    if bytes.is_ok() {
        wait_until_quiet(&app, false).await;
    }
    let installed = bytes.and_then(|bytes| update.install(bytes));
    crate::analytics::replace_activity(Activity::Updating, Activity::Idle);
    if let Err(err) = installed {
        let err = anyhow::Error::from(err);
        crate::analytics::track_update_failed(
            &app,
            "manual",
            "download_install",
            Some(&version),
            crate::analytics::error_detail(&err),
        );
        return Err(err.to_string());
    }
    write_marker(&app, "manual");

    let _ = app.emit(
        EVENT_UPDATE_DOWNLOAD_PROGRESS,
        UpdateDownloadProgress {
            downloaded,
            total,
            progress: Some(100),
        },
    );

    info!("update downloaded and installed, restarting");
    // macOS gives the replaced binary silent mic audio until it restarts.
    wait_until_quiet(&app, false).await;
    app.request_restart();
    Ok(())
}
