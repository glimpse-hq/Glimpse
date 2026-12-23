//! Draws the view, and notes the areas that take input as it goes. Sizes are the app's own CSS:
//! what scales there with the text size scales here with `scale`.

use super::doc::{RowKind, wrap};
use super::theme::{ON_RECORDING, RECORDING, Theme};
use super::timestamp;
use super::view::{Act, BORDER, Edit, HEADER, Hit, Kind, RADIUS, View};
use crate::native_ui::canvas::{Canvas, Color, Frame, IN_LIST, IN_PANEL, Ink, Rect};
use crate::native_ui::icons::Icon;
use crate::native_ui::text::Face;
use crate::recording::live::LiveStatus;

const MENU_RADIUS: f32 = 10.0;
const BUTTON_RADIUS: f32 = 6.0;
const BAR_HEIGHT: [f32; super::view::BARS] = [0.4, 0.55, 0.7, 0.85, 1.0];

pub fn label(scale: f32) -> Face {
    Face::ui(11.0, 16.0).scaled(scale)
}

/// Floating menus and banners.
pub fn surface(c: &mut Canvas, theme: &Theme, rect: Rect, fill: Color, border: Color) {
    for (drop, blur, color) in theme.shadow {
        c.shadow(rect, MENU_RADIUS, drop, blur, color);
    }
    c.fill(rect, MENU_RADIUS, fill);
    c.stroke(rect, MENU_RADIUS, 1.0, border);
}

impl View {
    pub fn draw(&mut self, c: &mut Canvas) -> Frame {
        self.hits.clear();
        self.input = None;
        let (width, _) = self.size;
        let panel = Rect::new(0.0, 0.0, width, self.panel_height());
        c.fill(panel, RADIUS, self.theme.background);
        c.with(
            |layer| layer.flags = IN_PANEL,
            |c| {
                self.header(c);
                if !self.body.gone() {
                    let alpha = self.body.value();
                    let header = self.hits.len();
                    c.with(|layer| layer.alpha *= alpha, |c| self.body(c, panel));
                    // The folded header has the footer's buttons while that still fades out.
                    if self.compact {
                        self.hits.truncate(header);
                    }
                }
            },
        );
        if BORDER > 0.0 {
            c.stroke(panel, RADIUS, BORDER, self.theme.border);
        }
        self.prefs_menu(c);
        self.speaker_menu(c);
        self.focus_ring(c);
        Frame {
            panel,
            radius: RADIUS,
            list: self.list,
            fade: 20.0 * self.scale,
        }
    }

    pub fn push(&mut self, act: Act, rect: Rect, kind: Kind, label: impl Into<String>) {
        self.hits.push(Hit {
            act,
            rect,
            kind,
            label: label.into(),
            on: None,
            enabled: true,
        });
    }

    pub fn mark(&mut self, change: impl FnOnce(&mut Hit)) {
        if let Some(hit) = self.hits.last_mut() {
            change(hit);
        }
    }

    // A square button with an icon that lights up when hovered.
    #[allow(clippy::too_many_arguments)]
    fn icon_button(
        &mut self,
        c: &mut Canvas,
        act: Act,
        rect: Rect,
        (icon, size): (Icon, f32),
        color: Color,
        (enabled, held): (bool, bool),
        label: &'static str,
    ) {
        let glow = if held { 1.0 } else { self.glow(&act) };
        let fade = if enabled { 1.0 } else { 0.4 };
        c.fill(rect, BUTTON_RADIUS, self.theme.hover.faded(glow));
        let color = color.mix(self.theme.text, glow).faded(fade);
        c.icon(icon, rect.center(), size, color);
        let label = self.labels.get(label);
        self.push(act, rect, Kind::Button, label);
        self.mark(|hit| hit.enabled = enabled);
    }

