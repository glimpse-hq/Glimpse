//! The transcript laid out as rows of turns and bookmarks. Text is measured once and wrapped by
//! adding up widths, so only new text costs anything however long the recording gets.

use super::ease_out;
use crate::library::{Bookmark, Speaker};
use crate::native_ui::text::{Face, Piece, TextEngine};
use crate::recording::live::LiveTranscript;
use parking_lot::{Mutex, MutexGuard};
use std::collections::{HashMap, HashSet};
use std::ops::Range;

pub const SPEAKER_COLORS: [&str; 8] = [
    "#7aa2f7", "#9ece6a", "#e0af68", "#f7768e", "#bb9af7", "#7dcfff", "#ff9e64", "#73daca",
];
const SETTLE_SECS: f32 = 0.3;
const ENTER_SECS: f32 = 0.25;
const ENTER_DROP: f32 = 4.0;
/// How long a word takes to fade in, and to sharpen.
const WORD_SECS: f32 = 0.2;
const WORD_BLUR_SECS: f32 = 0.18;
// A burst of new words comes in over about this long, one after the other.
const BURST_SECS: f32 = 0.5;
const STAGGER_SECS: (f32, f32) = (0.03, 0.12);
// Only the newest rows glide when turns are inserted or split.
const GLIDING_ROWS: usize = 6;

pub struct Seg {
    id: String,
    start_ms: u64,
    pub text: String,
    speaker: String,
    // Who the transcript says it is; `speaker` keeps who it was first shown as.
    listed: String,
    settled: bool,
    /// 0 for provisional text, 1 for settled.
    pub shade: f32,
    pieces: Vec<Piece>,
    /// New words by where they start, and for how long they've been showing; negative while they wait.
    words: Vec<(usize, f32)>,
}

impl Seg {
    /// How the word at `at` looks: opacity, points below its place, blur in points.
    pub fn reveal(&self, at: usize) -> (f32, f32, f32) {
        let after = self.words.partition_point(|(start, _)| *start <= at);
        let Some((start, age)) = after.checked_sub(1).and_then(|i| self.words.get(i)) else {
            return (1.0, 0.0, 0.0);
        };
        let same_word = !self.text[*start..at].contains(char::is_whitespace);
        if !same_word || *age >= WORD_SECS {
            return (1.0, 0.0, 0.0);
        }
        let shown = ease_out((age / WORD_SECS).clamp(0.0, 1.0));
        let sharp = ease_out((age / WORD_BLUR_SECS).clamp(0.0, 1.0));
        (shown, 4.0 * (1.0 - shown), 2.0 * (1.0 - sharp))
    }

    fn moving(&self) -> bool {
        !self.words.is_empty() || self.shade != f32::from(self.settled)
    }
}

// Hands the fonts to whoever waits for them: thousands of these in a row would otherwise keep
// the pill, which shares them, waiting.
fn measure(engine: &Mutex<TextEngine>, text: &str, face: Face) -> Vec<Piece> {
    let mut engine = engine.lock();
    let pieces = engine.measure(text, face);
    MutexGuard::unlock_fair(engine);
    pieces
}

/// Part of a line that comes from one segment.
pub struct Span {
    pub seg: usize,
    pub range: Range<usize>,
    pub x: f32,
}

pub struct Turn {
    pub key: String,
    pub speaker: String,
    pub start_ms: u64,
    segs: Range<usize>,
    pub lines: Vec<Vec<Span>>,
    // Since it first showed.
    age: f32,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum RowKind {
    Turn(usize),
    Note(usize),
}

pub struct Row {
    pub kind: RowKind,
    at_ms: u64,
    pub y: f32,
    pub h: f32,
}

// A row on its way from where it was.
struct Glide {
    key: String,
    from: f32,
    age: f32,
}

impl Glide {
    fn offset(&self) -> f32 {
        self.from * (1.0 - ease_out((self.age / ENTER_SECS).min(1.0)))
    }
}

/// Row sizes in points.
#[derive(Clone, Copy, PartialEq)]
pub struct Sizes {
    pub face: Face,
    /// Width a line of text has.
    pub width: f32,
    /// A turn without its lines, and a bookmark.
    pub turn: f32,
    pub note: f32,
    /// Above and below the rows.
    pub pad: f32,
}

pub struct Doc {
    sizes: Sizes,
    space: f32,
    pub segs: Vec<Seg>,
    pub turns: Vec<Turn>,
    pub notes: Vec<Bookmark>,
    pub rows: Vec<Row>,
    pub speakers: Vec<Speaker>,
    pub height: f32,
    // The newest rows and where they are.
    newest: Vec<(String, f32)>,
    glides: Vec<Glide>,
    // The first segment and turn that may still be moving.
    moving_from: (usize, usize),
}

impl Doc {
    pub fn new(sizes: Sizes) -> Self {
        Self {
            sizes,
            space: 0.0,
            segs: Vec::new(),
            turns: Vec::new(),
            notes: Vec::new(),
            rows: Vec::new(),
            speakers: Vec::new(),
            height: 0.0,
            newest: Vec::new(),
            glides: Vec::new(),
            moving_from: (0, 0),
        }
    }

