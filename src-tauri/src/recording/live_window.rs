//! Live view: a frameless sidebar that follows an active recording while the
//! main window is out of the way. `native_ui::live` draws it; this is when and
//! where it shows.

use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::Context;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Listener, Manager};

use crate::native_ui::live::{self, Opening};
use crate::native_ui::window::{Limits, NativeWindow};
use crate::tray::SettingsPage;
use crate::{AppRuntime, AppState, SETTINGS_WINDOW_LABEL};

const WIDTH: f64 = 340.0;
const MIN_WIDTH: f64 = 280.0;
const MAX_WIDTH: f64 = 520.0;
const MIN_HEIGHT: f64 = 360.0;
const MAX_HEIGHT: f64 = 620.0;
const HEIGHT_RATIO: f64 = 0.7;
const COMPACT_HEIGHT: f64 = 52.0;
const EDGE_INSET: f64 = 12.0;

const FREE_DELAY: Duration = Duration::from_secs(2);
const KEY_PREFS: &str = "live_view_prefs";

const EXPANDED: Limits = Limits {
    min: (MIN_WIDTH, MIN_HEIGHT),
    max_width: MAX_WIDTH,
    resizable: true,
};
const COMPACT: Limits = Limits {
    min: (MIN_WIDTH, COMPACT_HEIGHT),
    max_width: MAX_WIDTH,
    resizable: false,
};

// The height to go back to, while the view is folded to its header.
static EXPANDED_HEIGHT: Mutex<Option<f64>> = Mutex::new(None);
static OPENING: Mutex<()> = Mutex::new(());
static GENERATION: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TextSize {
    Small,
    #[default]
    Medium,
    Large,
}

impl TextSize {
    pub const ALL: [Self; 3] = [Self::Small, Self::Medium, Self::Large];

    pub fn index(self) -> usize {
        self as usize
    }
}

/// The live view's own settings.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Prefs {
    pub text_size: TextSize,
    pub timestamps: bool,
    pub keep_on_top: bool,
    pub open_on_start: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            text_size: TextSize::default(),
            timestamps: false,
            keep_on_top: true,
            open_on_start: false,
        }
    }
}

// `legacy` is what 1.5 and older kept in the webview's storage, taken over once.
fn load_prefs(app: &AppHandle<AppRuntime>, legacy: Option<&str>) -> Prefs {
    let state = app.state::<AppState>();
    let stored = state
        .settings_store
        .read_app_value::<Option<Prefs>>(KEY_PREFS, None)
        .unwrap_or_else(|err| {
            tracing::error!("Failed to read the live view's settings: {err}");
            None
        });
    if let Some(prefs) = stored {
        return prefs;
    }
    let prefs = legacy
        .and_then(|legacy| serde_json::from_str(legacy).ok())
        .unwrap_or_default();
    save_prefs(app, &prefs);
    prefs
}

pub(crate) fn save_prefs(app: &AppHandle<AppRuntime>, prefs: &Prefs) {
    let state = app.state::<AppState>();
    if let Err(err) = state
        .settings_store
        .write_app_value(KEY_PREFS, &Some(prefs))
    {
        tracing::error!("Failed to save the live view's settings: {err}");
    }
}

/// Follows the app's theme, language and text size while the view is open.
pub(crate) fn follow_appearance(app: &AppHandle<AppRuntime>) {
    let handle = app.clone();
    app.listen_any(crate::EVENT_SETTINGS_CHANGED, move |_| {
        live::settings_changed(&handle);
    });
    app.listen_any("ui:text_size_changed", |event| {
        #[derive(Deserialize)]
        struct TextSizeChanged {
            scale: f32,
        }
        if let Ok(change) = serde_json::from_str::<TextSizeChanged>(event.payload()) {
            live::text_scale_changed(change.scale);
        }
    });
}