    fn header(&mut self, c: &mut Canvas) {
        let (s, theme) = (self.scale, self.theme);
        let (width, _) = self.size;
        let button = 28.0 * s;
        let middle = BORDER + 25.0 + 2.0 * s;
        let top = middle - button / 2.0;
        let left = BORDER + 8.0 * s;
        let at = |x: f32| Rect::new(x, top, button, button);

        c.icon(
            Icon::Grip,
            (width / 2.0, BORDER + 10.0),
            14.0,
            theme.disabled,
        );
        self.icon_button(
            c,
            Act::Close,
            at(left),
            (Icon::X, 15.0),
            theme.muted,
            (true, false),
            "native.live.close",
        );
        let dot = (left + button + 16.0 * s, middle);
        if self.paused() || !self.active() {
            c.dot(dot, 8.0 * s, RECORDING.alpha(0.4));
        } else {
            c.pulsing_dot(dot, 8.0 * s, RECORDING);
        }
        let time = timestamp(self.session.elapsed_ms, true);
        let face = Face::ui(13.0, 19.0).satoshi().tabular().scaled(s);
        let mut x = left + button + 28.0 * s;
        x += c.text(&time, face, x, middle - face.line / 2.0, theme.text) + 8.0 * s;

        let right = width - BORDER - 8.0 * s;
        let expand = if self.compact {
            (Icon::CaretDown, "native.live.expand")
        } else {
            (Icon::CaretUp, "native.live.compact")
        };
        let mut status_right = right - 3.0 * button - 8.0 * s;
        if self.compact {
            let stop = Rect::new(
                right - button - 4.0 * s - 24.0 * s,
                middle - 12.0 * s,
                24.0 * s,
                24.0 * s,
            );
            let bookmark = at(stop.x - 2.0 * s - button);
            let pause = at(bookmark.x - 2.0 * s - button);
            let active = (self.active(), false);
            let (icon, label) = self.pause_icon();
            let color = theme.secondary;
            self.icon_button(c, Act::Pause, pause, (icon, 12.0), color, active, label);
            self.icon_button(
                c,
                Act::Bookmark,
                bookmark,
                (Icon::Bookmark, 13.0),
                color,
                active,
                "native.live.bookmark",
            );
            self.stop_button(c, stop, 10.0);
            status_right = pause.x - 8.0 * s;
        } else {
            let icon = if self.copied() {
                Icon::Check
            } else {
                Icon::Copy
            };
            let can_copy = !self.doc.turns.is_empty();
            self.icon_button(
                c,
                Act::Copy,
                at(right - 3.0 * button),
                (icon, 15.0),
                theme.muted,
                (can_copy, false),
                "native.live.copy",
            );
            self.icon_button(
                c,
                Act::Prefs,
                at(right - 2.0 * button),
                (Icon::Gear, 15.0),
                theme.muted,
                (true, self.prefs_open),
                "native.live.prefs",
            );
            let open = self.prefs_open;
            self.mark(|hit| hit.on = Some(open));
        }
        self.icon_button(
            c,
            Act::Compact,
            at(right - button),
            (expand.0, 14.0),
            theme.muted,
            (true, false),
            expand.1,
        );

        if self.compact && !self.silence.text.is_empty() {
            c.icon(Icon::Warning, (x + 6.5, middle), 13.0, theme.accent);
        } else if self.compact && !self.catching_up.text.is_empty() {
            c.spinner(Icon::Spinner, (x + 6.5, middle), 13.0, theme.success);
        } else if self.paused() {
            let paused = self.labels.get("native.live.status.paused");
            let at = (x, middle - 8.0 * s);
            c.text_cut(paused, label(s), at, status_right - x, theme.muted);
        }
    }

    fn pause_icon(&self) -> (Icon, &'static str) {
        if self.paused() {
            (Icon::Play, "native.live.resume")
        } else {
            (Icon::Pause, "native.live.pause")
        }
    }

    fn stop_button(&mut self, c: &mut Canvas, rect: Rect, icon: f32) {
        let fade = if self.active() {
            1.0 - 0.1 * self.glow(&Act::Stop)
        } else {
            0.4
        };
        c.dot(rect.center(), rect.w, RECORDING.faded(fade));
        c.icon(Icon::Stop, rect.center(), icon, ON_RECORDING.faded(fade));
        let label = self.labels.get("native.live.stop");
        self.push(Act::Stop, rect, Kind::Button, label);
        let active = self.active();
        self.mark(|hit| hit.enabled = active);
    }

    fn body(&mut self, c: &mut Canvas, panel: Rect) {
        let s = self.scale;
        let top = BORDER + HEADER;
        let bottom = panel.bottom() - BORDER;
        let footer = (bottom - 64.0 * s).max(top);
        self.list = Rect::new(BORDER, top, self.size.0 - 2.0 * BORDER, footer - top);
        self.rows(c);
        self.scrollbar(c);
        if self.doc.turns.is_empty() {
            self.empty_message(c);
        }
        self.banners(c);
        self.jump_button(c);
        self.footer(c, Rect::new(BORDER, footer, self.list.w, 64.0 * s));
    }