    pub fn sizes(&self) -> &Sizes {
        &self.sizes
    }

    /// Lays everything out again for another width or text size.
    pub fn resize(&mut self, sizes: Sizes, engine: &Mutex<TextEngine>) {
        if sizes == self.sizes {
            return;
        }
        if sizes.face != self.sizes.face {
            self.space = 0.0;
            for seg in &mut self.segs {
                seg.pieces = measure(engine, &seg.text, sizes.face);
            }
        }
        self.sizes = sizes;
        self.wrap_from(0, engine);
        self.glides.clear();
        self.place_rows(false);
    }

    /// Takes in a change to the transcript. `animate` is false for what was there on opening.
    pub fn apply(&mut self, change: &LiveTranscript, animate: bool, engine: &Mutex<TextEngine>) {
        self.speakers = colored(&change.speakers);
        let from = change.from_index.min(self.segs.len());
        let mut old: HashMap<String, Seg> = self
            .segs
            .drain(from..)
            .map(|seg| (seg.id.clone(), seg))
            .collect();
        for next in &change.segments {
            let seg = match old.remove(&next.id) {
                Some(mut seg) => {
                    if seg.text != next.text {
                        seg.words = new_words(&next.text, Some(&seg));
                        seg.text.clone_from(&next.text);
                        seg.pieces = measure(engine, &seg.text, self.sizes.face);
                    }
                    seg.start_ms = next.start_ms;
                    seg.listed.clone_from(&next.speaker_id);
                    seg.settled = next.settled;
                    seg
                }
                None => Seg {
                    id: next.id.clone(),
                    start_ms: next.start_ms,
                    text: next.text.clone(),
                    speaker: next.speaker_id.clone(),
                    listed: next.speaker_id.clone(),
                    settled: next.settled,
                    shade: f32::from(next.settled),
                    pieces: measure(engine, &next.text, self.sizes.face),
                    words: if animate {
                        new_words(&next.text, None)
                    } else {
                        Vec::new()
                    },
                },
            };
            self.segs.push(seg);
        }
        self.moving_from.0 = self.moving_from.0.min(from);
        let regrouped = self.hold_speakers().map_or(from, |seg| seg.min(from));
        self.group_from(regrouped, animate, engine);
        self.place_rows(animate);
    }

    // Provisional text keeps the speaker it first appeared under until it settles, so a guess
    // moves at most once. Returns the first segment that changed hands.
    fn hold_speakers(&mut self) -> Option<usize> {
        let listed: HashSet<&str> = self.speakers.iter().map(|s| s.id.as_str()).collect();
        let mut first = None;
        for (i, seg) in self.segs.iter_mut().enumerate() {
            let held = !seg.settled && listed.contains(seg.speaker.as_str());
            if !held && seg.speaker != seg.listed {
                seg.speaker.clone_from(&seg.listed);
                first.get_or_insert(i);
            }
        }
        first
    }

