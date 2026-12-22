//! The live view's state: what's shown, where it's scrolled, and what input does to it.
//! `draw` turns it into a picture and the areas that take input.

use super::doc::{Doc, Sizes};
use super::ease_out;
use super::theme::{self, Theme};
use crate::native_i18n::MenuStrings;
use crate::native_ui::Pace;
use crate::native_ui::canvas::{Canvas, Loops, Rect};
use crate::native_ui::field::{self, Field};
use crate::native_ui::spring::{Spring, reduced};
use crate::native_ui::text::{Face, TextEngine};
use crate::native_ui::window::{Key, Motion, Regions, TextInput, WindowEvent};
use crate::recording::live::{LiveStatus, LiveTranscript};
use crate::recording::live_window::{Prefs, TextSize};
use crate::recording::{RecordingSessionState, SourceSound};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::time::Duration;

pub const HEADER: f32 = 50.0;
/// Matches `COMPACT_HEIGHT` in `live_window`: the header inside the panel's border.
pub const COMPACT: f32 = 52.0;
/// macOS draws its own rounded panel; Windows' frame has its own corners and border.
pub const BORDER: f32 = if cfg!(target_os = "macos") { 1.0 } else { 0.0 };
pub const RADIUS: f32 = if cfg!(target_os = "macos") { 14.0 } else { 0.0 };
const FOLD_SECS: f32 = 0.26;
const BODY_SECS: f32 = 0.2;

pub const HOVER_SECS: f32 = 0.15;
pub const BANNER_SECS: f32 = 0.15;
const MENU_SECS: f32 = 0.12;
const SUBMENU_SECS: f32 = 0.1;
const BAR_SECS: f32 = 0.1;
const COPIED_SECS: f32 = 2.0;
const TOOLTIP_DELAY: f32 = 0.8;
const BLINK_SECS: f32 = 0.53;

// Within this distance of the bottom the list keeps following new text.
const FOLLOW_SLACK: f32 = 48.0;
// Stiffness of the critically damped follow: settles in about 0.7 s, close to how long a burst
// of new words takes to fade in.
const FOLLOW_OMEGA: f32 = 7.0;
const WHEEL_OMEGA: f32 = 18.0;
// Pulled past its ends, the list gives a little and comes back.
const PULL: f32 = 0.35;
const PULL_MAX: f32 = 80.0;
const PULL_REST: f32 = 0.06;
pub const BARS: usize = 5;

// Nothing but digital silence means a muted, blocked or dead microphone.
const MUTED_MICROPHONE_MS: u64 = 3_000;
// A working microphone may just not have been spoken into yet.
const QUIET_MICROPHONE_MS: u64 = 20_000;
// Apps are often silent at first, before a call or video starts.
const SILENT_SYSTEM_MS: u64 = 10_000;

/// Everything that can be pointed at or focused.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub enum Act {
    Close,
    Copy,
    Prefs,
    Compact,
    Pause,
    Bookmark,
    Stop,
    Microphone,
    SystemAudio,
    /// The name over the turn with this key.
    Speaker(String),
    /// The note on the bookmark with this id.
    Note(String),
    Dismiss,
    Banner,
    Jump,
    Scrollbar,
    TextSize(usize),
    Timestamps,
    OnTop,
    OpenOnStart,
    /// The name field in the speaker menu.
    NameField,
    Rename,
    Merge,
    Color(usize),
    MergeInto(String),
    /// A menu's surface, which keeps clicks from what's under it.
    Surface,
    Submenu,
}

impl Act {
    pub fn is_field(&self) -> bool {
        matches!(self, Act::Note(_) | Act::NameField)
    }

    fn in_menu(&self) -> bool {
        self.in_prefs() || self.in_speaker_menu()
    }

    pub fn in_prefs(&self) -> bool {
        matches!(
            self,
            Act::TextSize(_) | Act::Timestamps | Act::OnTop | Act::OpenOnStart
        )
    }

    pub fn in_speaker_menu(&self) -> bool {
        matches!(
            self,
            Act::NameField
                | Act::Rename
                | Act::Merge
                | Act::Color(_)
                | Act::MergeInto(_)
                | Act::Submenu
        )
    }

