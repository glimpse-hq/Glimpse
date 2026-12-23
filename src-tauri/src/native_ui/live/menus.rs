//! The settings menu and the speaker menu.

use super::doc::SPEAKER_COLORS;
use super::draw::{label, speaker_color, surface};
use super::theme::{THUMB, Theme};
use super::view::{Act, BORDER, HEADER, Kind, View};
use crate::native_ui::canvas::{Canvas, Color, Rect};
use crate::native_ui::icons::Icon;
use crate::native_ui::text::Face;

const EDGE: f32 = 8.0;
const COLOR_NAMES: [&str; 8] = [
    "native.speaker_color.blue",
    "native.speaker_color.green",
    "native.speaker_color.yellow",
    "native.speaker_color.pink",
    "native.speaker_color.purple",
    "native.speaker_color.cyan",
    "native.speaker_color.orange",
    "native.speaker_color.teal",
];

impl View {
    fn floating(&mut self, c: &mut Canvas, theme: &Theme, rect: Rect) {
        surface(c, theme, rect, theme.floating, theme.border_strong);
    }

    pub fn prefs_menu(&mut self, c: &mut Canvas) {
        if self.prefs_fade.gone() {
            return;
        }
        let (s, theme) = (self.scale, self.theme);
        let shown = self.prefs_fade.value();
        let row = 36.0 * s;
        let menu = Rect::new(
            self.size.0 - BORDER - 8.0 * s - 248.0,
            BORDER + HEADER + 4.0 * s - 2.0 * (1.0 - shown),
            248.0,
            2.0 + 8.0 * s + 4.0 * row,
        );
        let first_hit = self.hits.len();
        self.push(Act::Surface, menu, Kind::Hidden, "");
        c.with(
            |layer| layer.alpha *= shown,
            |c| {
                self.floating(c, theme, menu);
                let left = menu.x + 1.0 + 12.0 * s;
                let right = menu.right() - 1.0 - 12.0 * s;
                let face = Face::ui(12.0, 18.0).scaled(s);
                let middle = |i: usize| menu.y + 1.0 + 4.0 * s + (i as f32 + 0.5) * row;
                let labels = [
                    "native.live.prefs.text_size",
                    "native.live.prefs.timestamps",
                    "native.live.prefs.on_top",
                    "native.live.prefs.open_on_start",
                ]
                .map(|key| self.labels.get(key));
                self.text_sizes(c, right, middle(0), labels[0]);
                for (i, label) in labels.into_iter().enumerate() {
                    let control = if i == 0 { 86.0 * s } else { 28.0 };
                    let room = right - left - control - 12.0 * s;
                    let top = middle(i) - face.line / 2.0;
                    c.text_cut(label, face, (left, top), room, theme.text);
                }
                let switches = [
                    (Act::Timestamps, self.prefs.timestamps),
                    (Act::OnTop, self.prefs.keep_on_top),
                    (Act::OpenOnStart, self.prefs.open_on_start),
                ];
                for (i, (act, on)) in switches.into_iter().enumerate() {
                    let track = Rect::new(right - 28.0, middle(i + 1) - 8.0, 28.0, 16.0);
                    let along = self.switches[i].x;
                    let color = theme.border_strong.mix(theme.accent, along.clamp(0.0, 1.0));
                    c.fill(track, 8.0, color);
                    let thumb = (track.x + 8.0 + 12.0 * along, middle(i + 1));
                    let shade = Rect::new(thumb.0 - 6.0, thumb.1 - 6.0, 12.0, 12.0);
                    c.shadow(shade, 6.0, 1.0, 2.0, theme.shadow_small);
                    c.dot(thumb, 12.0, THUMB);
                    self.push(act, track, Kind::Switch, labels[i + 1]);
                    self.mark(|hit| hit.on = Some(on));
                }
            },
        );
        if !self.prefs_open {
            self.hits.truncate(first_hit);
        }
    }

