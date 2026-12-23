//! Editing one line of text: caret, selection, undo, clipboard and input methods.

use super::canvas::{Canvas, Color, Ink, Rect};
use super::text::Face;
use super::window::{Key, Motion, TextInput};
use cosmic_text::LayoutGlyph;
use std::ops::Range;
use unicode_segmentation::UnicodeSegmentation;

const MAX_UNDO: usize = 100;

#[derive(Default)]
pub struct Field {
    text: String,
    // Byte offsets; the caret is at `head`.
    anchor: usize,
    head: usize,
    /// What an input method is still composing.
    marked: Option<Range<usize>>,
    undo: Vec<(String, usize)>,
    redo: Vec<(String, usize)>,
    // Typing joins the last undo step until something else happens.
    typing: bool,
    scroll: f32,
}

impl Field {
    pub fn new(text: &str, select_all: bool) -> Self {
        Self {
            text: text.to_string(),
            anchor: if select_all { 0 } else { text.len() },
            head: text.len(),
            ..Self::default()
        }
    }

    pub fn text(&self) -> &str {
        &self.text
    }

    fn selection(&self) -> Range<usize> {
        self.anchor.min(self.head)..self.anchor.max(self.head)
    }

    fn target(&self, motion: Motion) -> usize {
        let (before, after) = self.text.split_at(self.head);
        match motion {
            Motion::Left => before
                .grapheme_indices(true)
                .next_back()
                .map_or(0, |(i, _)| i),
            Motion::Right => self.head + after.graphemes(true).next().map_or(0, str::len),
            Motion::WordLeft => before
                .unicode_word_indices()
                .next_back()
                .map_or(0, |(i, _)| i),
            Motion::WordRight => after
                .unicode_word_indices()
                .next()
                .map_or(self.text.len(), |(i, word)| self.head + i + word.len()),
            Motion::Start => 0,
            Motion::End => self.text.len(),
        }
    }

    fn move_to(&mut self, at: usize, extend: bool) {
        self.head = at;
        if !extend {
            self.anchor = at;
        }
        self.typing = false;
    }

    fn remember(&mut self) {
        if self.undo.len() == MAX_UNDO {
            self.undo.remove(0);
        }
        self.undo.push((self.text.clone(), self.head));
        self.redo.clear();
    }

    fn replace(&mut self, range: Range<usize>, with: &str) {
        self.text.replace_range(range.clone(), with);
        self.head = range.start + with.len();
        self.anchor = self.head;
    }

    fn step_back(&mut self, redo: bool) {
        let (from, to) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some((text, head)) = from.pop() {
            to.push((std::mem::replace(&mut self.text, text), self.head));
            (self.head, self.anchor) = (head, head);
        }
        self.typing = false;
    }

    /// Typed or composed text. `range` replaces that UTF-16 range, as the accent menu does.
    pub fn insert(&mut self, text: &str, range: Option<Range<usize>>) {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        let composed = self.marked.take();
        // Composing already kept the step before it.
        if composed.is_none() && !self.typing {
            self.remember();
        }
        let range = composed
            .or_else(|| range.map(|r| self.byte(r.start)..self.byte(r.end)))
            .unwrap_or_else(|| self.selection());
        self.replace(range, &text);
        self.typing = !text.contains(' ');
    }

    /// Shows `text` as being composed, with the caret at the UTF-16 `selected` inside it.
    pub fn compose(&mut self, text: &str, selected: Range<usize>) {
        let range = match self.marked.take() {
            Some(range) => range,
            None if text.is_empty() => return,
            None => {
                self.remember();
                self.selection()
            }
        };
        let start = range.start;
        self.replace(range, text);
        if !text.is_empty() {
            self.marked = Some(start..start + text.len());
            self.head = start + byte_at(text, selected.end);
            self.anchor = self.head;
        }
        self.typing = false;
    }