    fn rows(&mut self, c: &mut Canvas) {
        let list = self.list;
        // A little past the edges, for rows on their way in.
        let shown = self
            .doc
            .rows_between(self.scroll - 60.0, self.scroll + list.h + 60.0);
        let offset = list.y - self.scroll - self.pull;
        // Sizes follow the panel while it folds, but the text stays where it was.
        c.with(
            |layer| {
                layer.clip = list;
                layer.flags |= IN_LIST;
            },
            |c| {
                for i in shown {
                    let row = &self.doc.rows[i];
                    let (moved, alpha) = self.doc.motion(row);
                    let y = c.snap(offset + row.y + moved);
                    let kind = row.kind;
                    c.with(
                        |layer| layer.alpha *= alpha,
                        |c| match kind {
                            RowKind::Turn(turn) => self.turn(c, turn, y),
                            RowKind::Note(note) => self.note_row(c, note, y),
                        },
                    );
                }
            },
        );
    }

    // Only what's visible of a row in the list can be clicked.
    fn push_in_list(&mut self, act: Act, rect: Rect, kind: Kind, label: impl Into<String>) {
        let top = rect.y.max(self.list.y);
        let bottom = rect.bottom().min(self.list.bottom());
        if bottom > top {
            let rect = Rect::new(rect.x, top, rect.w, bottom - top);
            self.push(act, rect, kind, label);
        }
    }

    fn turn(&mut self, c: &mut Canvas, index: usize, y: f32) {
        let (s, theme) = (self.scale, self.theme);
        let left = BORDER + 16.0 * s;
        let right = self.size.0 - BORDER - 16.0 * s;
        let turn = &self.doc.turns[index];
        let (name, color) = self.doc.speaker(&turn.speaker).map_or_else(
            || (turn.speaker.clone(), theme.muted),
            |speaker| {
                (
                    speaker.name.clone(),
                    speaker_color(speaker.color.as_deref()),
                )
            },
        );
        let speaking = index + 1 == self.doc.turns.len()
            && self.session.status == "recording"
            && self.speaking.as_ref() == Some(&turn.speaker);
        let dot = (left + 4.0 * s, y + 20.0 * s);
        if speaking {
            c.pulsing_dot(dot, 8.0 * s, color);
        } else {
            c.dot(dot, 8.0 * s, color);
        }

        let text_left = left + 16.0 * s;
        let name_top = y + 12.0 * s;
        let mut room = right - text_left;
        if self.prefs.timestamps {
            let time = timestamp(turn.start_ms, false);
            let face = label(s).tabular();
            let width = c.width(&time, face);
            c.text(&time, face, right - width, name_top, theme.muted);
            room -= width + 8.0 * s;
        }
        let act = Act::Speaker(turn.key.clone());
        let glow = self.glow(&act);
        let face = label(s).medium();
        let width = c.width(&name, face).min(room);
        let button = Rect::new(text_left - 4.0 * s, name_top, width + 8.0 * s, 16.0 * s);
        c.fill(button, 4.0, theme.hover.faded(glow));
        let color = theme.secondary.mix(theme.text, glow);
        c.text_cut(&name, face, (text_left, name_top), room, color);

        let sizes = *self.doc.sizes();
        let mut top = y + 34.0 * s;
        for line in &turn.lines {
            if top + sizes.face.line > self.list.y && top < self.list.bottom() {
                for span in line {
                    let seg = &self.doc.segs[span.seg];
                    let color = theme.muted.mix(theme.text, seg.shade);
                    let start = span.range.start;
                    c.text_with(
                        &seg.text[span.range.clone()],
                        sizes.face,
                        text_left + span.x,
                        top,
                        |at| {
                            let (shown, dy, blur) = seg.reveal(start + at);
                            (shown > 0.0).then(|| Ink {
                                color: color.faded(shown),
                                dy,
                                blur,
                            })
                        },
                    );
                }
            }
            top += sizes.face.line;
        }
        self.push_in_list(act, button, Kind::Button, name);
    }

