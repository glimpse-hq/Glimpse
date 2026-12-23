//! The live view: a sidebar that follows the recording's transcript. The render thread owns
//! the whole view and sleeps until something changes; everything else sends it messages.

mod doc;
mod draw;
mod menus;
mod theme;
mod tree;
mod view;

use super::Pace;
use super::a11y::A11y;
use super::canvas::Painter;
use super::gpu::{Drawn, Held, Target};
use super::window::{Limits, NativeWindow, Regions, WindowEvent};
use crate::native_i18n::MenuStrings;
use crate::recording::live::LiveTranscript;
use crate::recording::live_window::{self, Prefs};
use crate::recording::{self, RecordingSessionState};
use crate::settings::{ThemeMode, UserSettings};
use crate::{AppRuntime, AppState};
use parking_lot::{Condvar, Mutex};
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, sync_channel};
use std::time::{Duration, Instant};
use tauri::{AppHandle, Manager};
use view::{Effect, Labels, View};

const RETRY: Duration = Duration::from_secs(2);
// How often to look whether a covered window can be drawn again, if macOS never says so.
const COVERED_RETRY: Duration = Duration::from_millis(500);
// The shadow is cut from what the window server shows, which is a frame or two behind.
const SHADOW_DELAY: Duration = Duration::from_millis(60);
// The longest a dragged edge waits for its frame.
const RESIZE_WAIT: Duration = Duration::from_millis(100);
// How long after a dragged edge's frame others wait, since one of the last size could still
// come up after it.
const RESIZE_QUIET: Duration = Duration::from_millis(50);
const TREE_INTERVAL: Duration = Duration::from_millis(500);

fn ease_out(t: f32) -> f32 {
    1.0 - (1.0 - t) * (1.0 - t)
}

/// `m:ss`, or `h:mm:ss` from an hour on.
fn timestamp(ms: u64, pad_minutes: bool) -> String {
    let secs = ms / 1000;
    let (hours, minutes, secs) = (secs / 3600, secs / 60 % 60, secs % 60);
    if hours > 0 {
        format!("{hours}:{minutes:02}:{secs:02}")
    } else if pad_minutes {
        format!("{minutes:02}:{secs:02}")
    } else {
        format!("{minutes}:{secs:02}")
    }
}

/// What the view starts with.
pub struct Opening {
    pub prefs: Prefs,
    pub text_scale: f32,
}

enum Message {
    Open(Opening, Look),
    Shown,
    Hidden,
    /// Gone for good, until it's opened anew.
    Freed,
    Input(WindowEvent),
    /// An edge is being dragged, and the main thread waits to present the frame.
    Resizing(SyncSender<Held>),
    Session(Box<RecordingSessionState>),
    Transcript(Box<LiveTranscript>),
    Look(Look),
    TextScale(f32),
    NoteAdded(String),
    /// A screen reader pressed this node.
    Press(u64),
    /// A screen reader started reading the window.
    Read,
}

struct Look {
    strings: MenuStrings,
    dark: bool,
}

impl Look {
    fn of(settings: &UserSettings, window: &NativeWindow) -> Self {
        Self {
            strings: MenuStrings::resolve(settings),
            dark: match settings.theme_mode {
                ThemeMode::Light => false,
                ThemeMode::Dark => true,
                ThemeMode::System => window.system_dark(),
            },
        }
    }
}

struct Live {
    app: AppHandle<AppRuntime>,
    window: NativeWindow,
    a11y: Option<A11y>,
    messages: Mutex<Vec<Message>>,
    wake: Condvar,
    tree: Mutex<tree::Tree>,
    /// A session's view exists, on screen or hidden.
    open: AtomicBool,
}

static LIVE: OnceLock<&Live> = OnceLock::new();

fn send(message: Message) {
    if let Some(live) = LIVE.get() {
        live.messages.lock().push(message);
        live.wake.notify_one();
    }
}

fn is_open() -> bool {
    LIVE.get().is_some_and(|l| l.open.load(Ordering::Relaxed))
}