// Docks to the right edge of the screen the main window is on, centered vertically.
fn dock(app: &AppHandle<AppRuntime>, window: &NativeWindow) -> anyhow::Result<()> {
    let settings = app.get_webview_window(SETTINGS_WINDOW_LABEL);
    let monitor = match settings.and_then(|settings| settings.current_monitor().ok().flatten()) {
        Some(monitor) => monitor,
        None => app.primary_monitor()?.context("no monitor")?,
    };
    let scale = monitor.scale_factor();
    let area = monitor.work_area();
    let work_height = f64::from(area.size.height) / scale;
    let height = (work_height * HEIGHT_RATIO)
        .min(MAX_HEIGHT)
        .max(MIN_HEIGHT.min(work_height));
    let position = (
        area.position.x + area.size.width as i32 - ((WIDTH + EDGE_INSET) * scale).round() as i32,
        area.position.y + ((work_height - height) / 2.0 * scale).round() as i32,
    );
    #[cfg(debug_assertions)]
    let position = if crate::integrations::dev_sandbox() {
        window.set_interactive(false);
        // Captures on Windows copy the screen, so the whole window has to be on it.
        if cfg!(target_os = "macos") {
            crate::integrations::dev::parked_position(app)?
        } else {
            position
        }
    } else {
        position
    };
    window.set_height(height, EXPANDED);
    window.place(position, scale, (WIDTH, height));
    Ok(())
}

fn hide_settings(app: &AppHandle<AppRuntime>) {
    if let Some(settings) = app.get_webview_window(SETTINGS_WINDOW_LABEL) {
        let _ = settings.hide();
    }
}

pub(crate) fn hide_window() {
    live::hide();
}

/// Hides at once, then frees the view unless it reopens first.
pub(super) fn close_window() {
    if live::window().is_none() {
        return;
    }
    hide_window();
    let generation = GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(FREE_DELAY).await;
        let Some(_opening) = OPENING.try_lock() else {
            return;
        };
        if GENERATION.load(Ordering::SeqCst) == generation {
            *EXPANDED_HEIGHT.lock() = None;
            live::free();
        }
    });
}

fn recording(app: &AppHandle<AppRuntime>) -> bool {
    let session = app.state::<AppState>().recording().state();
    matches!(session.status, "recording" | "paused") && !session.finish_requested
}

/// `on_start` is a recording that just started, which opens the view only if
/// that's turned on.
#[tauri::command]
pub async fn open_live_view(
    app: AppHandle<AppRuntime>,
    text_scale: f32,
    on_start: bool,
    legacy_prefs: Option<String>,
) -> Result<(), String> {
    let prefs = load_prefs(&app, legacy_prefs.as_deref());
    if on_start && !prefs.open_on_start {
        return Ok(());
    }
    if !recording(&app) {
        return Err("not_recording".into());
    }
    let Some(_opening) = OPENING.try_lock() else {
        return Ok(());
    };
    GENERATION.fetch_add(1, Ordering::SeqCst);
    let opening = Opening { prefs, text_scale };
    live::open(&app, EXPANDED, |window| dock(&app, window), opening)
        .map_err(|err| format!("{err:#}"))?;
    // The recording ended while the window was made.
    if !recording(&app) {
        close_window();
        return Ok(());
    }
    app.state::<AppState>()
        .recording()
        .shared
        .live
        .set_requested(true);
    hide_settings(&app);
    Ok(())
}

/// Closing the view brings the main window back on the Record screen.
pub(crate) fn close_to_record(app: &AppHandle<AppRuntime>) {
    hide_window();
    if let Err(err) = crate::tray::open_settings_page(app, SettingsPage::Record) {
        tracing::error!("Failed to open the Record screen: {err}");
    }
}

/// Folds the window to the view's header, or restores it. The top edge stays
/// put so the button stays under the pointer.
pub(crate) fn set_compact(compact: bool) {
    let Some(window) = live::window() else {
        return;
    };
    let mut expanded = EXPANDED_HEIGHT.lock();
    if compact {
        if expanded.is_none() {
            let (_, height, scale) = window.metrics();
            *expanded = Some(f64::from(height) / scale);
            window.set_height(COMPACT_HEIGHT, COMPACT);
        }
    } else if let Some(height) = expanded.take() {
        window.set_height(height, EXPANDED);
    }
}