    fn note_row(&mut self, c: &mut Canvas, index: usize, y: f32) {
        let (s, theme) = (self.scale, self.theme);
        let left = BORDER + 16.0 * s;
        let right = self.size.0 - BORDER - 16.0 * s;
        let note = &self.doc.notes[index];
        let time = timestamp(note.at_ms, false);
        let text = note.label.clone().unwrap_or_default();
        let act = Act::Note(note.id.clone());
        c.icon(
            Icon::BookmarkFill,
            (left + 4.0 * s, y + 16.0 * s),
            8.0,
            theme.accent,
        );
        let top = y + 8.0 * s;
        let face = label(s).tabular();
        let width = c.width(&time, face);
        c.text(&time, face, right - width, top, theme.muted);
        let x = left + 16.0 * s;
        let field = Rect::new(x, top, right - width - 8.0 * s - x, 16.0 * s);
        let hint = self.labels.get("native.live.note");
        self.field(
            c,
            act.clone(),
            field,
            label(s),
            (&text, hint),
            theme.secondary,
        );
        self.push_in_list(act, field, Kind::Field, hint);
    }

    /// A line of text that can be edited.
    pub fn field(
        &mut self,
        c: &mut Canvas,
        act: Act,
        rect: Rect,
        face: Face,
        (text, hint): (&str, &str),
        color: Color,
    ) {
        let theme = self.theme;
        let caret = self.caret_shown();
        let Some(Edit { field, .. }) = self.edit.as_mut().filter(|edit| edit.act == act) else {
            let (text, color) = if text.is_empty() {
                (hint, theme.disabled)
            } else {
                (text, color)
            };
            c.text_cut(text, face, (rect.x, rect.y), rect.w, color);
            return;
        };
        if field.text().is_empty() {
            c.text_cut(hint, face, (rect.x, rect.y), rect.w, theme.disabled);
        }
        let colors = (theme.text, theme.selection);
        let caret = field.draw(c, face, rect, colors, caret);
        self.input = Some(field.input(caret));
    }

    fn scrollbar(&mut self, c: &mut Canvas) {
        self.thumb = None;
        let max = self.max_scroll();
        if max <= 0.0 || self.list.h < 40.0 {
            return;
        }
        let track = Rect::new(self.list.right() - 6.0, self.list.y, 6.0, self.list.h);
        let height = (track.h * track.h / self.doc.height).max(24.0);
        let y = track.y + (track.h - height) * (self.scroll / max).clamp(0.0, 1.0);
        let thumb = Rect::new(track.x, y, track.w, height);
        let held = self.pressed == Some(Act::Scrollbar);
        let lit = if held {
            1.0
        } else {
            self.glow(&Act::Scrollbar)
        };
        let color = self.theme.thumb.mix(self.theme.thumb_hover, lit);
        c.with(
            |layer| layer.flags |= IN_LIST,
            |c| c.fill(thumb, 3.0, color),
        );
        self.thumb = Some((thumb, track));
        self.push(Act::Scrollbar, track, Kind::Hidden, "");
    }

    fn empty_message(&mut self, c: &mut Canvas) {
        let text = if !self.active() {
            return;
        } else if self.status == LiveStatus::Unavailable {
            self.labels.get("native.live.empty.unavailable")
        } else if self.paused() {
            self.labels.get("native.live.empty.paused")
        } else {
            self.labels.get("native.live.empty.listening")
        };
        let face = Face::ui(12.0, 18.0).scaled(self.scale);
        let room = self.list.w - 80.0 * self.scale;
        let lines = self.wrapped(text, face, room);
        let (x, y) = self.list.center();
        let mut top = y - lines.len() as f32 * face.line / 2.0;
        for line in lines {
            let width = c.width(&line, face);
            c.text(&line, face, x - width / 2.0, top, self.theme.muted);
            top += face.line;
        }
    }

    fn wrapped(&self, text: &str, face: Face, room: f32) -> Vec<String> {
        let pieces = self.engine.lock().measure(text, face);
        wrap([(0, pieces.as_slice())].into_iter(), 0.0, room)
            .iter()
            .flat_map(|line| line.first())
            .map(|span| text[span.range.clone()].trim().to_string())
            .collect()
    }

    fn banners(&mut self, c: &mut Canvas) {
        let theme = self.theme;
        if !self.silence.fade.gone() {
            let shown = self.silence.fade.value();
            self.banner(c, true, shown, theme.accent);
        }
        if !self.catching_up.fade.gone() {
            let shown = self.catching_up.fade.value();
            self.banner(c, false, shown, theme.success);
        }
    }