fn start(app: &AppHandle<AppRuntime>, limits: Limits) -> anyhow::Result<&'static Live> {
    if let Some(live) = LIVE.get() {
        return Ok(live);
    }
    anyhow::ensure!(super::overlay::engine().is_some(), "no fonts loaded");
    let window = NativeWindow::sidebar(app, limits.min, limits)?;
    let a11y = A11y::attach(
        app,
        &window,
        std::sync::Arc::new(|| {
            send(Message::Read);
            LIVE.get()
                .map_or_else(Default::default, |l| l.tree.lock().clone())
                .update()
        }),
        std::sync::Arc::new(|request| {
            if request.action == accesskit::Action::Click {
                send(Message::Press(request.target_node.0));
            }
        }),
    )
    .inspect_err(|err| tracing::error!("[LiveView] no screen reader access: {err:#}"))
    .ok();
    window.set_handler(std::sync::Arc::new(|event| {
        if let (WindowEvent::Appearance, Some(live)) = (&event, LIVE.get()) {
            settings_changed(&live.app);
        }
        if matches!(event, WindowEvent::Resizing) {
            // Presented later, the last frame would hang off the edge that moved.
            let (hold, frame) = sync_channel(0);
            send(Message::Resizing(hold));
            if let Ok(frame) = frame.recv_timeout(RESIZE_WAIT) {
                frame.present();
            }
            return;
        }
        send(Message::Input(event));
    }));
    let live: &Live = Box::leak(Box::new(Live {
        app: app.clone(),
        window,
        a11y,
        messages: Mutex::default(),
        wake: Condvar::new(),
        tree: Mutex::default(),
        open: AtomicBool::new(false),
    }));
    let (sender, receiver) = std::sync::mpsc::channel();
    std::thread::Builder::new()
        .name("live-renderer".into())
        .spawn(move || render_loop(live, sender))?;
    std::thread::Builder::new()
        .name("live-actions".into())
        .spawn(move || act_on(&live.app, &receiver))?;
    // Only once both threads run, so a failed start is tried again.
    Ok(LIVE.get_or_init(|| live))
}

/// Shows the view, new at `place` or as it was left. `opening` is only used for a new one.
/// Callers don't overlap.
pub fn open(
    app: &AppHandle<AppRuntime>,
    limits: Limits,
    place: impl FnOnce(&NativeWindow) -> anyhow::Result<()>,
    opening: Opening,
) -> anyhow::Result<()> {
    let live = start(app, limits)?;
    super::spring::REDUCED.store(super::window::reduce_motion(), Ordering::Relaxed);
    if !is_open() {
        place(&live.window)?;
        live.window.set_on_top(opening.prefs.keep_on_top);
        let settings = app.state::<AppState>().current_settings();
        let look = Look::of(&settings, &live.window);
        // Before the renderer reads the transcript, so it's sent every change after that.
        live.open.store(true, Ordering::SeqCst);
        send(Message::Open(opening, look));
    }
    live.window.show(|| send(Message::Shown));
    Ok(())
}

pub fn hide() {
    if let Some(live) = LIVE.get() {
        live.window.hide(|| {
            send(Message::Hidden);
            true
        });
    }
}

/// Lets go of the hidden view.
pub fn free() {
    if let Some(live) = LIVE.get() {
        live.open.store(false, Ordering::Relaxed);
        send(Message::Freed);
    }
}

/// The window, while a view exists.
pub fn window() -> Option<&'static NativeWindow> {
    LIVE.get().filter(|_| is_open()).map(|live| &live.window)
}

pub fn session_changed(session: &RecordingSessionState) {
    if is_open() {
        send(Message::Session(Box::new(session.clone())));
    }
}

pub fn transcript_changed(change: &LiveTranscript) {
    if is_open() {
        send(Message::Transcript(Box::new(change.clone())));
    }
}

/// The theme or language may have changed.
pub fn settings_changed(app: &AppHandle<AppRuntime>) {
    if let Some(window) = window() {
        let settings = app.state::<AppState>().current_settings();
        send(Message::Look(Look::of(&settings, window)));
    }
}

pub fn text_scale_changed(scale: f32) {
    if is_open() {
        send(Message::TextScale(scale));
    }
}

/// Input for `glimpse dev live`: through the window on macOS, as it would send it elsewhere.
#[cfg(debug_assertions)]
pub fn dev_input(events: Vec<WindowEvent>) -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    if let Some(window) = window() {
        window.dev(move |window| events.into_iter().try_for_each(|e| window.dev_input(e)))?;
    }
    #[cfg(target_os = "windows")]
    events
        .into_iter()
        .for_each(|event| send(Message::Input(event)));
    Ok(())
}

/// Where a named control was last drawn, for `glimpse dev live`.
#[cfg(debug_assertions)]
pub fn dev_find(label: &str) -> Option<(f32, f32)> {
    LIVE.get()?.tree.lock().find(label)
}