    pub fn focusable(&self) -> bool {
        !matches!(
            self,
            Act::Surface | Act::Submenu | Act::Scrollbar | Act::Banner
        )
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Kind {
    Button,
    Switch,
    Radio,
    Field,
    MenuItem,
    /// Not for screen readers.
    Hidden,
}

/// An area that takes input, as it was last drawn.
pub struct Hit {
    pub act: Act,
    pub rect: Rect,
    pub kind: Kind,
    pub label: String,
    pub on: Option<bool>,
    pub enabled: bool,
}

/// What the view asks the app to do.
pub enum Effect {
    Close,
    Stop,
    Pause(bool),
    Bookmark,
    Note(String, String),
    Source(&'static str, bool),
    Rename(String, String),
    Recolor(String, String),
    Merge(String, String),
    Prefs(Prefs),
    /// Give the window back the height it had before it was folded.
    Unfold,
    /// Send the whole transcript again.
    Reload,
    /// For VoiceOver.
    Announce(String),
}

/// Goes between 0 and 1 in a given time.
#[derive(Clone, Copy, Default, Debug)]
pub struct Fade(f32);

impl Fade {
    fn step(&mut self, on: bool, dt: f32, secs: f32) -> bool {
        let target = f32::from(on);
        let before = self.0;
        let by = dt / secs;
        self.0 += (target - self.0).clamp(-by, by);
        self.0 != before
    }

    pub fn value(self) -> f32 {
        ease_out(self.0)
    }

    pub fn gone(self) -> bool {
        self.0 == 0.0
    }
}

pub struct SpeakerMenu {
    pub speaker: String,
    pub at: (f32, f32),
    pub open: bool,
    pub fade: Fade,
    pub submenu: bool,
    pub submenu_fade: Fade,
    pub submenu_scroll: f32,
}

#[derive(Default)]
pub struct Banner {
    pub text: String,
    /// What it last said, while it fades out.
    pub shown: String,
    pub fade: Fade,
}

/// Which text is being edited, and the editor.
pub struct Edit {
    pub act: Act,
    pub field: Field,
}

/// The text the view shows, resolved once per language.
pub struct Labels(pub MenuStrings);

impl std::ops::Deref for Labels {
    type Target = MenuStrings;
    fn deref(&self) -> &MenuStrings {
        &self.0
    }
}

pub struct View {
    pub doc: Doc,
    pub engine: &'static Mutex<TextEngine>,
    pub labels: Labels,
    pub theme: &'static Theme,
    pub scale: f32,
    pub prefs: Prefs,
    pub session: RecordingSessionState,
    pub status: LiveStatus,
    revision: u64,
    pub speaking: Option<String>,
    /// The window in points.
    pub size: (f32, f32),

    pub compact: bool,
    // 0 at full height, 1 folded.
    fold: f32,
    pub body: Fade,

    pub hits: Vec<Hit>,
    pub hover: Option<Act>,
    pointer: (f32, f32),
    pub pressed: Option<Act>,
    pub focus: Option<Act>,
    /// Focus came from the keyboard, so it's outlined.
    pub ring: bool,
    glows: HashMap<Act, Fade>,
    hover_secs: f32,

    pub scroll: f32,
    velocity: f32,
    following: bool,
    gliding: bool,
    // Where a mouse wheel is taking the list.
    wheel: Option<f32>,
    pub pull: f32,
    pulled_for: f32,
    /// The scrollbar's thumb and track, and where the thumb was grabbed.
    pub thumb: Option<(Rect, Rect)>,
    grabbed: f32,
    pub jump: Fade,
    /// The list, as last drawn.
    pub list: Rect,

    pub prefs_open: bool,
    pub prefs_fade: Fade,
    pub size_thumb: Spring,
    pub switches: [Spring; 3],
    pub menu: Option<SpeakerMenu>,
    pub edit: Option<Edit>,
    /// The caret and the edited text, for input methods.
    pub input: Option<TextInput>,
    blink: f32,

    levels: [f32; 2],
    pub bars: [[f32; BARS]; 2],
    copied_for: Option<f32>,
    pub silence: Banner,
    pub catching_up: Banner,
    dismissed: Vec<String>,
    pub tooltip: Fade,
    loop_secs: f32,
    /// Something changed since the last layout.
    pub dirty: bool,
    pub effects: Vec<Effect>,
}

pub fn sizes(scale: f32, text_size: usize, window: f32) -> Sizes {
    let face = [
        Face::ui(12.0, 18.0),
        Face::ui(13.0, 19.0),
        Face::ui(14.0, 20.0),
    ][text_size.min(2)];
    Sizes {
        face: face.scaled(scale),
        width: (window - 2.0 * BORDER - 48.0 * scale).max(40.0),
        turn: 44.0 * scale,
        note: 32.0 * scale,
        pad: 16.0 * scale,
    }
}

impl View {
    pub fn new(
        engine: &'static Mutex<TextEngine>,
        labels: Labels,
        dark: bool,
        scale: f32,
        prefs: Prefs,
        session: RecordingSessionState,
        size: (f32, f32),
    ) -> Self {
        let switch = |on: bool| Spring::at(f32::from(on));
        Self {
            doc: Doc::new(sizes(scale, prefs.text_size.index(), size.0)),
            engine,
            labels,
            theme: if dark { &theme::DARK } else { &theme::LIGHT },
            scale,
            size_thumb: Spring::at(prefs.text_size.index() as f32),
            switches: [
                switch(prefs.timestamps),
                switch(prefs.keep_on_top),
                switch(prefs.open_on_start),
            ],
            prefs,
            session,
            status: LiveStatus::Starting,
            revision: 0,
            speaking: None,
            size,
            compact: false,
            fold: 0.0,
            body: Fade(1.0),
            hits: Vec::new(),
            hover: None,
            pointer: (-1.0, -1.0),
            pressed: None,
            focus: None,
            ring: false,
            glows: HashMap::new(),
            hover_secs: 0.0,
            scroll: 0.0,
            velocity: 0.0,
            following: true,
            gliding: false,
            wheel: None,
            pull: 0.0,
            pulled_for: 0.0,
            thumb: None,
            grabbed: 0.0,
            jump: Fade(0.0),
            list: Rect::default(),
            prefs_open: false,
            prefs_fade: Fade(0.0),
            menu: None,
            edit: None,
            input: None,
            blink: 0.0,
            levels: [0.0; 2],
            bars: [[0.0; BARS]; 2],
            copied_for: None,
            silence: Banner::default(),
            catching_up: Banner::default(),
            dismissed: Vec::new(),
            tooltip: Fade(0.0),
            loop_secs: 0.0,
            dirty: true,
            effects: Vec::new(),
        }
    }

    pub fn active(&self) -> bool {
        matches!(self.session.status, "recording" | "paused")
    }

    pub fn paused(&self) -> bool {
        self.session.status == "paused"
    }

    pub fn copied(&self) -> bool {
        self.copied_for.is_some()
    }

    pub fn set_theme(&mut self, dark: bool) {
        self.theme = if dark { &theme::DARK } else { &theme::LIGHT };
        self.dirty = true;
    }

    pub fn set_transcript(&mut self, change: &LiveTranscript, opening: bool) {
        // A change published while the view was opening never got here.
        if change.from_index > 0 && change.revision != self.revision + 1 {
            if change.revision > self.revision {
                self.effects.push(Effect::Reload);
            }
            return;
        }
        if !opening && change.revision <= self.revision {
            return;
        }
        self.revision = change.revision;
        self.doc.apply(change, !opening && !reduced(), self.engine);
        self.speaking.clone_from(&change.active_speaker_id);
        self.status = change.status;
        self.gliding = true;
        if opening {
            self.snap_to_live();
        }
        // A speaker that was merged away takes its menu along.
        if let Some(menu) = &mut self.menu
            && self.doc.speaker(&menu.speaker).is_none()
        {
            menu.open = false;
            self.edit.take_if(|edit| edit.act == Act::NameField);
        }
        self.update_banners();
        self.dirty = true;
    }

    pub fn set_session(&mut self, session: RecordingSessionState) {
        let was_paused = self.paused();
        let shown = |s: &RecordingSessionState| {
            (
                s.elapsed_ms / 1000,
                s.status,
                s.microphone_off,
                s.system_audio_off,
                s.sources.microphone.is_some(),
                s.sources.system_audio.is_some(),
            )
        };
        self.dirty |= shown(&self.session) != shown(&session);
        let notes = |s: &RecordingSessionState| -> Vec<_> {
            s.bookmarks
                .iter()
                .map(|b| (b.id.clone(), b.at_ms, b.label.clone()))
                .collect()
        };
        if session.bookmarks.len() != self.doc.notes.len()
            || notes(&self.session) != notes(&session)
        {
            self.gliding |= session.bookmarks.len() != self.doc.notes.len();
            self.doc.set_notes(session.bookmarks.clone(), !reduced());
            self.dirty = true;
        }
        let levels = [session.levels.microphone, session.levels.system_audio];
        for (shown, level) in self.levels.iter_mut().zip(levels) {
            let by = if level > *shown { 0.7 } else { 0.25 };
            *shown += (level - *shown) * by;
            if *shown < 0.02 {
                *shown = 0.0;
            }
        }
        self.session = session;
        if self.session.status == "idle" {
            self.dismissed.clear();
        }
        if self.paused() && !was_paused {
            let paused = self.labels.get("native.live.status.paused");
            self.effects.push(Effect::Announce(paused.to_string()));
        }
        self.update_banners();
    }

    // The first source that stayed silent and wasn't dismissed, or that live text is behind.
    fn update_banners(&mut self) {
        let silent = self
            .silent_sources()
            .into_iter()
            .find(|text| !self.dismissed.contains(text));
        let behind = (silent.is_none() && self.status == LiveStatus::CatchingUp).then(|| {
            self.labels
                .get("native.live.status.catching_up")
                .to_string()
        });
        for (banner, text) in [(&mut self.silence, silent), (&mut self.catching_up, behind)] {
            let text = text.unwrap_or_default();
            if banner.text != text {
                self.dirty = true;
                if !text.is_empty() {
                    self.effects.push(Effect::Announce(text.clone()));
                }
                banner.text = text;
            }
        }
    }

    fn silent_sources(&self) -> Vec<String> {
        let s = &self.session;
        let mut warnings = Vec::new();
        if s.status != "recording" {
            return warnings;
        }
        if let Some(apps) = s
            .sources
            .system_audio
            .as_ref()
            .filter(|_| !s.system_audio_off)
        {
            let warn = |one: &'static str, many: &'static str| match apps.as_slice() {
                [app] => self.labels.format(one, &[("app", app)]),
                _ => self.labels.get(many).to_string(),
            };
            if s.system_audio_missed {
                warnings.push(warn("native.live.missed.app", "native.live.missed.apps"));
            }
            if !matches!(s.sound.system_audio, SourceSound::Heard)
                && s.elapsed_ms >= SILENT_SYSTEM_MS
            {
                warnings.push(warn("native.live.silent.app", "native.live.silent.system"));
            }
        }
        let silent = match s.sound.microphone {
            SourceSound::None => s.elapsed_ms >= MUTED_MICROPHONE_MS,
            SourceSound::Quiet => s.elapsed_ms >= QUIET_MICROPHONE_MS,
            SourceSound::Heard => false,
        };
        if s.sources.microphone.is_some() && !s.microphone_off && silent {
            warnings.push(self.labels.get("native.live.silent.microphone").to_string());
        }
        warnings
    }

    /// Fits everything to the window, text scale and text size.
    pub fn fit(&mut self, size: (f32, f32), scale: f32) {
        // The folded window keeps the width, and its text stays laid out.
        if size == self.size && scale == self.scale {
            return;
        }
        self.size = size;
        self.scale = scale;
        self.relayout();
    }

    fn relayout(&mut self) {
        let sizes = sizes(self.scale, self.prefs.text_size.index(), self.size.0);
        if sizes != *self.doc.sizes() {
            // Keeps the same row at the top while reading back.
            let top = self.doc.rows_between(self.scroll, self.scroll).start;
            let anchor = self.doc.rows.get(top).map(|row| {
                let along = (self.scroll - row.y) / row.h;
                (self.doc.key(row).to_string(), along)
            });
            self.doc.resize(sizes, self.engine);
            if let Some((key, along)) = anchor
                && let Some(row) = self.doc.rows.iter().find(|row| self.doc.key(row) == key)
            {
                self.scroll = row.y + along * row.h;
            }
        }
        self.close_speaker_menu(false);
        self.gliding = false;
        self.velocity = 0.0;
        self.dirty = true;
    }

    fn list_height(&self) -> f32 {
        self.size.1 - 2.0 * BORDER - HEADER - 64.0 * self.scale
    }

    pub fn max_scroll(&self) -> f32 {
        (self.doc.height - self.list_height()).max(0.0)
    }

    pub fn snap_to_live(&mut self) {
        self.scroll = self.max_scroll();
        self.velocity = 0.0;
        self.gliding = false;
        self.following = true;
        self.wheel = None;
        self.dirty = true;
    }

    /// Keeps to the newest text, until it's scrolled away from.
    pub fn following(&self) -> bool {
        self.following
    }

    /// What the window needs to know about the layout.
    pub fn regions(&self) -> Regions {
        let rects = |pick: fn(&Hit) -> bool| -> Vec<Rect> {
            self.hits
                .iter()
                .filter(|hit| pick(hit))
                .map(|hit| hit.rect)
                .collect()
        };
        Regions {
            drag: Rect::new(0.0, 0.0, self.size.0, BORDER + HEADER),
            controls: rects(|hit| {
                hit.enabled && !matches!(hit.act, Act::Surface | Act::Submenu | Act::Banner)
            }),
            surfaces: rects(|hit| matches!(hit.act, Act::Surface | Act::Submenu)),
            text: rects(|hit| hit.act.is_field()),
            // A new bookmark's note and a new name are typed right away.
            keys: rects(|hit| hit.act.is_field() || matches!(hit.act, Act::Bookmark | Act::Rename)),
        }
    }

    /// What's going on, for screen readers.
    pub fn status_text(&self) -> Option<&str> {
        if self.paused() {
            return Some(self.labels.get("native.live.status.paused"));
        }
        [&self.silence.text, &self.catching_up.text]
            .into_iter()
            .find(|text| !text.is_empty())
            .map(String::as_str)
    }

    /// The panel's height in the window.
    pub fn panel_height(&self) -> f32 {
        let height = self.size.1;
        // CSS `cubic-bezier(0.16, 1, 0.3, 1)`, near enough an exponential.
        let eased = |t: f32| (1.0 - (-10.0 * t).exp2()) / (1.0 - (-10.0f32).exp2());
        let folded = if self.compact {
            eased(self.fold)
        } else {
            1.0 - eased(1.0 - self.fold)
        };
        height + (COMPACT - height).min(0.0) * folded
    }

    /// True once folding is done and the window can shrink to it.
    pub fn folded(&self) -> bool {
        self.compact && self.fold == 1.0
    }

    /// Moves everything on by `dt` and tells how soon the next frame is needed. `real` is how
    /// long the last frame was ago, for what counts down while nothing is drawn.
    pub fn step(&mut self, dt: f32, real: f32) -> Pace {
        let reduce = reduced();
        let mut moving = self.doc.step(if reduce { 10.0 } else { dt });

        // Unfolding waits for the window to grow.
        if self.compact || self.size.1 > COMPACT + 8.0 {
            let before = self.fold;
            let instant = reduce || cfg!(target_os = "windows");
            let by = if instant { 1.0 } else { dt / FOLD_SECS };
            self.fold += (f32::from(self.compact) - self.fold).clamp(-by, by);
            moving |= self.fold != before;
            moving |= self.body.step(!self.compact, dt, BODY_SECS);
        }

        let hover = self.hover.clone();
        if let Some(act) = &hover {
            self.glows.entry(act.clone()).or_default();
        }
        for (act, fade) in &mut self.glows {
            moving |= fade.step(hover.as_ref() == Some(act), dt, HOVER_SECS);
        }
        self.glows.retain(|_, fade| !fade.gone());

        moving |= self.step_scroll(dt);
        moving |= self
            .jump
            .step(!self.following && !self.compact, dt, BANNER_SECS);
        moving |= self.step_menus(dt);

        for banner in [&mut self.silence, &mut self.catching_up] {
            moving |= banner.fade.step(!banner.text.is_empty(), dt, BANNER_SECS);
        }
        self.hover_secs += real;
        let tip = hover == Some(Act::Banner) && self.hover_secs > TOOLTIP_DELAY;
        moving |= self.tooltip.step(tip, dt, SUBMENU_SECS);

        if let Some(left) = &mut self.copied_for {
            *left -= real;
            if *left <= 0.0 {
                self.copied_for = None;
                self.dirty = true;
            }
        }
        if self.edit.is_some() {
            let shown = self.caret_shown();
            self.blink += real;
            self.dirty |= shown != self.caret_shown();
        }

        self.dirty |= moving;
        let bars = self.step_bars(dt);
        self.dirty |= bars;
        self.loop_secs += real;
        if moving {
            Pace::Moving
        } else if bars || self.looping() {
            Pace::Ambient
        } else {
            Pace::Still
        }
    }

    fn step_menus(&mut self, dt: f32) -> bool {
        let mut moving = self.prefs_fade.step(self.prefs_open, dt, MENU_SECS);
        if self.prefs_open {
            let p = &self.prefs;
            self.size_thumb
                .aim(p.text_size.index() as f32, (480.0, 42.0, 1.0));
            let on = [p.timestamps, p.keep_on_top, p.open_on_start];
            for (spring, on) in self.switches.iter_mut().zip(on) {
                spring.aim(f32::from(on), (500.0, 35.0, 0.7));
            }
            for spring in self.switches.iter_mut().chain([&mut self.size_thumb]) {
                if !spring.settled() {
                    spring.step(dt);
                    moving = true;
                }
            }
        }
        if let Some(menu) = &mut self.menu {
            moving |= menu.fade.step(menu.open, dt, MENU_SECS);
            moving |= menu.submenu_fade.step(menu.submenu, dt, SUBMENU_SECS);
            if !menu.open && menu.fade.gone() {
                self.menu = None;
            }
        }
        moving
    }

    fn step_bars(&mut self, dt: f32) -> bool {
        let s = &self.session;
        let on = [
            s.sources.microphone.is_some() && !s.microphone_off,
            s.sources.system_audio.is_some() && !s.system_audio_off,
        ];
        let paused = self.paused();
        let mut moving = false;
        for ((bars, level), on) in self.bars.iter_mut().zip(self.levels).zip(on) {
            let lit = if on && !paused {
                (level * BARS as f32).round() as usize
            } else {
                0
            };
            for (i, bar) in bars.iter_mut().enumerate() {
                let by = dt / BAR_SECS;
                let step = (f32::from(i < lit) - *bar).clamp(-by, by);
                *bar += step;
                moving |= step != 0.0;
            }
        }
        moving && !self.compact
    }

    fn step_scroll(&mut self, dt: f32) -> bool {
        let before = (self.scroll, self.pull);
        let max = self.max_scroll();
        self.pulled_for += dt;
        if self.pull != 0.0 && self.pulled_for > PULL_REST {
            self.pull *= (-14.0 * dt).exp();
            if self.pull.abs() < 0.3 {
                self.pull = 0.0;
            }
        }
        let menu_open = self.menu.as_ref().is_some_and(|menu| menu.open);
        if let Some(target) = self.wheel {
            let target = target.clamp(0.0, max);
            self.scroll += (target - self.scroll) * (1.0 - (-WHEEL_OMEGA * dt).exp());
            if (target - self.scroll).abs() < 0.5 || reduced() {
                self.scroll = target;
                self.wheel = None;
            }
        } else if self.following && self.gliding && !menu_open {
            // A lot of new text at once doesn't fly by.
            self.scroll = self.scroll.max(max - self.list_height().max(0.0));
            let gap = max - self.scroll;
            // Small steps, since the spring is stiff for a slow frame.
            let steps = (dt * 240.0).ceil().max(1.0);
            let h = dt / steps;
            for _ in 0..steps as usize {
                let gap = max - self.scroll;
                self.velocity +=
                    (FOLLOW_OMEGA * FOLLOW_OMEGA * gap - 2.0 * FOLLOW_OMEGA * self.velocity) * h;
                self.scroll += self.velocity * h;
            }
            if reduced() || (gap.abs() < 0.5 && self.velocity.abs() < 5.0) {
                self.scroll = max;
                self.velocity = 0.0;
                self.gliding = false;
            }
        }
        if !(self.following && self.gliding) {
            self.scroll = self.scroll.clamp(0.0, max);
        }
        before != (self.scroll, self.pull)
            || (self.following && self.gliding && !menu_open)
            || self.wheel.is_some()
            || self.pull != 0.0
    }

    /// Something on screen moves by itself, without a new layout.
    fn looping(&self) -> bool {
        let spinning = !self.catching_up.text.is_empty();
        !reduced() && (self.session.status == "recording" || spinning)
    }

    pub fn loops(&self) -> Loops {
        if reduced() {
            return Loops {
                angle: 0.0,
                pulse: [1.0, 0.0, 0.0],
            };
        }
        let half = (self.loop_secs / 0.8) % 2.0;
        let t = if half < 1.0 { half } else { 2.0 - half };
        let t = t * t * (3.0 - 2.0 * t);
        Loops {
            angle: self.loop_secs * std::f32::consts::TAU,
            pulse: [1.0 - 0.3 * t, 4.0 * self.scale * t, 0.45 * (1.0 - t)],
        }
    }

    /// When something changes next with nothing moving: the caret, "copied", the tooltip.
    pub fn deadline(&self) -> Option<Duration> {
        let caret = self
            .edit
            .is_some()
            .then(|| BLINK_SECS - self.blink % BLINK_SECS);
        let tip = (self.hover == Some(Act::Banner))
            .then_some(TOOLTIP_DELAY - self.hover_secs)
            .filter(|left| *left >= 0.0);
        [caret, self.copied_for, tip]
            .into_iter()
            .flatten()
            .min_by(f32::total_cmp)
            .map(|secs| Duration::from_secs_f32(secs.max(0.0) + 0.005))
    }

    pub fn caret_shown(&self) -> bool {
        ((self.blink / BLINK_SECS) as u32).is_multiple_of(2)
    }

    pub fn glow(&self, act: &Act) -> f32 {
        self.glows.get(act).map_or(0.0, |fade| fade.value())
    }

    fn hit(&self, x: f32, y: f32) -> Option<&Hit> {
        self.hits.iter().rev().find(|hit| hit.rect.contains(x, y))
    }

    fn update_hover(&mut self) {
        let (x, y) = self.pointer;
        let hover = self
            .hit(x, y)
            .filter(|hit| hit.enabled)
            .map(|hit| hit.act.clone());
        // Dragging a selection or the scrollbar doesn't light up what it passes.
        let held = self.pressed.is_some() && self.pressed != hover;
        let hover = hover.filter(|_| !held);
        if hover == self.hover {
            return;
        }
        self.hover_secs = 0.0;
        if let Some(menu) = &mut self.menu {
            match &hover {
                Some(Act::Merge) => menu.submenu = true,
                Some(Act::Rename | Act::NameField | Act::Color(_)) => menu.submenu = false,
                _ => {}
            }
        }
        self.hover = hover;
        self.dirty = true;
    }

    /// The layout changed under the pointer.
    pub fn laid_out(&mut self) {
        self.update_hover();
    }

    pub fn event(&mut self, event: WindowEvent, canvas: &mut Canvas) {
        match event {
            WindowEvent::MouseMoved { x, y } => {
                self.pointer = (x as f32, y as f32);
                match self.pressed.clone() {
                    Some(Act::Scrollbar) => self.drag_scrollbar(y as f32),
                    Some(act) if act.is_field() => {
                        let left = self.rect_of(&act).map(|rect| rect.x);
                        let face = self.field_face(&act);
                        if let (Some(left), Some(edit)) = (left, &mut self.edit) {
                            edit.field.drag(canvas, face, x as f32 - left);
                            self.dirty = true;
                        }
                    }
                    _ => self.update_hover(),
                }
            }
            WindowEvent::MouseExited => {
                self.pointer = (-1.0, -1.0);
                if self.pressed.is_none() {
                    self.update_hover();
                }
            }
            WindowEvent::MouseDown {
                x,
                y,
                clicks,
                shift,
            } => {
                self.pointer = (x as f32, y as f32);
                self.press(clicks, shift, canvas);
            }
            WindowEvent::MouseUp { x, y } => {
                self.pointer = (x as f32, y as f32);
                let pressed = self.pressed.take();
                let over = self
                    .hit(x as f32, y as f32)
                    .filter(|hit| hit.enabled)
                    .map(|hit| hit.act.clone());
                if let Some(act) = pressed.filter(|act| Some(act) == over.as_ref())
                    && !act.is_field()
                {
                    self.activate(act, false);
                }
                self.update_hover();
            }
            WindowEvent::RightClick { x, y } => {
                self.pointer = (x as f32, y as f32);
                self.close_menus_outside();
                let act = self.hit(x as f32, y as f32).map(|hit| hit.act.clone());
                if let Some(act @ Act::Speaker(_)) = act {
                    self.activate(act, false);
                }
            }
            WindowEvent::Scroll { dy, smooth } => self.scroll_by(dy as f32, smooth),
            WindowEvent::DragDoubleClick => self.toggle_compact(),
            WindowEvent::Key(key) => self.key(key),
            WindowEvent::Text(text, range) => {
                if let Some(edit) = &mut self.edit {
                    edit.field.insert(&text, range);
                    self.edited();
                } else if text == " " {
                    self.key(Key::Enter);
                }
            }
            WindowEvent::Composing(text, selected) => {
                if let Some(edit) = &mut self.edit {
                    edit.field.compose(&text, selected);
                    self.edited();
                }
            }
            WindowEvent::Focus(false) => {
                self.close_speaker_menu(false);
                self.finish_edit();
                self.focus = None;
                self.dirty = true;
            }
            #[cfg(target_os = "windows")]
            WindowEvent::Close => self.close(),
            // The render loop's business.
            #[cfg(target_os = "macos")]
            WindowEvent::Visible(_) => {}
            WindowEvent::Focus(true)
            | WindowEvent::Resized
            | WindowEvent::Resizing
            | WindowEvent::Appearance => {}
        }
    }

    fn rect_of(&self, act: &Act) -> Option<Rect> {
        self.hits
            .iter()
            .find(|hit| hit.act == *act)
            .map(|hit| hit.rect)
    }

    pub fn field_face(&self, act: &Act) -> Face {
        let face = Face::ui(11.0, 16.0).scaled(self.scale);
        if *act == Act::NameField {
            face.medium()
        } else {
            face
        }
    }

    fn edited(&mut self) {
        self.blink = 0.0;
        self.dirty = true;
    }

    fn press(&mut self, clicks: u8, shift: bool, canvas: &mut Canvas) {
        self.close_menus_outside();
        let (x, y) = self.pointer;
        let hit = self
            .hit(x, y)
            .filter(|hit| hit.enabled)
            .map(|hit| (hit.act.clone(), hit.rect));
        if self.edit.as_ref().map(|edit| &edit.act) != hit.as_ref().map(|(act, _)| act) {
            self.finish_edit();
        }
        self.ring = false;
        self.focus = None;
        self.dirty = true;
        let Some((act, rect)) = hit else { return };
        if act.is_field() {
            let fresh = self.edit.is_none();
            self.start_edit(act.clone(), false);
            let face = self.field_face(&act);
            if let Some(edit) = &mut self.edit {
                edit.field
                    .press(canvas, face, x - rect.x, clicks, shift && !fresh);
            }
            self.edited();
        } else if act == Act::Scrollbar {
            self.wheel = None;
            if let Some((thumb, _)) = self.thumb {
                self.grabbed = if thumb.contains(x, y) {
                    y - thumb.y
                } else {
                    thumb.h / 2.0
                };
                self.drag_scrollbar(y);
            }
        }
        self.pressed = Some(act);
    }

    fn drag_scrollbar(&mut self, y: f32) {
        let Some((thumb, track)) = self.thumb else {
            return;
        };
        let room = (track.h - thumb.h).max(1.0);
        let along = ((y - self.grabbed - track.y) / room).clamp(0.0, 1.0);
        self.scroll = along * self.max_scroll();
        self.scrolled();
    }

    fn scroll_by(&mut self, dy: f32, smooth: bool) {
        let (x, y) = self.pointer;
        let over = self.hit(x, y).map(|hit| hit.act.clone());
        if matches!(over, Some(Act::Submenu | Act::MergeInto(_)))
            && let Some(menu) = &mut self.menu
        {
            // Kept in range where the submenu is drawn.
            menu.submenu_scroll -= dy;
            self.dirty = true;
            return;
        }
        if self.compact || !self.list.contains(x, y) || over.is_some_and(|act| act.in_menu()) {
            return;
        }
        self.close_speaker_menu(false);
        let max = self.max_scroll();
        if !smooth {
            let from = self.wheel.unwrap_or(self.scroll);
            self.wheel = Some((from - dy).clamp(0.0, max));
            self.gliding = false;
            self.following = max - self.wheel.unwrap_or(max) < FOLLOW_SLACK;
            self.dirty = true;
            return;
        }
        let to = self.scroll - dy;
        self.scroll = to.clamp(0.0, max);
        let past = to - self.scroll;
        if past != 0.0 && max > 0.0 && !reduced() {
            let give = PULL * (1.0 - self.pull.abs() / PULL_MAX).max(0.0);
            self.pull += past * give;
            self.pulled_for = 0.0;
        } else if past == 0.0 {
            self.pull = 0.0;
        }
        self.scrolled();
    }

    fn scrolled(&mut self) {
        self.gliding = false;
        self.velocity = 0.0;
        self.following = self.max_scroll() - self.scroll < FOLLOW_SLACK;
        self.dirty = true;
    }

    // A press closes the menus it isn't in. The header keeps the settings open, as its button
    // closes them itself.
    fn close_menus_outside(&mut self) {
        let (x, y) = self.pointer;
        let over = self.hit(x, y).map(|hit| hit.act.clone());
        let on_menu = over
            .as_ref()
            .is_some_and(|act| act.in_menu() || *act == Act::Surface);
        if on_menu {
            return;
        }
        self.close_speaker_menu(true);
        if y > BORDER + HEADER {
            self.prefs_open = false;
        }
        self.dirty = true;
    }

    fn close_speaker_menu(&mut self, keep_name: bool) {
        let Some(menu) = self.menu.as_mut().filter(|menu| menu.open) else {
            return;
        };
        menu.open = false;
        menu.submenu = false;
        if self
            .edit
            .as_ref()
            .is_some_and(|edit| edit.act == Act::NameField)
        {
            if keep_name {
                self.finish_edit();
            } else {
                self.edit = None;
            }
        }
        self.dirty = true;
    }

    fn start_edit(&mut self, act: Act, select_all: bool) {
        if self.edit.as_ref().is_some_and(|edit| edit.act == act) {
            return;
        }
        self.finish_edit();
        let text = match &act {
            Act::Note(id) => self.note(id),
            _ => self.menu_speaker_name(),
        };
        self.edit = Some(Edit {
            field: Field::new(&text, select_all),
            act,
        });
        self.edited();
    }

    fn note(&self, id: &str) -> String {
        self.doc
            .notes
            .iter()
            .find(|note| note.id == id)
            .and_then(|note| note.label.clone())
            .unwrap_or_default()
    }

    fn menu_speaker_name(&self) -> String {
        self.menu
            .as_ref()
            .and_then(|menu| self.doc.speaker(&menu.speaker))
            .map(|speaker| speaker.name.clone())
            .unwrap_or_default()
    }

    // Saves what was typed.
    fn finish_edit(&mut self) {
        let Some(edit) = self.edit.take() else { return };
        self.dirty = true;
        let typed = edit.field.text().trim().to_string();
        match edit.act {
            Act::Note(id) => {
                if typed != self.note(&id) {
                    // Shown at once; the session's next update confirms it.
                    if let Some(note) = self.doc.notes.iter_mut().find(|note| note.id == id) {
                        note.label = Some(typed.clone()).filter(|label| !label.is_empty());
                    }
                    self.effects.push(Effect::Note(id, typed));
                }
            }
            _ => {
                if let Some(menu) = &self.menu
                    && !typed.is_empty()
                    && typed != self.menu_speaker_name()
                {
                    self.effects
                        .push(Effect::Rename(menu.speaker.clone(), typed));
                }
            }
        }
    }

    /// Puts the caret in a bookmark that was just added.
    pub fn note_added(&mut self, id: String) {
        self.snap_to_live();
        self.start_edit(Act::Note(id), false);
    }

    /// A screen reader's or the keyboard's press.
    pub fn activate_from_keyboard(&mut self, act: Act) {
        if act.is_field() {
            self.start_edit(act, true);
        } else {
            self.activate(act, true);
        }
    }

    fn activate(&mut self, act: Act, keyboard: bool) {
        self.dirty = true;
        match act {
            Act::Close => self.close(),
            Act::Copy => {
                if field::copy(&self.doc.copy_text()) {
                    self.copied_for = Some(COPIED_SECS);
                }
            }
            Act::Prefs => {
                self.prefs_open = !self.prefs_open;
                if self.prefs_open && keyboard {
                    self.focus = Some(Act::TextSize(self.prefs.text_size.index()));
                }
            }
            Act::Compact => self.toggle_compact(),
            Act::Pause => self.effects.push(Effect::Pause(!self.paused())),
            Act::Bookmark => self.effects.push(Effect::Bookmark),
            Act::Stop => self.effects.push(Effect::Stop),
            Act::Microphone => {
                let off = !self.session.microphone_off;
                self.effects.push(Effect::Source("microphone", off));
            }
            Act::SystemAudio => {
                let off = !self.session.system_audio_off;
                self.effects.push(Effect::Source("system_audio", off));
            }
            Act::Speaker(key) => self.open_speaker_menu(&key, keyboard),
            Act::Dismiss => {
                let text = self.silence.text.clone();
                self.dismissed.push(text);
                self.update_banners();
            }
            Act::Jump => self.snap_to_live(),
            Act::TextSize(size) => {
                self.prefs.text_size = TextSize::ALL[size];
                self.relayout();
                if self.following {
                    self.snap_to_live();
                }
                self.save_prefs();
            }
            Act::Timestamps => {
                self.prefs.timestamps = !self.prefs.timestamps;
                self.save_prefs();
            }
            Act::OnTop => {
                self.prefs.keep_on_top = !self.prefs.keep_on_top;
                self.save_prefs();
            }
            Act::OpenOnStart => {
                self.prefs.open_on_start = !self.prefs.open_on_start;
                self.save_prefs();
            }
            Act::Rename => self.start_edit(Act::NameField, true),
            Act::Merge => {
                if let Some(menu) = &mut self.menu {
                    menu.submenu = !menu.submenu || !keyboard;
                }
                if keyboard {
                    self.focus = self.first_other_speaker().map(Act::MergeInto);
                }
            }
            Act::Color(i) => {
                if let Some(menu) = &self.menu {
                    let color = super::doc::SPEAKER_COLORS[i].to_string();
                    self.effects
                        .push(Effect::Recolor(menu.speaker.clone(), color));
                }
            }
            Act::MergeInto(into) => {
                if let Some(menu) = &self.menu {
                    self.effects.push(Effect::Merge(menu.speaker.clone(), into));
                }
                self.close_speaker_menu(false);
            }
            Act::Note(_)
            | Act::NameField
            | Act::Banner
            | Act::Scrollbar
            | Act::Surface
            | Act::Submenu => {}
        }
    }

    fn save_prefs(&mut self) {
        self.effects.push(Effect::Prefs(self.prefs.clone()));
    }

    fn open_speaker_menu(&mut self, turn: &str, keyboard: bool) {
        let Some(turn) = self.doc.turns.iter().find(|t| t.key == turn) else {
            return;
        };
        let speaker = turn.speaker.clone();
        if self.doc.speaker(&speaker).is_none() {
            return;
        }
        let at = if keyboard {
            let rect = self.rect_of(&Act::Speaker(turn.key.clone()));
            rect.map_or(self.pointer, |r| (r.x, r.bottom()))
        } else {
            self.pointer
        };
        self.menu = Some(SpeakerMenu {
            speaker,
            at,
            open: true,
            fade: Fade(0.0),
            submenu: false,
            submenu_fade: Fade(0.0),
            submenu_scroll: 0.0,
        });
        if keyboard {
            self.focus = Some(Act::Rename);
        }
    }

    /// Who the menu's speaker can be merged into. You can't be merged away.
    pub fn other_speakers(&self) -> Vec<(String, String)> {
        let Some(menu) = self.menu.as_ref().filter(|menu| menu.speaker != "you") else {
            return Vec::new();
        };
        self.doc
            .speakers
            .iter()
            .filter(|speaker| speaker.id != menu.speaker)
            .map(|speaker| (speaker.id.clone(), speaker.name.clone()))
            .collect()
    }

    fn first_other_speaker(&self) -> Option<String> {
        self.other_speakers().into_iter().next().map(|(id, _)| id)
    }

    fn close(&mut self) {
        self.finish_edit();
        if self.compact {
            self.toggle_compact();
        }
        self.effects.push(Effect::Close);
    }

    fn toggle_compact(&mut self) {
        self.prefs_open = false;
        self.close_speaker_menu(true);
        self.finish_edit();
        self.compact = !self.compact;
        self.pull = 0.0;
        // Folding ends with a smaller window; unfolding starts with a larger one.
        if !self.compact {
            self.effects.push(Effect::Unfold);
        }
        self.dirty = true;
    }

    fn key(&mut self, key: Key) {
        self.dirty = true;
        if let Some(edit) = &mut self.edit {
            if edit.field.key(key) {
                self.edited();
                return;
            }
            let name = edit.act == Act::NameField;
            match key {
                Key::Escape if name => {
                    self.edit = None;
                    self.focus = Some(Act::Rename);
                    self.ring = true;
                }
                Key::Enter | Key::Escape => {
                    self.finish_edit();
                    self.close_speaker_menu(false);
                }
                Key::Tab | Key::BackTab => {
                    self.focus = Some(edit.act.clone());
                    self.finish_edit();
                    self.move_focus(key == Key::Tab, false);
                }
                _ => {}
            }
            return;
        }
        let menu_open = self.menu.as_ref().is_some_and(|menu| menu.open);
        let in_submenu = matches!(self.focus, Some(Act::MergeInto(_)));
        match key {
            Key::Escape | Key::Move(Motion::Left, _) if in_submenu => {
                if let Some(menu) = &mut self.menu {
                    menu.submenu = false;
                }
                self.focus = Some(Act::Merge);
            }
            Key::Escape => {
                if menu_open {
                    self.close_speaker_menu(false);
                } else if self.prefs_open {
                    self.prefs_open = false;
                    self.focus = Some(Act::Prefs);
                } else {
                    self.focus = None;
                }
            }
            Key::Move(Motion::Right, _) if self.focus == Some(Act::Merge) => {
                if let Some(menu) = &mut self.menu {
                    menu.submenu = true;
                }
                self.focus = self.first_other_speaker().map(Act::MergeInto);
            }
            Key::Move(motion @ (Motion::Left | Motion::Right), _) => {
                if let Some(Act::TextSize(size)) = self.focus {
                    let step = if motion == Motion::Right { 1 } else { 2 };
                    let size = (size + step) % 3;
                    self.focus = Some(Act::TextSize(size));
                    self.activate(Act::TextSize(size), true);
                } else if matches!(self.focus, Some(Act::Color(_))) {
                    self.move_focus(motion == Motion::Right, true);
                }
            }
            Key::Down | Key::Up if menu_open || self.prefs_open => {
                self.move_focus(key == Key::Down, true);
            }
            Key::Down => self.scroll_with_keys(-40.0),
            Key::Up => self.scroll_with_keys(40.0),
            Key::Move(Motion::Start, _) => self.scroll_with_keys(f32::MAX),
            Key::Move(Motion::End, _) => self.scroll_with_keys(-f32::MAX),
            Key::Tab | Key::BackTab => self.move_focus(key == Key::Tab, false),
            Key::Enter => {
                if let Some(act) = self.focus.clone()
                    && self.hits.iter().any(|hit| hit.act == act && hit.enabled)
                {
                    self.activate_from_keyboard(act);
                }
            }
            _ => {}
        }
    }

    fn scroll_with_keys(&mut self, dy: f32) {
        self.scroll = (self.scroll - dy).clamp(0.0, self.max_scroll());
        self.scrolled();
    }

    // Goes to the next thing that takes focus, staying inside an open menu.
    fn move_focus(&mut self, forward: bool, within_menu: bool) {
        let menu_open = self.menu.as_ref().is_some_and(|menu| menu.open);
        let in_submenu = matches!(self.focus, Some(Act::MergeInto(_)));
        let candidates: Vec<&Act> = self
            .hits
            .iter()
            .filter(|hit| hit.enabled && hit.act.focusable())
            .map(|hit| &hit.act)
            .filter(|act| {
                if menu_open {
                    act.in_speaker_menu() && matches!(act, Act::MergeInto(_)) == in_submenu
                } else if self.prefs_open && within_menu {
                    act.in_prefs()
                } else {
                    true
                }
            })
            // One stop for the three text sizes.
            .filter(
                |act| !matches!(act, Act::TextSize(size) if *size != self.prefs.text_size.index()),
            )
            .collect();
        let at = candidates
            .iter()
            .position(|act| Some(*act) == self.focus.as_ref());
        let count = candidates.len();
        if count == 0 {
            return;
        }
        let next = match (at, forward) {
            (Some(at), true) => (at + 1) % count,
            (Some(at), false) => (at + count - 1) % count,
            (None, true) => 0,
            (None, false) => count - 1,
        };
        self.focus = Some(candidates[next].clone());
        self.ring = true;
    }
}
