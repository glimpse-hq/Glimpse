//! Text shaping and rasterizing for the native windows, with the app's type scale.

use cosmic_text::{
    Align, Attrs, Buffer, CacheKey, CacheKeyFlags, Family, FeatureTag, Font, FontSystem,
    LayoutGlyph, LayoutRun, Metrics, Shaping, SwashCache, SwashContent, SwashImage, Weight, Wrap,
    fontdb,
};
use std::sync::Arc;

// The CSS stack is "Inter", "SF Pro Display", system-ui: system-ui is SF on macOS and Segoe UI on Windows.
const FAMILIES: &[&str] = &["Inter", "SF Pro Display", SYSTEM_MAC, "Segoe UI"];
const SYSTEM_MAC: &str = ".SF NS";
const SATOSHI: &[u8] = include_bytes!("../../../public/fonts/Satoshi-Regular.woff2");

/// The `ui-text-*` classes the toast uses, and the expanded pill's text, in points.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Body,
    BodySm,
    BodySmMedium,
    LabelMedium,
    Pill,
}

impl Style {
    fn face(self) -> Face {
        match self {
            Style::Body => Face::ui(13.0, 19.0),
            Style::Pill => Face {
                spacing: -0.01,
                ..Face::ui(13.0, 19.5)
            },
            Style::BodySm => Face::ui(12.0, 18.0),
            Style::BodySmMedium => Face::ui(12.0, 18.0).medium(),
            Style::LabelMedium => Face::ui(11.0, 16.0).medium(),
        }
    }
}

/// A font, its size and its line height in points.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Face {
    pub size: f32,
    pub line: f32,
    medium: bool,
    tabular: bool,
    satoshi: bool,
    /// Letter spacing in em.
    spacing: f32,
}

impl std::hash::Hash for Face {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        (
            self.size.to_bits(),
            self.line.to_bits(),
            self.spacing.to_bits(),
        )
            .hash(state);
        (self.medium, self.tabular, self.satoshi).hash(state);
    }
}

impl Face {
    pub const fn ui(size: f32, line: f32) -> Self {
        Self {
            size,
            line,
            medium: false,
            tabular: false,
            satoshi: false,
            spacing: 0.0,
        }
    }

    pub const fn medium(self) -> Self {
        Self {
            medium: true,
            ..self
        }
    }

    pub const fn tabular(self) -> Self {
        Self {
            tabular: true,
            ..self
        }
    }

    pub const fn satoshi(self) -> Self {
        Self {
            satoshi: true,
            ..self
        }
    }

    pub fn scaled(self, by: f32) -> Self {
        Self {
            size: self.size * by,
            line: self.line * by,
            ..self
        }
    }

    fn metrics(self) -> Metrics {
        Metrics::new(self.size, self.line)
    }

    // Satoshi only ships regular and bold here, and CSS picks regular for 500.
    fn weight(self) -> Weight {
        if self.medium && !self.satoshi {
            Weight::MEDIUM
        } else {
            Weight::NORMAL
        }
    }

    // WebKit draws SF below 17 pt at its 17 pt optical size, plus the font's `trak` tracking.
    // cosmic-text only varies weight, so its default 28 pt design is spaced out to the same
    // width, measured against CoreText.
    fn sf_spacing(self) -> f32 {
        const KNOTS: [(f32, f32); 6] = [
            (10.34, 0.0686),
            (11.0, 0.0653),
            (12.0, 0.0594),
            (13.0, 0.0535),
            (14.0, 0.0486),
            (15.12, 0.0437),
        ];
        let after = KNOTS
            .iter()
            .position(|(size, _)| *size >= self.size)
            .unwrap_or(KNOTS.len() - 1)
            .max(1);
        let ((x0, y0), (x1, y1)) = (KNOTS[after - 1], KNOTS[after]);
        let along = ((self.size - x0) / (x1 - x0)).clamp(0.0, 1.0);
        y0 + (y1 - y0) * along - if self.medium { 0.002 } else { 0.0 } + self.spacing
    }
}

/// One shaped line, in points from its left edge and its baseline.
pub struct Run {
    pub glyphs: Vec<LayoutGlyph>,
    pub width: f32,
    /// How far under the line's top the baseline sits.
    pub baseline: f32,
}

/// A piece of text a line can break after.
#[derive(Clone, Copy, Debug)]
pub struct Piece {
    pub end: u32,
    pub width: f32,
    pub blank: bool,
}

/// Shaped text with its size in points.
#[derive(Clone)]
pub struct Text {
    pub(super) buffer: Buffer,
    pub width: f32,
    pub height: f32,
}