#[cfg(debug_assertions)]
pub fn dev_info() -> Option<(i64, bool, tauri::PhysicalRect<i32, u32>, f64)> {
    let window = window()?;
    Some((
        window.native_id(),
        true,
        window.frame_physical(),
        window.metrics().2,
    ))
}

fn new_view(live: &Live, opening: Opening, look: Look) -> Option<View> {
    let engine = super::overlay::engine()?;
    let session = live.app.state::<AppState>().recording().state();
    let transcript = recording::live_transcript(&live.app);
    let (width, height, scale) = live.window.metrics();
    let mut view = View::new(
        engine,
        Labels(look.strings),
        look.dark,
        opening.text_scale,
        opening.prefs,
        session.clone(),
        (
            (f64::from(width) / scale) as f32,
            (f64::from(height) / scale) as f32,
        ),
    );
    view.doc.set_notes(session.bookmarks.clone(), false);
    view.set_transcript(&transcript, true);
    view.set_session(session);
    Some(view)
}

struct Renderer {
    live: &'static Live,
    effects: std::sync::mpsc::Sender<Effect>,
    target: Option<Target>,
    painter: Option<Painter>,
    view: Option<View>,
    /// Who presents the next frame, while an edge is dragged.
    hold: Option<SyncSender<Held>>,
    /// Only frames for a dragged edge are drawn until then.
    quiet_until: Option<Instant>,
    on_screen: bool,
    /// When a window macOS says is covered is tried again.
    covered: Option<Instant>,
    shadow_due: Option<Instant>,
    // The panel the shadow was cut for.
    shadow_of: (f32, f32),
    read_by_screen_reader: bool,
    tree_due: Option<Instant>,
    /// When the last step was, for what counts in real time.
    stepped: Instant,
}

fn render_loop(live: &'static Live, effects: std::sync::mpsc::Sender<Effect>) {
    let mut r = Renderer {
        live,
        effects,
        target: None,
        painter: None,
        view: None,
        hold: None,
        quiet_until: None,
        on_screen: false,
        covered: None,
        shadow_due: None,
        shadow_of: (0.0, 0.0),
        read_by_screen_reader: false,
        tree_due: None,
        stepped: Instant::now(),
    };
    let mut pace = Pace::Still;
    let mut frame_start = None;
    loop {
        let deadline = r.deadline();
        let messages = {
            let mut messages = live.messages.lock();
            while messages.is_empty() && pace == Pace::Still {
                let Some(at) = deadline else {
                    live.wake.wait(&mut messages);
                    continue;
                };
                if live.wake.wait_until(&mut messages, at).timed_out() {
                    break;
                }
            }
            std::mem::take(&mut *messages)
        };
        if pace == Pace::Still {
            // The first frame after a wait already moves one frame on.
            frame_start = None;
        }
        if !messages.iter().any(|m| matches!(m, Message::Resizing(_))) {
            super::pace(&mut frame_start, pace);
        }
        for message in messages {
            r.take(message);
        }
        pace = r.frame(pace == Pace::Still);
        r.after_frame();
    }
}

impl Renderer {
    fn drawable(&self) -> bool {
        self.on_screen
            && self.covered.is_none_or(|until| Instant::now() >= until)
            && self.view.is_some()
    }

    fn deadline(&self) -> Option<Instant> {
        if !self.on_screen {
            return None;
        }
        let view = self.view.as_ref()?;
        let timer = view
            .deadline()
            .filter(|_| self.covered.is_none())
            .map(|left| self.stepped + left);
        [
            timer,
            self.covered,
            self.shadow_due,
            self.tree_due,
            self.quiet_until,
        ]
        .into_iter()
        .flatten()
        .min()
    }