    fn text_sizes(&mut self, c: &mut Canvas, right: f32, middle: f32, name: &str) {
        let (s, theme) = (self.scale, self.theme);
        let (width, height) = (28.0 * s, 20.0 * s);
        let pad = 1.0 + 2.0 * s;
        let group = Rect::new(
            right - 3.0 * width - 2.0 * pad,
            middle - height / 2.0 - pad,
            3.0 * width + 2.0 * pad,
            height + 2.0 * pad,
        );
        c.fill(group, 6.0, theme.background);
        c.stroke(group, 6.0, 1.0, theme.border);
        let button = |at: f32| Rect::new(group.x + pad + at * width, group.y + pad, width, height);
        let active = button(self.size_thumb.x);
        c.shadow(active, 6.0, 1.0, 2.0, theme.shadow_small);
        c.fill(active, 6.0, theme.elevated);
        c.stroke(active, 6.0, 1.0, theme.border);
        let face = label(s).medium();
        let sizes = [
            "native.live.prefs.text_size.small",
            "native.live.prefs.text_size.medium",
            "native.live.prefs.text_size.large",
        ];
        for (i, size) in sizes.into_iter().enumerate() {
            let rect = button(i as f32);
            let text = self.labels.get(size);
            let on = self.prefs.text_size.index() == i;
            let near = (1.0 - (self.size_thumb.x - i as f32).abs()).clamp(0.0, 1.0);
            let act = Act::TextSize(i);
            let color = theme.secondary.mix(theme.text, near.max(self.glow(&act)));
            let width = c.width(text, face);
            let (x, y) = rect.center();
            c.text(text, face, x - width / 2.0, y - face.line / 2.0, color);
            self.push(act, rect, Kind::Radio, format!("{name}: {text}"));
            self.mark(|hit| hit.on = Some(on));
        }
    }

    pub fn speaker_menu(&mut self, c: &mut Canvas) {
        let Some(menu) = &self.menu else { return };
        let Some(speaker) = self.doc.speaker(&menu.speaker).cloned() else {
            return;
        };
        let (s, theme) = (self.scale, self.theme);
        let (open, shown) = (menu.open, menu.fade.value());
        let submenu_open = menu.submenu;
        let submenu_shown = menu.submenu_fade.value();
        let (x, y) = menu.at;
        let line = 1.0 + 8.0 * s;
        let height = 2.0 + 8.0 * s + 30.0 * s + (1.0 + 4.0 * s) + 64.0 * s + line + 52.0 * s;
        let width = 224.0 * s;
        let (window, tall) = self.size;
        let left = x.min(window - width - EDGE).max(EDGE);
        let top = if y + height > tall - EDGE {
            y - height
        } else {
            y
        };
        let rect = Rect::new(left, top.max(EDGE), width, height);
        let first_hit = self.hits.len();
        self.push(Act::Surface, rect, Kind::Hidden, "");

        let others = self.other_speakers();
        let face = label(s);
        let inside = (rect.x + 1.0 + 12.0 * s, rect.right() - 1.0 - 12.0 * s);
        let mut at = rect.y + 1.0 + 4.0 * s;
        let mut merge_top = 0.0;
        c.with(
            |layer| {
                layer.alpha *= shown;
                layer.zoom = Some((rect.x, rect.y, 0.95 + 0.05 * shown));
            },
            |c| {
                self.floating(c, theme, rect);

                // Name, or its field while renaming.
                let color = speaker_color(speaker.color.as_deref());
                let name = Rect::new(
                    inside.0 + 18.0 * s,
                    at + 6.0 * s,
                    inside.1 - inside.0 - 18.0 * s,
                    16.0 * s,
                );
                c.dot((inside.0 + 4.0 * s, name.center().1), 8.0 * s, color);
                let renaming = self.edit.as_ref().is_some_and(|e| e.act == Act::NameField);
                if renaming {
                    let under = Rect::new(name.x, name.bottom() - 1.0, name.w, 1.0);
                    c.fill(under, 0.0, theme.border_hover);
                    let text = (speaker.name.as_str(), "");
                    self.field(c, Act::NameField, name, face.medium(), text, theme.text);
                    let rename = self.labels.get("native.live.speaker.rename");
                    self.push(Act::NameField, name, Kind::Field, rename);
                } else {
                    let at = (name.x, name.y);
                    c.text_cut(&speaker.name, face.medium(), at, name.w, theme.text);
                }
                at += 30.0 * s;
                let rule = |c: &mut Canvas, y: f32| {
                    let rule = Rect::new(rect.x + 1.0, y, rect.w - 2.0, 1.0);
                    c.fill(rule, 0.0, theme.border);
                };
                rule(c, at);
                at += 1.0 + 4.0 * s;

                let item = |y: f32| Rect::new(rect.x + 1.0, y, rect.w - 2.0, 32.0 * s);
                let rename = self.labels.get("native.live.speaker.rename");
                self.menu_item(
                    c,
                    Act::Rename,
                    item(at),
                    (rename, true, false),
                    |c, x, y| {
                        c.icon(Icon::Pencil, (x + 6.0, y), 12.0, theme.muted);
                        12.0
                    },
                );
                at += 32.0 * s;
                merge_top = at;
                let merge = self.labels.get("native.live.speaker.merge");
                let can_merge = !others.is_empty();
                let state = (merge, can_merge, submenu_open);
                self.menu_item(c, Act::Merge, item(at), state, |c, x, y| {
                    c.icon(Icon::Merge, (x + 6.0, y), 12.0, theme.muted);
                    12.0
                });
                let fade = if can_merge { 1.0 } else { 0.4 };
                let caret = (inside.1 - 5.5, at + 16.0 * s);
                c.icon(Icon::CaretRight, caret, 11.0, theme.muted.faded(fade));
                at += 32.0 * s + 4.0 * s;
                rule(c, at);
                at += 1.0 + 4.0 * s;
                self.color_row(c, speaker.color.as_deref(), inside, at);
            },
        );
        if submenu_shown > 0.0 && !others.is_empty() {
            self.submenu(c, rect, merge_top, &others, shown * submenu_shown);
        }
        if !open {
            self.hits.truncate(first_hit);
        }
    }