    /// False for a key that isn't about editing.
    pub fn key(&mut self, key: Key) -> bool {
        match key {
            Key::Move(motion, extend) => {
                let selection = self.selection();
                let at = match motion {
                    Motion::Left if !extend && !selection.is_empty() => selection.start,
                    Motion::Right if !extend && !selection.is_empty() => selection.end,
                    _ => self.target(motion),
                };
                self.move_to(at, extend);
            }
            Key::Delete(motion) => {
                let mut range = self.selection();
                if range.is_empty() {
                    let to = self.target(motion);
                    range = to.min(self.head)..to.max(self.head);
                }
                if !range.is_empty() {
                    self.remember();
                    self.replace(range, "");
                }
                self.typing = false;
            }
            Key::SelectAll => {
                self.anchor = 0;
                self.head = self.text.len();
            }
            Key::Copy | Key::Cut => {
                let range = self.selection();
                if !range.is_empty() && copy(&self.text[range.clone()]) && key == Key::Cut {
                    self.remember();
                    self.replace(range, "");
                }
                self.typing = false;
            }
            Key::Paste => {
                let pasted = arboard::Clipboard::new().and_then(|mut c| c.get_text());
                if let Ok(text) = pasted {
                    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
                    self.typing = false;
                    self.insert(&line, None);
                    self.typing = false;
                }
            }
            Key::Undo => self.step_back(false),
            Key::Redo => self.step_back(true),
            _ => return false,
        }
        true
    }

    /// A press `x` points from the text's left edge.
    pub fn press(&mut self, canvas: &mut Canvas, face: Face, x: f32, clicks: u8, extend: bool) {
        let at = self.at(canvas, face, x);
        self.move_to(at, extend);
        if clicks == 2 {
            let word = self
                .text
                .split_word_bound_indices()
                .map(|(i, word)| i..i + word.len())
                .find(|word| word.contains(&at) || word.end == self.text.len())
                .unwrap_or(at..at);
            (self.anchor, self.head) = (word.start, word.end);
        } else if clicks > 2 {
            self.key(Key::SelectAll);
        }
    }

    pub fn drag(&mut self, canvas: &mut Canvas, face: Face, x: f32) {
        self.head = self.at(canvas, face, x);
    }

    fn at(&self, canvas: &mut Canvas, face: Face, x: f32) -> usize {
        let run = canvas.run(&self.text, face);
        byte_under(&run.glyphs, x + self.scroll).unwrap_or(self.text.len())
    }

    fn offset(&self, canvas: &mut Canvas, face: Face, at: usize) -> f32 {
        let run = canvas.run(&self.text, face);
        caret_x(&run.glyphs, at).unwrap_or(run.width)
    }

    /// Draws the text, selection and caret in `rect`, and returns where the caret is.
    pub fn draw(
        &mut self,
        canvas: &mut Canvas,
        face: Face,
        rect: Rect,
        (color, highlight): (Color, Color),
        caret: bool,
    ) -> Rect {
        let head = self.offset(canvas, face, self.head);
        let width = canvas.width(&self.text, face);
        // Keeps the caret in view, and no more empty space than it needs at the end.
        let room = rect.w - 1.5;
        self.scroll = self
            .scroll
            .min(head)
            .max(head - room)
            .min((width - room).max(0.0));
        let x = rect.x - self.scroll;
        let caret_rect = Rect::new(x + head, rect.y, 1.0, rect.h);
        let selection = self.selection();
        let run = canvas.run(&self.text, face);
        let selected = spans(&run.glyphs, &selection);
        let marked = self
            .marked
            .as_ref()
            .map_or_else(Vec::new, |marked| spans(&run.glyphs, marked));
        let clip = canvas.layer.clip;
        let left = rect.x.max(clip.x);
        let inside = Rect::new(left, clip.y, rect.right().min(clip.right()) - left, clip.h);
        canvas.with(
            |layer| layer.clip = inside,
            |canvas| {
                for (from, to) in selected {
                    canvas.fill(
                        Rect::new(x + from, rect.y, to - from, rect.h),
                        0.0,
                        highlight,
                    );
                }
                let ink = Ink {
                    color,
                    dy: 0.0,
                    blur: 0.0,
                };
                canvas.text_with(&self.text, face, x, rect.y, |_| Some(ink));
                for (from, to) in marked {
                    let line = Rect::new(x + from, rect.bottom() - 1.0, to - from, 1.0);
                    canvas.fill(line, 0.0, color);
                }
                if caret && selection.is_empty() {
                    canvas.fill(caret_rect, 0.0, color);
                }
            },
        );
        caret_rect
    }

    /// The field as input methods need to see it.
    pub fn input(&self, caret: Rect) -> TextInput {
        let units = |at: usize| self.text[..at].encode_utf16().count();
        let selection = self.selection();
        TextInput {
            text: self.text.clone(),
            selection: units(selection.start)..units(selection.end),
            marked: self.marked.clone().map(|m| units(m.start)..units(m.end)),
            caret,
        }
    }