    fn take(&mut self, message: Message) {
        match message {
            Message::Open(opening, look) => {
                self.view = new_view(self.live, opening, look);
                self.live.window.set_regions(Regions::default());
                return;
            }
            Message::Shown => {
                self.on_screen = true;
                self.covered = None;
                self.shadow_of = (0.0, 0.0);
                if let Some(view) = &mut self.view {
                    view.dirty = true;
                }
                return;
            }
            Message::Hidden => {
                self.on_screen = false;
                return;
            }
            Message::Resizing(hold) => {
                self.hold = Some(hold);
                return;
            }
            Message::Freed => {
                // Opened again before this was read.
                if !self.live.open.load(Ordering::Relaxed) {
                    self.view = None;
                    if let (Some(painter), Some(target)) = (&mut self.painter, &self.target) {
                        painter.release(target);
                    }
                    self.painter = None;
                }
                return;
            }
            #[cfg(target_os = "macos")]
            Message::Input(WindowEvent::Visible(visible)) => {
                self.covered = (!visible).then(|| Instant::now() + COVERED_RETRY);
            }
            #[cfg(target_os = "macos")]
            Message::Input(WindowEvent::Focus(focused)) => {
                if let Some(a11y) = &self.live.a11y {
                    a11y.set_focused(focused);
                }
            }
            Message::Read => {
                self.read_by_screen_reader = true;
                self.tree_due = self.tree_due.or(Some(Instant::now()));
            }
            _ => {}
        }
        let Some(view) = &mut self.view else { return };
        match message {
            Message::Session(session) => view.set_session(*session),
            Message::Transcript(change) => view.set_transcript(&change, false),
            Message::Look(look) => {
                view.labels = Labels(look.strings);
                view.set_theme(look.dark);
            }
            Message::TextScale(scale) => view.fit(view.size, scale),
            Message::NoteAdded(id) => view.note_added(id),
            Message::Press(node) => {
                if let Some(act) = tree::act_of(view, node) {
                    view.activate_from_keyboard(act);
                }
            }
            Message::Input(event) => {
                if let Some(painter) = &mut self.painter {
                    view.event(event, painter.canvas());
                }
            }
            _ => {}
        }
    }

    // Draws what changed and tells how soon the next frame is needed.
    fn frame(&mut self, waited: bool) -> Pace {
        // Let go of on every way out, so the main thread never waits for a frame that won't come.
        let hold = self.hold.take();
        let now = Instant::now();
        let real = now.duration_since(self.stepped).as_secs_f32();
        self.stepped = now;
        let drawable = self.drawable();
        let Some(view) = &mut self.view else {
            return Pace::Still;
        };
        if !drawable {
            // Nothing on its way when the window can be seen again.
            view.step(10.0, real);
            return Pace::Still;
        }
        let dt = if waited {
            Pace::Moving.frame().as_secs_f32()
        } else {
            real.min(0.05)
        };
        let (width, height, scale) = self.live.window.metrics();
        let points = |px: u32| (f64::from(px) / scale) as f32;
        let following = view.following();
        let size = (points(width), points(height));
        if size != view.size {
            view.fit(size, view.scale);
            if following {
                view.snap_to_live();
            }
        }
        let pace = view.step(dt, real);
        if !self.ready() {
            return Pace::Still;
        }
        let (Some(view), Some(painter), Some(target)) =
            (&mut self.view, &mut self.painter, &self.target)
        else {
            return Pace::Still;
        };
        let changed = std::mem::take(&mut view.dirty);
        if changed {
            painter.layout((width, height), scale as f32, |canvas| view.draw(canvas));
            view.laid_out();
        }
        if hold.is_some() {
            self.quiet_until = Some(now + RESIZE_QUIET);
        } else if self.quiet_until.is_some_and(|until| now < until) {
            view.dirty |= changed;
            return Pace::Still;
        } else {
            self.quiet_until = None;
        }
        let looping = pace != Pace::Still;
        if !changed && !looping {
            return Pace::Still;
        }
        match painter.draw(target, view.loops(), hold.as_ref()) {
            Drawn::Yes => self.covered = None,
            Drawn::Retry => {
                view.dirty = true;
                return Pace::Moving;
            }
            Drawn::Covered => {
                view.dirty = true;
                self.covered = Some(now + COVERED_RETRY);
                return Pace::Still;
            }
        }
        if changed {
            self.publish();
        }
        if self.quiet_until.is_some() {
            // The wait for the next frame can be cut short, unlike the pace between two.
            return Pace::Still;
        }
        pace
    }

    // Makes the surface and the painter when there's none, or the device was lost.
    fn ready(&mut self) -> bool {
        if self.painter.as_ref().is_some_and(Painter::lost) {
            self.painter = None;
        }
        if self.painter.is_some() {
            return true;
        }
        let mut made = || -> anyhow::Result<()> {
            if self.target.is_none() {
                self.target = Some(Target::new(&self.live.window)?);
            }
            if let (Some(target), Some(engine)) = (&self.target, super::overlay::engine()) {
                self.painter = Some(Painter::new(target, engine)?);
            }
            Ok(())
        };
        if let Err(err) = made() {
            tracing::error!("[LiveView] can't draw: {err:#}");
            self.covered = Some(Instant::now() + RETRY);
        }
        if let Some(view) = &mut self.view {
            view.dirty = true;
        }
        self.painter.is_some()
    }