    fn color_row(
        &mut self,
        c: &mut Canvas,
        selected: Option<&str>,
        (left, right): (f32, f32),
        at: f32,
    ) {
        let (s, theme) = (self.scale, self.theme);
        let face = Face::ui(10.0, 20.0).scaled(s);
        let top = at + 6.0 * s + 8.0 * s - face.line / 2.0;
        let name = self.labels.get("native.live.speaker.color");
        let taken = c.text(name, face, left, top, theme.muted);
        let lit = match (&self.hover, &self.focus) {
            (Some(Act::Color(i)), _) | (_, Some(Act::Color(i))) => Some(*i),
            _ => None,
        };
        if let Some(lit) = lit {
            let owners: Vec<&str> = self
                .doc
                .speakers
                .iter()
                .filter(|speaker| speaker.color.as_deref() == Some(SPEAKER_COLORS[lit]))
                .map(|speaker| speaker.name.as_str())
                .collect();
            let owners = owners.join(", ");
            let room = right - left - taken - 8.0 * s;
            let width = c.width(&owners, face).min(room);
            let at = (right - width, top);
            c.text_cut(&owners, face, at, room, theme.secondary);
        }
        let size = 14.0 * s;
        let step = (right - left - size) / 7.0;
        let middle = at + 30.0 * s + size / 2.0;
        for (i, hex) in SPEAKER_COLORS.iter().enumerate() {
            let center = (left + size / 2.0 + step * i as f32, middle);
            let act = Act::Color(i);
            let grown = size * (1.0 + 0.1 * self.glow(&act));
            let on = selected == Some(hex);
            if on {
                c.dot(center, grown + 8.0, theme.border_hover);
                c.dot(center, grown + 4.0, theme.floating);
            }
            c.dot(center, grown, speaker_color(Some(hex)));
            let rect = Rect::new(center.0 - size / 2.0, middle - size / 2.0, size, size);
            let label = self.labels.get(COLOR_NAMES[i]);
            self.push(act, rect, Kind::Radio, label);
            self.mark(|hit| hit.on = Some(on));
        }
    }