    fn banner(&mut self, c: &mut Canvas, silence: bool, shown: f32, tint: Color) {
        let (s, theme) = (self.scale, self.theme);
        let banner = if silence {
            &mut self.silence
        } else {
            &mut self.catching_up
        };
        let leaving = banner.text.is_empty();
        if !leaving {
            banner.shown.clone_from(&banner.text);
        }
        let text = banner.shown.clone();
        let face = label(s).medium();
        // The dismiss button hangs over the padding by 4.
        let (before, after) = if silence {
            (12.0 * s, 6.0 * s + 28.0 * s)
        } else {
            (12.0 * s, 12.0 * s)
        };
        let start = 1.0 + before + 12.0 + 6.0 * s;
        let most = self.list.w - 24.0 * s;
        let room = most - start - after - 1.0;
        let full = c.width(&text, face);
        let width = start + full.min(room) + after + 1.0;
        let x = c.snap(self.list.x + (self.list.w - width) / 2.0);
        let y = self.list.y - 4.0 * s - 4.0 * (1.0 - shown);
        let rect = Rect::new(x, y, width, 28.0 * s);
        let border = theme.border_strong.mix(tint, 0.35);
        let fill = theme.floating.mix(tint, 0.1);
        c.with(
            |layer| layer.alpha *= shown,
            |c| {
                surface(c, theme, rect, fill, border);
                let icon = (x + 1.0 + before + 6.0, rect.center().1);
                if silence {
                    c.icon(Icon::Warning, icon, 12.0, tint);
                } else {
                    c.spinner(Icon::Spinner, icon, 12.0, tint);
                }
                c.text_cut(&text, face, (x + start, y + 6.0 * s), room, theme.text);
            },
        );
        if !silence || leaving {
            return;
        }
        self.push(Act::Banner, rect, Kind::Hidden, text.clone());
        let dismiss = Rect::new(rect.right() - 1.0 - 28.0 * s, y, 28.0 * s, 28.0 * s);
        let glow = self.glow(&Act::Dismiss);
        c.with(
            |layer| {
                layer.alpha *= shown;
                layer.clip = rect.inset(1.0);
            },
            |c| {
                c.fill(dismiss, 14.0 * s, theme.hover.faded(glow));
                let color = theme.muted.mix(theme.text, glow);
                c.icon(Icon::X, dismiss.center(), 10.0, color);
            },
        );
        let label = self.labels.get("native.live.dismiss");
        self.push(Act::Dismiss, dismiss, Kind::Button, label);
        if full > room && !self.tooltip.gone() {
            self.tooltip(c, &text, rect);
        }
    }

    // The banner's whole text, when it's cut.
    fn tooltip(&mut self, c: &mut Canvas, text: &str, under: Rect) {
        let (s, theme) = (self.scale, self.theme);
        let face = label(s);
        let lines = self.wrapped(text, face, under.w - 18.0 * s);
        let height = lines.len() as f32 * face.line + 10.0 * s;
        let rect = Rect::new(under.x, under.bottom() + 6.0, under.w, height);
        c.with(
            |layer| layer.alpha *= self.tooltip.value(),
            |c| {
                surface(c, theme, rect, theme.floating, theme.border_strong);
                let mut top = rect.y + 5.0 * s;
                for line in &lines {
                    c.text(line, face, rect.x + 9.0 * s, top, theme.secondary);
                    top += face.line;
                }
            },
        );
    }

    fn jump_button(&mut self, c: &mut Canvas) {
        if self.jump.gone() {
            return;
        }
        let (s, theme) = (self.scale, self.theme);
        let shown = self.jump.value();
        let text = self.labels.get("native.live.jump");
        let face = label(s).medium();
        let start = 1.0 + 12.0 * s + 11.0 + 6.0 * s;
        let width = start + c.width(text, face) + 12.0 * s + 1.0;
        let x = c.snap(self.list.x + (self.list.w - width) / 2.0);
        let y = self.list.bottom() - 36.0 * s + 4.0 * (1.0 - shown);
        let rect = Rect::new(x, y, width, 28.0 * s);
        let color = theme.secondary.mix(theme.text, self.glow(&Act::Jump));
        c.with(
            |layer| layer.alpha *= shown,
            |c| {
                surface(c, theme, rect, theme.floating, theme.border_strong);
                let icon = (x + 1.0 + 12.0 * s + 5.5, rect.center().1);
                c.icon(Icon::ArrowDown, icon, 11.0, color);
                c.text(text, face, x + start, y + 6.0 * s, color);
            },
        );
        self.push(Act::Jump, rect, Kind::Button, text);
    }