struct Fonts {
    system: FontSystem,
    family: Option<&'static str>,
    satoshi: bool,
    // SF's cmap: only its own glyphs get its tracking, not Japanese or Arabic fallbacks.
    sf: Option<Arc<Font>>,
}

impl Fonts {
    fn attrs(&self, face: Face) -> Attrs<'static> {
        let family = if face.satoshi && self.satoshi {
            Some("Satoshi")
        } else {
            self.family
        };
        let mut attrs = Attrs::new()
            .family(family.map_or(Family::SansSerif, Family::Name))
            .weight(face.weight())
            .cache_key_flags(CacheKeyFlags::DISABLE_HINTING);
        if face.tabular {
            attrs.font_features.enable(FeatureTag::new(b"tnum"));
        }
        attrs
    }

    // Splits `text` so only what SF itself draws gets its tracking.
    fn push_spans<'t>(
        &self,
        text: &'t str,
        face: Face,
        attrs: &Attrs<'static>,
        spans: &mut Vec<(&'t str, Attrs<'static>)>,
    ) {
        let Some(sf) = self.sf.as_ref().filter(|_| !(face.satoshi && self.satoshi)) else {
            spans.push((text, attrs.clone()));
            return;
        };
        let charmap = sf.as_swash().charmap();
        let tracked = attrs.clone().letter_spacing(face.sf_spacing());
        let mut start = 0;
        let mut covered = None;
        for (i, ch) in text.char_indices() {
            let here = ch.is_whitespace() || charmap.map(ch) != 0;
            if covered.is_some_and(|c| c != here) {
                let span = if here { attrs.clone() } else { tracked.clone() };
                spans.push((&text[start..i], span));
                start = i;
            }
            covered = Some(here);
        }
        let span = if covered == Some(true) {
            tracked
        } else {
            attrs.clone()
        };
        spans.push((&text[start..], span));
    }

    // Shapes `text` as one line that never wraps.
    fn line(&mut self, text: &str, face: Face) -> Buffer {
        let attrs = self.attrs(face);
        let mut spans = Vec::new();
        self.push_spans(text, face, &attrs, &mut spans);
        let mut buffer = Buffer::new_empty(face.metrics());
        let mut borrowed = buffer.borrow_with(&mut self.system);
        borrowed.set_wrap(Wrap::None);
        borrowed.set_rich_text(spans, &attrs, Shaping::Advanced, None);
        borrowed.shape_until_scroll(false);
        buffer
    }
}

pub struct TextEngine {
    locale: String,
    fonts: Option<Fonts>,
    cache: SwashCache,
}

impl TextEngine {
    /// `locale` is the app's language, which picks Japanese or Chinese glyphs for shared characters.
    pub fn new(locale: &str) -> Self {
        Self {
            locale: locale.to_string(),
            fonts: None,
            cache: SwashCache::new(),
        }
    }

    fn fonts(&mut self) -> &mut Fonts {
        self.fonts.get_or_insert_with(|| {
            let mut db = fontdb::Database::new();
            db.load_system_fonts();
            let satoshi = wuff::decompress_woff2(SATOSHI)
                .inspect_err(|err| tracing::error!("[NativeUI] can't read Satoshi: {err:?}"))
                .is_ok_and(|font| {
                    // The file's own name table is stripped.
                    let source = fontdb::Source::Binary(Arc::new(font));
                    for id in db.load_font_source(source) {
                        if let Some(mut face) = db.face(id).cloned() {
                            db.remove_face(id);
                            for (name, _) in &mut face.families {
                                "Satoshi".clone_into(name);
                            }
                            db.push_face_info(face);
                        }
                    }
                    true
                });
            let mut system = FontSystem::new_with_locale_and_db(self.locale.clone(), db);
            let face = |name: &str| {
                system
                    .db()
                    .faces()
                    .find(|f| {
                        f.style == fontdb::Style::Normal
                            && f.families.iter().any(|(n, _)| n == name)
                    })
                    .map(|f| f.id)
            };
            let family = FAMILIES.iter().copied().find(|name| face(name).is_some());
            let sf = (family == Some(SYSTEM_MAC))
                .then(|| face(SYSTEM_MAC))
                .flatten()
                .and_then(|id| system.get_font(id, Weight::NORMAL));
            Fonts {
                system,
                family,
                satoshi,
                sf,
            }
        })
    }