    // One row of a menu; `lead` draws what's before the label and returns its width.
    fn menu_item(
        &mut self,
        c: &mut Canvas,
        act: Act,
        rect: Rect,
        (text, enabled, held): (&str, bool, bool),
        lead: impl FnOnce(&mut Canvas, f32, f32) -> f32,
    ) {
        let (s, theme) = (self.scale, self.theme);
        let focused = self.ring && self.focus.as_ref() == Some(&act);
        let lit = if held || focused {
            1.0
        } else {
            self.glow(&act)
        };
        c.fill(rect, 0.0, theme.elevated.faded(lit));
        let fade = if enabled { 1.0 } else { 0.4 };
        let left = rect.x + 12.0 * s;
        let taken = c.with(
            |layer| layer.alpha *= fade,
            |c| lead(c, left, rect.center().1),
        );
        let x = left + taken + 10.0 * s;
        let room = rect.right() - 12.0 * s - x;
        let at = (x, rect.y + 8.0 * s);
        let color: Color = theme.secondary.faded(fade);
        c.text_cut(text, label(s), at, room, color);
        self.push(act, rect, Kind::MenuItem, text);
        self.mark(|hit| hit.enabled = enabled);
    }

    fn submenu(
        &mut self,
        c: &mut Canvas,
        menu: Rect,
        row: f32,
        others: &[(String, String)],
        shown: f32,
    ) {
        let (s, theme) = (self.scale, self.theme);
        let (window, tall) = self.size;
        let width = 192.0 * s;
        let content = 8.0 * s + others.len() as f32 * 32.0 * s;
        let height = (content + 2.0).min(288.0 * s);
        // To the left when there's no room on the right, and always inside the window.
        let left = if menu.right() + width + EDGE > window {
            (menu.x - width + 4.0).max(EDGE)
        } else {
            menu.right() - 4.0
        };
        let top = (row - 5.0).min(tall - height - EDGE).max(EDGE);
        let rect = Rect::new(left, top, width, height);
        let most = (content + 2.0 - height).max(0.0);
        let focused = others
            .iter()
            .position(|(id, _)| self.focus == Some(Act::MergeInto(id.clone())));
        let Some(state) = &mut self.menu else { return };
        if let Some(i) = focused.filter(|_| self.ring) {
            // Keeps the focused name in view.
            let y = 4.0 * s + i as f32 * 32.0 * s;
            state.submenu_scroll = state
                .submenu_scroll
                .clamp(y + 36.0 * s - height, y.max(0.0));
        }
        state.submenu_scroll = state.submenu_scroll.clamp(0.0, most);
        let scroll = state.submenu_scroll;
        let open = state.submenu;
        let first_hit = self.hits.len();
        self.push(Act::Submenu, rect, Kind::Hidden, "");
        c.with(
            |layer| layer.alpha *= shown,
            |c| {
                self.floating(c, theme, rect);
                let inside = rect.inset(1.0);
                c.with(
                    |layer| layer.clip = inside,
                    |c| {
                        for (i, (id, name)) in others.iter().enumerate() {
                            let y = inside.y + 4.0 * s + i as f32 * 32.0 * s - scroll;
                            if y + 32.0 * s < inside.y || y > inside.bottom() {
                                continue;
                            }
                            let item = Rect::new(inside.x, y, inside.w, 32.0 * s);
                            let color = self.doc.speaker(id).and_then(|s| s.color.clone());
                            let color = speaker_color(color.as_deref());
                            let act = Act::MergeInto(id.clone());
                            self.menu_item(c, act, item, (name, true, false), |c, x, y| {
                                c.dot((x + 4.0 * s, y), 8.0 * s, color);
                                8.0 * s
                            });
                            self.mark(|hit| {
                                let top = hit.rect.y.max(inside.y);
                                hit.rect.h = hit.rect.bottom().min(inside.bottom()) - top;
                                hit.rect.y = top;
                            });
                        }
                        if most > 0.0 {
                            let size = (inside.h * inside.h / content).max(24.0);
                            let y = inside.y + (inside.h - size) * scroll / most;
                            let thumb = Rect::new(inside.right() - 6.0, y, 6.0, size);
                            c.fill(thumb, 3.0, theme.thumb);
                        }
                    },
                );
            },
        );
        if !open {
            self.hits.truncate(first_hit);
        }
    }
}