    // Tells the window and screen readers about a new layout.
    fn publish(&mut self) {
        let Some(view) = &self.view else { return };
        self.live.window.set_regions(view.regions());
        self.live.window.set_text_input(view.input.clone());
        let panel = (view.size.0, view.panel_height());
        if panel != self.shadow_of {
            self.shadow_of = panel;
            self.shadow_due = Some(Instant::now() + SHADOW_DELAY);
        }
        let mut tree = self.live.tree.lock();
        let focus_moved = tree.set_controls(view, self.live.window.metrics().2);
        if self.read_by_screen_reader && focus_moved {
            self.tree_due = Some(Instant::now());
        } else if self.read_by_screen_reader && self.tree_due.is_none() {
            self.tree_due = Some(Instant::now() + TREE_INTERVAL);
        }
    }

    fn after_frame(&mut self) {
        let now = Instant::now();
        if self.shadow_due.is_some_and(|at| now >= at) {
            self.shadow_due = None;
            self.live.window.refresh_shadow();
        }
        let Some(view) = &mut self.view else {
            self.tree_due = None;
            return;
        };
        if self.tree_due.is_some_and(|at| now >= at) {
            self.tree_due = None;
            let scale = self.live.window.metrics().2;
            self.live.tree.lock().set_transcript(view, scale);
            if let Some(a11y) = &self.live.a11y {
                a11y.refresh();
            }
        }
        for effect in std::mem::take(&mut view.effects) {
            let _ = self.effects.send(effect);
        }
        // The panel has folded inside the window, which can now shrink to it.
        if view.folded() && view.size.1 > view::COMPACT + 1.0 {
            live_window::set_compact(true);
        }
    }
}

// Runs effects in order, off the render thread, since some wait for the recorder.
fn act_on(app: &AppHandle<AppRuntime>, effects: &std::sync::mpsc::Receiver<Effect>) {
    let failed = |key: &'static str, err: &str| {
        tracing::error!("[LiveView] {key}: {err}");
        crate::toast::show(app, "error", None, &crate::toast::native(app, key));
    };
    let edited = |result: Result<(), String>| {
        if let Err(err) = result {
            failed("native.live.failed.speakers", &err);
        }
    };
    while let Ok(effect) = effects.recv() {
        match effect {
            Effect::Close => live_window::close_to_record(app),
            Effect::Stop => {
                live_window::hide_window();
                recording::request_finish_from_tray(app);
            }
            Effect::Pause(true) => {
                recording::pause_recording_session(app.clone(), None);
            }
            Effect::Pause(false) => {
                recording::resume_session(app);
            }
            Effect::Bookmark => match recording::add_recording_bookmark(app.clone()) {
                Ok(bookmark) => send(Message::NoteAdded(bookmark.id)),
                Err(err) => failed("native.live.failed.bookmark", &err),
            },
            Effect::Note(id, label) => {
                let label = Some(label).filter(|label| !label.is_empty());
                if let Err(err) = recording::update_recording_bookmark(app.clone(), id, label) {
                    failed("native.live.failed.bookmark", &err);
                }
            }
            Effect::Source(source, off) => {
                let change = recording::set_recording_source_off(app.clone(), source.into(), off);
                if let Err(err) = tauri::async_runtime::block_on(change) {
                    failed("native.live.failed.source", &err);
                }
            }
            Effect::Rename(id, name) => edited(recording::rename_live_speaker(app, &id, &name)),
            Effect::Recolor(id, color) => {
                edited(recording::set_live_speaker_color(app, &id, color));
            }
            Effect::Merge(from, into) => {
                edited(recording::merge_live_speaker(app, &from, &into));
            }
            Effect::Prefs(prefs) => {
                if let Some(window) = window() {
                    window.set_on_top(prefs.keep_on_top);
                }
                live_window::save_prefs(app, &prefs);
            }
            Effect::Unfold => live_window::set_compact(false),
            Effect::Reload => transcript_changed(&recording::live_transcript(app)),
            Effect::Announce(text) => super::a11y::announce(app, text, false),
        }
    }
}