    fn byte(&self, units: usize) -> usize {
        byte_at(&self.text, units)
    }
}

// Right-to-left text starts at its glyphs' right edge, and a line of it lists them from there.

/// Where the caret goes for a press at `x`.
fn byte_under(glyphs: &[LayoutGlyph], x: f32) -> Option<usize> {
    let right = |g: &&LayoutGlyph| g.x + g.w;
    let glyph = glyphs
        .iter()
        .filter(|g| x < right(g))
        .min_by(|a, b| right(a).total_cmp(&right(b)))
        .or(glyphs.iter().max_by(|a, b| right(a).total_cmp(&right(b))))?;
    let left = x < glyph.x + glyph.w / 2.0;
    Some(if left == glyph.level.is_rtl() {
        glyph.end
    } else {
        glyph.start
    })
}

/// The caret's place before byte `at`, partway along a glyph that draws several letters.
fn caret_x(glyphs: &[LayoutGlyph], at: usize) -> Option<f32> {
    let glyph = glyphs
        .iter()
        .find(|g| (g.start..g.end).contains(&at))
        .or(glyphs.iter().max_by_key(|g| g.end))?;
    let along = (at.clamp(glyph.start, glyph.end) - glyph.start) as f32
        / (glyph.end - glyph.start).max(1) as f32;
    Some(if glyph.level.is_rtl() {
        glyph.x + glyph.w * (1.0 - along)
    } else {
        glyph.x + glyph.w * along
    })
}

/// The stretches `range` covers, which mixed directions can split.
fn spans(glyphs: &[LayoutGlyph], range: &Range<usize>) -> Vec<(f32, f32)> {
    let mut parts: Vec<(f32, f32)> = glyphs
        .iter()
        .filter_map(|glyph| {
            let (start, end) = (range.start.max(glyph.start), range.end.min(glyph.end));
            let one = std::slice::from_ref(glyph);
            let (a, b) = (caret_x(one, start)?, caret_x(one, end)?);
            (start < end).then_some((a.min(b), a.max(b)))
        })
        .collect();
    parts.sort_by(|a, b| a.0.total_cmp(&b.0));
    parts.dedup_by(|next, last| {
        let touching = next.0 - last.1 < 0.01;
        if touching {
            last.1 = last.1.max(next.1);
        }
        touching
    });
    parts
}

fn byte_at(text: &str, units: usize) -> usize {
    let mut seen = 0;
    for (i, c) in text.char_indices() {
        if seen >= units {
            return i;
        }
        seen += c.len_utf16();
    }
    text.len()
}

pub fn copy(text: &str) -> bool {
    arboard::Clipboard::new()
        .and_then(|mut clipboard| clipboard.set_text(text))
        .inspect_err(|err| tracing::warn!("[NativeUI] can't copy: {err}"))
        .is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edits_whole_characters_and_words() {
        let mut field = Field::new("Zoë 👩‍👩‍👧 note", false);
        field.key(Key::Delete(Motion::WordLeft));
        assert_eq!(field.text(), "Zoë 👩‍👩‍👧 ");
        field.key(Key::Delete(Motion::Left));
        field.key(Key::Delete(Motion::Left));
        assert_eq!(field.text(), "Zoë ");
        field.key(Key::Undo);
        field.key(Key::Undo);
        field.key(Key::Undo);
        assert_eq!(field.text(), "Zoë 👩‍👩‍👧 note");
        field.key(Key::Move(Motion::Start, false));
        field.key(Key::Move(Motion::Right, true));
        field.insert("z", None);
        assert_eq!(field.text(), "zoë 👩‍👩‍👧 note");
    }

    #[test]
    fn composing_replaces_itself_until_it_is_typed() {
        let mut field = Field::new("a", false);
        field.compose("に", 0..1);
        field.compose("にほ", 0..2);
        assert_eq!(field.input(Rect::default()).marked, Some(1..3));
        field.insert("日本", None);
        assert_eq!(field.text(), "a日本");
        // The accent menu replaces the letter it was opened on.
        field.insert("á", Some(0..1));
        assert_eq!(field.text(), "á日本");
        field.compose("x", 0..1);
        field.compose("", 0..0);
        assert_eq!(field.text(), "á日本");
    }
}