    fn footer(&mut self, c: &mut Canvas, rect: Rect) {
        let (s, theme) = (self.scale, self.theme);
        let middle = rect.center().1;
        self.source(c, 0, rect.x + 16.0 * s, middle);
        self.source(c, 1, rect.right() - 64.0 * s, middle);

        let center = rect.center().0;
        let circle = |i: f32| {
            Rect::new(
                center + (i * 48.0 - 18.0) * s,
                middle - 18.0 * s,
                36.0 * s,
                36.0 * s,
            )
        };
        let (icon, name) = self.pause_icon();
        for (act, rect, icon, size, name) in [
            (Act::Pause, circle(-1.0), icon, 13.0, name),
            (
                Act::Bookmark,
                circle(0.0),
                Icon::Bookmark,
                14.0,
                "native.live.bookmark",
            ),
        ] {
            let glow = self.glow(&act);
            let fade = if self.active() { 1.0 } else { 0.4 };
            let border = theme.border_strong.mix(theme.border_hover, glow);
            c.stroke(rect, rect.w / 2.0, 1.0, border.faded(fade));
            let color = theme.secondary.mix(theme.text, glow).faded(fade);
            c.icon(icon, rect.center(), size, color);
            let (active, label) = (self.active(), self.labels.get(name));
            self.push(act, rect, Kind::Button, label);
            self.mark(|hit| hit.enabled = active);
        }
        self.stop_button(c, circle(1.0), 12.0);
    }

    // A source in the recording turns on and off when clicked.
    fn source(&mut self, c: &mut Canvas, index: usize, x: f32, middle: f32) {
        let (s, theme) = (self.scale, self.theme);
        let session = &self.session;
        let (act, on, off, icons, name) = if index == 0 {
            (
                Act::Microphone,
                session.sources.microphone.is_some(),
                session.microphone_off,
                (Icon::Microphone, Icon::MicrophoneSlash),
                "native.live.microphone",
            )
        } else {
            (
                Act::SystemAudio,
                session.sources.system_audio.is_some(),
                session.system_audio_off,
                (Icon::SpeakerHigh, Icon::SpeakerSlash),
                "native.live.system_audio",
            )
        };
        let fade = if on && !off { 1.0 } else { 0.35 };
        let glow = if on { self.glow(&act) } else { 0.0 };
        let button = Rect::new(x - 6.0 * s, middle - 10.0 * s, 60.0 * s, 20.0 * s);
        c.fill(button, BUTTON_RADIUS, theme.hover.faded(glow * fade));
        let icon = if off { icons.1 } else { icons.0 };
        let color = theme.muted.mix(theme.text, glow).faded(fade);
        c.icon(icon, (x + 6.0, middle), 12.0, color);
        for (i, lit) in self.bars[index].iter().enumerate() {
            let height = 12.0 * s * BAR_HEIGHT[i];
            let bar = Rect::new(
                x + 12.0 + 6.0 * s + i as f32 * 4.0,
                middle + 6.0 * s - height,
                2.0,
                height,
            );
            let alpha = (0.18 + 0.72 * lit) * fade;
            c.fill(bar, 1.0, theme.success.faded(alpha));
        }
        if on {
            let label = self.labels.get(name);
            self.push(act, button, Kind::Switch, label);
            self.mark(|hit| hit.on = Some(!off));
        }
    }

    fn focus_ring(&self, c: &mut Canvas) {
        let Some(act) = self.focus.as_ref().filter(|_| self.ring) else {
            return;
        };
        let Some(hit) = self.hits.iter().find(|hit| hit.act == *act) else {
            return;
        };
        let round = matches!(act, Act::Color(_) | Act::Stop)
            || (matches!(act, Act::Pause | Act::Bookmark) && !self.compact);
        let radius = if round {
            hit.rect.w
        } else if *act == Act::Jump {
            MENU_RADIUS + 2.0
        } else {
            BUTTON_RADIUS + 2.0
        };
        let color = self.theme.border_hover.alpha(0.7);
        c.stroke(hit.rect.inset(-2.0), radius, 2.0, color);
    }
}

/// `#rrggbb` as the speakers' colors are stored.
pub fn speaker_color(hex: Option<&str>) -> Color {
    hex.and_then(|hex| u32::from_str_radix(hex.strip_prefix('#')?, 16).ok())
        .map_or(Color::hex(0x85858f), Color::hex)
}