    /// Shapes `text`, which has no line breaks, as one line.
    pub fn run(&mut self, text: &str, face: Face) -> Run {
        let buffer = self.fonts().line(text, face);
        let (mut glyphs, mut width, mut baseline) = (Vec::new(), 0.0, face.line * 0.75);
        if let Some(run) = buffer.layout_runs().next() {
            glyphs = run.glyphs.to_vec();
            (width, baseline) = (run.line_w, run.line_y);
        }
        Run {
            glyphs,
            width,
            baseline,
        }
    }

    /// The pieces of `text` a line can break between, and their widths. A piece too long for a
    /// narrow line, like a URL, is cut between its letters.
    pub fn measure(&mut self, text: &str, face: Face) -> Vec<Piece> {
        const LONG: f32 = 230.0;
        let buffer = self.fonts().line(text, face);
        let mut pieces = Vec::new();
        let words = buffer
            .lines
            .first()
            .and_then(|line| line.shape_opt())
            .into_iter()
            .flat_map(|shape| &shape.spans)
            .flat_map(|span| &span.words);
        for word in words {
            let width = word.width(face.size);
            let (Some(start), Some(end)) = (
                word.glyphs.iter().map(|g| g.start).min(),
                word.glyphs.iter().map(|g| g.end).max(),
            ) else {
                continue;
            };
            if word.blank || width < LONG {
                pieces.push((start, end, width, word.blank));
            } else {
                for glyph in &word.glyphs {
                    let width = glyph.width(face.size);
                    match pieces.last_mut() {
                        Some((start, _, w, _)) if *start == glyph.start => *w += width,
                        _ => pieces.push((glyph.start, glyph.end, width, false)),
                    }
                }
            }
        }
        // Right-to-left words come in drawing order.
        pieces.sort_by_key(|(start, ..)| *start);
        pieces
            .into_iter()
            .map(|(_, end, width, blank)| Piece {
                end: end as u32,
                width,
                blank,
            })
            .collect()
    }

    /// Rasterizes one glyph without keeping it, for callers with their own atlas.
    pub(super) fn raster(&mut self, key: CacheKey) -> Option<SwashImage> {
        let fonts = self.fonts.as_mut()?;
        self.cache.get_image_uncached(&mut fonts.system, key)
    }

    /// Shapes `text`, wrapping at `max_width` points like `overflow-wrap: break-word`.
    pub fn shape(&mut self, text: &str, style: Style, max_width: Option<f32>) -> Text {
        // The page is dir="ltr" in every language, so an Arabic line still starts on the left.
        self.shape_with(text, style, max_width, None, "\u{200E}")
    }

    /// Shapes `text` in lines `width` points wide, each centered.
    pub fn shape_centered(&mut self, text: &str, style: Style, width: f32) -> Text {
        self.shape_with(text, style, Some(width), Some(Align::Center), "")
    }

    fn shape_with(
        &mut self,
        text: &str,
        style: Style,
        max_width: Option<f32>,
        align: Option<Align>,
        lead: &'static str,
    ) -> Text {
        let face = style.face();
        let fonts = self.fonts();
        let attrs = fonts.attrs(face);
        let mut spans: Vec<(&str, Attrs)> = vec![(lead, attrs.clone())];
        fonts.push_spans(text, face, &attrs, &mut spans);
        let system = &mut fonts.system;
        let mut buffer = Buffer::new(system, face.metrics());
        let mut buffer_ref = buffer.borrow_with(system);
        buffer_ref.set_wrap(Wrap::WordOrGlyph);
        buffer_ref.set_size(max_width, None);
        buffer_ref.set_rich_text(spans, &attrs, Shaping::Advanced, align);
        buffer_ref.shape_until_scroll(false);
        let (width, height) = buffer
            .layout_runs()
            .fold((0.0f32, 0.0f32), |(w, h), run: LayoutRun| {
                (w.max(run.line_w), h + run.line_height)
            });
        Text {
            buffer,
            width,
            height,
        }
    }

    /// Draws `text` with its top left at `origin` points into a premultiplied RGBA image.
    pub(super) fn draw(
        &mut self,
        text: &Text,
        origin: (f32, f32),
        color: [u8; 3],
        scale: f32,
        image: &mut Image,
    ) {
        self.draw_glyphs(text, origin, color, scale, &mut [image], |_| 0);
    }

    /// Draws glyphs of `text` that start before byte `split` into the first image, the rest
    /// into the second. `text` was shaped without a leading mark, so its bytes are the string's.
    pub(super) fn draw_split(
        &mut self,
        text: &Text,
        origin: (f32, f32),
        color: [u8; 3],
        scale: f32,
        split: usize,
        (before, after): (&mut Image, &mut Image),
    ) {
        let starts = line_starts(text);
        self.draw_glyphs(
            text,
            origin,
            color,
            scale,
            &mut [before, after],
            |(line, start)| {
                let byte = starts.get(line).copied().unwrap_or(0) + start;
                usize::from(byte >= split)
            },
        );
    }