    // Groups segments into turns again from the turn `seg` is in or could join.
    fn group_from(&mut self, seg: usize, animate: bool, engine: &Mutex<TextEngine>) {
        let keep = self.turns.partition_point(|turn| turn.segs.end < seg);
        let start = self.turns.get(keep).map_or_else(
            || self.turns.last().map_or(0, |turn| turn.segs.end),
            |turn| turn.segs.start,
        );
        let old: HashMap<String, f32> = self
            .turns
            .drain(keep..)
            .map(|turn| (turn.key, turn.age))
            .collect();
        for i in start..self.segs.len() {
            let seg = &self.segs[i];
            match self.turns[keep..].last_mut() {
                Some(turn) if turn.speaker == seg.speaker => turn.segs.end = i + 1,
                _ => {
                    let fresh = if animate { 0.0 } else { ENTER_SECS };
                    self.turns.push(Turn {
                        key: seg.id.clone(),
                        speaker: seg.speaker.clone(),
                        start_ms: seg.start_ms,
                        segs: i..i + 1,
                        lines: Vec::new(),
                        age: old.get(&seg.id).copied().unwrap_or(fresh),
                    });
                }
            }
        }
        self.wrap_from(keep, engine);
        self.moving_from.1 = self.moving_from.1.min(keep);
    }

    fn wrap_from(&mut self, turn: usize, engine: &Mutex<TextEngine>) {
        if self.space == 0.0 {
            self.space = measure(engine, "a b", self.sizes.face)
                .iter()
                .find(|piece| piece.blank)
                .map_or(self.sizes.face.size * 0.25, |piece| piece.width);
        }
        for turn in &mut self.turns[turn..] {
            let texts = turn
                .segs
                .clone()
                .map(|i| (i, self.segs[i].pieces.as_slice()));
            turn.lines = wrap(texts, self.space, self.sizes.width);
        }
    }

    pub fn set_notes(&mut self, notes: Vec<Bookmark>, animate: bool) {
        self.notes = notes;
        self.place_rows(animate);
    }

    // Puts turns and bookmarks in order of time.
    fn place_rows(&mut self, animate: bool) {
        let turns = self.turns.iter().enumerate().map(|(i, turn)| Row {
            kind: RowKind::Turn(i),
            at_ms: turn.start_ms,
            y: 0.0,
            h: self.sizes.turn + turn.lines.len() as f32 * self.sizes.face.line,
        });
        let notes = self.notes.iter().enumerate().map(|(i, note)| Row {
            kind: RowKind::Note(i),
            at_ms: note.at_ms,
            y: 0.0,
            h: self.sizes.note,
        });
        self.rows = turns.chain(notes).collect();
        self.rows.sort_by_key(|row| row.at_ms);
        let mut y = self.sizes.pad;
        for row in &mut self.rows {
            row.y = y;
            y += row.h;
        }
        self.height = y + self.sizes.pad;

        let now: Vec<(String, f32)> = self.rows[self.rows.len().saturating_sub(GLIDING_ROWS)..]
            .iter()
            .map(|row| (self.key(row).to_string(), row.y))
            .collect();
        let before = std::mem::replace(&mut self.newest, now);
        let gliding = std::mem::take(&mut self.glides);
        if !animate {
            return;
        }
        for (key, y) in &self.newest {
            let Some((_, was)) = before.iter().find(|(k, _)| k == key) else {
                continue;
            };
            let glide = gliding.iter().find(|glide| glide.key == *key);
            let from = was + glide.map_or(0.0, Glide::offset) - y;
            if from.abs() > 0.5 {
                self.glides.push(Glide {
                    key: key.clone(),
                    from,
                    age: 0.0,
                });
            }
        }
    }

    pub fn key(&self, row: &Row) -> &str {
        match row.kind {
            RowKind::Turn(i) => &self.turns[i].key,
            RowKind::Note(i) => &self.notes[i].id,
        }
    }

    /// Moves what's animating on. True while anything still is.
    pub fn step(&mut self, dt: f32) -> bool {
        let (segs, turns) = self.moving_from;
        for seg in &mut self.segs[segs..] {
            let target = f32::from(seg.settled);
            let by = dt / SETTLE_SECS;
            seg.shade += (target - seg.shade).clamp(-by, by);
            for (_, age) in &mut seg.words {
                *age += dt;
            }
            if seg.words.iter().all(|(_, age)| *age >= WORD_SECS) {
                seg.words.clear();
            }
        }
        for turn in &mut self.turns[turns..] {
            turn.age += dt;
        }
        for glide in &mut self.glides {
            glide.age += dt;
        }
        self.glides.retain(|glide| glide.age < ENTER_SECS);
        self.moving_from = (
            segs + self.segs[segs..]
                .iter()
                .position(Seg::moving)
                .unwrap_or(self.segs.len() - segs),
            turns
                + self.turns[turns..]
                    .iter()
                    .position(|turn| turn.age < ENTER_SECS)
                    .unwrap_or(self.turns.len() - turns),
        );
        !self.glides.is_empty() || self.moving_from != (self.segs.len(), self.turns.len())
    }