    // Draws each glyph into the image `pick` chooses from its line index and byte offset in that line.
    fn draw_glyphs(
        &mut self,
        text: &Text,
        origin: (f32, f32),
        color: [u8; 3],
        scale: f32,
        images: &mut [&mut Image],
        pick: impl Fn((usize, usize)) -> usize,
    ) {
        let Some(Fonts { system: fonts, .. }) = self.fonts.as_mut() else {
            return;
        };
        for run in text.buffer.layout_runs() {
            // Lines wholly above or below the image cost nothing to skip.
            let top = (origin.1 + run.line_top) * scale;
            if top + run.line_height * scale < 0.0 {
                continue;
            }
            for glyph in run.glyphs {
                let image = &mut *images[pick((run.line_i, glyph.start))];
                let baseline = ((origin.1 + run.line_y) * scale).round();
                let physical = glyph.physical((origin.0 * scale, baseline), scale);
                // Below 2x, hinted outlines sit on the pixel grid like the system's own text.
                let mut key = physical.cache_key;
                if scale < 2.0 {
                    key.flags.remove(CacheKeyFlags::DISABLE_HINTING);
                }
                let Some(raster) = self.cache.get_image(fonts, key) else {
                    continue;
                };
                let premultiplied = premultiplied(raster);
                let left = physical.x + raster.placement.left;
                let top_px = physical.y - raster.placement.top;
                let (w, h) = (
                    raster.placement.width as i32,
                    raster.placement.height as i32,
                );
                for y in 0..h {
                    for x in 0..w {
                        let i = (y * w + x) as usize;
                        let src = match raster.content {
                            SwashContent::Mask => {
                                let a = raster.data[i] as u32;
                                [
                                    color[0] as u32 * a / 255,
                                    color[1] as u32 * a / 255,
                                    color[2] as u32 * a / 255,
                                    a,
                                ]
                            }
                            SwashContent::Color => {
                                let p = &raster.data[i * 4..i * 4 + 4];
                                let a = p[3] as u32;
                                let k = if premultiplied { 255 } else { a };
                                [
                                    p[0] as u32 * k / 255,
                                    p[1] as u32 * k / 255,
                                    p[2] as u32 * k / 255,
                                    a,
                                ]
                            }
                            SwashContent::SubpixelMask => continue,
                        };
                        image.blend(left + x, top_px + y, src);
                    }
                }
            }
        }
    }
}

/// Color outlines (Segoe UI Emoji) come premultiplied, bitmaps (Apple Color Emoji) don't.
/// cosmic-text doesn't re-export swash's `Source`, so its variant is read by name.
pub(super) fn premultiplied(raster: &SwashImage) -> bool {
    format!("{:?}", raster.source).starts_with("ColorOutline")
}

// Where each paragraph starts in the shaped string.
fn line_starts(text: &Text) -> Vec<usize> {
    let mut starts = Vec::with_capacity(text.buffer.lines.len());
    let mut at = 0;
    for line in &text.buffer.lines {
        starts.push(at);
        at += line.text().len() + line.ending().as_str().len();
    }
    starts
}

/// One laid out line: its top in points, and each glyph's byte in the string and left edge.
pub(super) struct LineGlyphs {
    pub top: f32,
    pub height: f32,
    pub glyphs: Vec<(usize, f32)>,
}

/// The lines of `text` as laid out, top to bottom.
pub(super) fn lines(text: &Text) -> Vec<LineGlyphs> {
    let starts = line_starts(text);
    text.buffer
        .layout_runs()
        .map(|run| LineGlyphs {
            top: run.line_top,
            height: run.line_height,
            glyphs: run
                .glyphs
                .iter()
                .map(|g| (starts.get(run.line_i).copied().unwrap_or(0) + g.start, g.x))
                .collect(),
        })
        .collect()
}

/// A premultiplied RGBA8 image.
pub(super) struct Image {
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u8>,
}

impl Image {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width,
            height,
            pixels: vec![0; (width * height * 4) as usize],
        }
    }

    fn blend(&mut self, x: i32, y: i32, src: [u32; 4]) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 || src[3] == 0 {
            return;
        }
        let i = ((y as u32 * self.width + x as u32) * 4) as usize;
        let inv = 255 - src[3];
        for (c, s) in src.iter().enumerate() {
            let d = self.pixels[i + c] as u32;
            self.pixels[i + c] = (s + (d * inv + 127) / 255).min(255) as u8;
        }
    }
}