    /// The rows between two heights.
    pub fn rows_between(&self, top: f32, bottom: f32) -> Range<usize> {
        let from = self.rows.partition_point(|row| row.y + row.h < top);
        let to = self.rows.partition_point(|row| row.y < bottom);
        from..to.max(from)
    }

    /// How far a row still is from its place, and its opacity as it comes in.
    pub fn motion(&self, row: &Row) -> (f32, f32) {
        let key = self.key(row);
        let glide = self.glides.iter().find(|glide| glide.key == key);
        let offset = glide.map_or(0.0, Glide::offset);
        match row.kind {
            RowKind::Turn(i) => {
                let shown = ease_out((self.turns[i].age / ENTER_SECS).min(1.0));
                (offset + ENTER_DROP * (1.0 - shown), shown)
            }
            RowKind::Note(_) => (offset, 1.0),
        }
    }

    pub fn turn_text(&self, turn: &Turn) -> String {
        let texts: Vec<&str> = self.segs[turn.segs.clone()]
            .iter()
            .map(|seg| seg.text.as_str())
            .collect();
        texts.join(" ")
    }

    pub fn speaker(&self, id: &str) -> Option<&Speaker> {
        self.speakers.iter().find(|speaker| speaker.id == id)
    }

    /// The whole transcript as text, `Name: words` for each turn.
    pub fn copy_text(&self) -> String {
        let turns: Vec<String> = self
            .turns
            .iter()
            .map(|turn| {
                let name = (self.speaker(&turn.speaker)).map_or(&turn.speaker, |s| &s.name);
                format!("{name}: {}", self.turn_text(turn))
            })
            .collect();
        turns.join("\n\n")
    }
}

// Words that weren't in the segment before, coming in one after the other.
fn new_words(text: &str, before: Option<&Seg>) -> Vec<(usize, f32)> {
    let starts = |text: &str| -> Vec<usize> {
        let mut blank = true;
        text.char_indices()
            .filter(|(_, c)| {
                let starts = blank && !c.is_whitespace();
                blank = c.is_whitespace();
                starts
            })
            .map(|(i, _)| i)
            .collect()
    };
    let known: HashSet<usize> = before
        .map(|seg| starts(&seg.text).into_iter().collect())
        .unwrap_or_default();
    let words = starts(text);
    let fresh = words.iter().filter(|start| !known.contains(start)).count();
    let stagger = (BURST_SECS / fresh.max(1) as f32).clamp(STAGGER_SECS.0, STAGGER_SECS.1);
    let mut delay = 0.0;
    words
        .into_iter()
        .filter_map(|start| {
            if known.contains(&start) {
                let words = &before?.words;
                return words.iter().find(|(s, _)| *s == start).copied();
            }
            delay += stagger;
            Some((start, stagger - delay))
        })
        .collect()
}

/// Breaks text into lines no wider than `width`, with `space` between its parts.
pub fn wrap<'a>(
    texts: impl Iterator<Item = (usize, &'a [Piece])>,
    space: f32,
    width: f32,
) -> Vec<Vec<Span>> {
    let mut lines: Vec<Vec<Span>> = Vec::new();
    let mut x = 0.0;
    let mut gap = 0.0;
    for (seg, pieces) in texts {
        if x > 0.0 {
            gap = space;
        }
        let mut start = 0;
        for piece in pieces {
            let end = piece.end as usize;
            if piece.blank {
                gap += piece.width;
            } else {
                if x == 0.0 || x + gap + piece.width > width {
                    lines.push(Vec::new());
                    (x, gap) = (0.0, 0.0);
                }
                x += gap;
                gap = 0.0;
                if let Some(line) = lines.last_mut() {
                    match line.last_mut() {
                        Some(span) if span.seg == seg => span.range.end = end,
                        _ => line.push(Span {
                            seg,
                            range: start..end,
                            x,
                        }),
                    }
                }
                x += piece.width;
            }
            start = end;
        }
    }
    lines
}

// Recording tracks keep fixed colors; detected speakers take the rest.
fn colored(speakers: &[Speaker]) -> Vec<Speaker> {
    let taken: Vec<&str> = speakers.iter().filter_map(|s| s.color.as_deref()).collect();
    let mut free = SPEAKER_COLORS.iter().filter(|color| !taken.contains(color));
    speakers
        .iter()
        .enumerate()
        .map(|(i, speaker)| {
            let color = speaker.color.clone().unwrap_or_else(|| {
                let color = free
                    .next()
                    .unwrap_or(&SPEAKER_COLORS[i % SPEAKER_COLORS.len()]);
                color.to_string()
            });
            Speaker {
                color: Some(color),
                ..speaker.clone()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::recording::live::{LiveSegment, LiveStatus};

    fn segment(id: &str, speaker: &str, start_ms: u64, text: &str, settled: bool) -> LiveSegment {
        LiveSegment {
            id: id.into(),
            start_ms,
            end_ms: start_ms + 500,
            text: text.into(),
            speaker_id: speaker.into(),
            settled,
        }
    }

    fn change(from_index: usize, segments: Vec<LiveSegment>) -> LiveTranscript {
        let speaker = |id: &str| Speaker {
            id: id.into(),
            name: id.to_uppercase(),
            color: None,
        };
        LiveTranscript {
            revision: 1,
            from_index,
            segments,
            speakers: vec![speaker("a"), speaker("b")],
            active_speaker_id: None,
            status: LiveStatus::Live,
        }
    }

    fn sizes(width: f32) -> Sizes {
        Sizes {
            face: Face::ui(13.0, 19.0),
            width,
            turn: 44.0,
            note: 32.0,
            pad: 16.0,
        }
    }

    // What's on each line, as it would be drawn.
    fn lines(doc: &Doc) -> Vec<String> {
        let line = |spans: &Vec<Span>| {
            let texts: Vec<&str> = spans
                .iter()
                .map(|span| &doc.segs[span.seg].text[span.range.clone()])
                .collect();
            texts.join("|")
        };
        doc.turns
            .iter()
            .flat_map(|t| t.lines.iter().map(line))
            .collect()
    }

    #[test]
    fn a_changed_tail_ends_up_like_a_fresh_layout() {
        let engine = Mutex::new(TextEngine::new("en"));
        let start = vec![
            segment("1", "a", 0, "Thanks for joining everyone today.", true),
            segment("2", "a", 600, "Let's start.", true),
            segment("3", "b", 1200, "Sounds good to", false),
        ];
        let tail = vec![
            segment("3", "b", 1200, "Sounds good to me, thanks.", true),
            segment("4", "b", 1800, "日本語のテキストも折り返します。", true),
            segment("5", "a", 2400, "Great.", false),
        ];
        let mut doc = Doc::new(sizes(150.0));
        doc.apply(&change(0, start.clone()), false, &engine);
        doc.apply(&change(2, tail.clone()), true, &engine);
        let mut fresh = Doc::new(sizes(150.0));
        let all = start[..2].iter().chain(&tail).cloned().collect();
        fresh.apply(&change(0, all), false, &engine);
        assert_eq!(lines(&doc), lines(&fresh));
        assert_eq!(doc.height, fresh.height);
        assert_eq!(doc.turns.len(), 3);

        // Shorter than before, as when provisional text is taken back.
        doc.apply(&change(1, Vec::new()), true, &engine);
        assert_eq!(doc.turns.len(), 1);
        doc.step(1.0);
        assert!(!doc.step(1.0));
    }

    #[test]
    fn provisional_text_keeps_its_speaker_until_it_settles() {
        let engine = Mutex::new(TextEngine::new("en"));
        let mut doc = Doc::new(sizes(300.0));
        doc.apply(
            &change(0, vec![segment("1", "a", 0, "Hi", false)]),
            true,
            &engine,
        );
        doc.apply(
            &change(0, vec![segment("1", "b", 0, "Hi", false)]),
            true,
            &engine,
        );
        assert_eq!(doc.turns[0].speaker, "a");
        doc.apply(
            &change(0, vec![segment("1", "b", 0, "Hi", true)]),
            true,
            &engine,
        );
        assert_eq!(doc.turns[0].speaker, "b");
    }
}
