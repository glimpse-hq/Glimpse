//! Draws shapes, icons and text into a window: a list of rectangles, painted in one call, with
//! glyphs and icons kept in an atlas.

use super::gpu::{Drawn, Gpu, Held, Screen, Target};
use super::icons::Icon;
use super::text::{self, Face, Run, TextEngine};
use cosmic_text::{CacheKey, CacheKeyFlags, SwashContent};
use parking_lot::Mutex;
use std::collections::HashMap;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::Arc;
use std::sync::mpsc::SyncSender;

const FILL: f32 = 0.0;
const STROKE: f32 = 1.0;
const SHADOW: f32 = 2.0;
const MASK: f32 = 3.0;
const COLOR: f32 = 4.0;
const PULSE: f32 = 5.0;
const SPIN: f32 = 6.0;
/// Cut to the panel's rounded corners.
pub const IN_PANEL: u8 = 1;
/// Faded at the list's top and bottom.
pub const IN_LIST: u8 = 2;

const FLOATS: usize = 20;
const STRIDE: u64 = FLOATS as u64 * 4;
const UNIFORM_FLOATS: usize = 16;
const ATLAS: u32 = 1024;
const MAX_ATLAS: u32 = 4096;
// Frames a shaped line is kept after it was last drawn.
const KEEP_RUNS: u64 = 240;

#[derive(Clone, Copy, PartialEq, Debug, Default)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self { x, y, w, h }
    }

    pub fn contains(&self, x: f32, y: f32) -> bool {
        x >= self.x && x < self.x + self.w && y >= self.y && y < self.y + self.h
    }

    pub fn right(&self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(&self) -> f32 {
        self.y + self.h
    }

    pub fn center(&self) -> (f32, f32) {
        (self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    pub fn inset(&self, by: f32) -> Self {
        Self::new(
            self.x + by,
            self.y + by,
            self.w - 2.0 * by,
            self.h - 2.0 * by,
        )
    }
}

/// sRGB with straight alpha, 0 to 1.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Color(pub [f32; 4]);

impl Color {
    pub const fn hex(rgb: u32) -> Self {
        Self([
            ((rgb >> 16) & 255) as f32 / 255.0,
            ((rgb >> 8) & 255) as f32 / 255.0,
            (rgb & 255) as f32 / 255.0,
            1.0,
        ])
    }

    pub const fn alpha(self, a: f32) -> Self {
        let [r, g, b, _] = self.0;
        Self([r, g, b, a])
    }

    pub fn faded(self, by: f32) -> Self {
        let [r, g, b, a] = self.0;
        Self([r, g, b, a * by])
    }

    /// `t` of the way to `to`.
    pub fn mix(self, to: Self, t: f32) -> Self {
        // A color fading in from nothing keeps its hue.
        let from = if self.0[3] == 0.0 {
            to.alpha(0.0)
        } else {
            self
        };
        Self(std::array::from_fn(|i| {
            from.0[i] + (to.0[i] - from.0[i]) * t
        }))
    }
}

/// How one word of a line is drawn while it comes in.
#[derive(Clone, Copy)]
pub struct Ink {
    pub color: Color,
    pub dy: f32,
    pub blur: f32,
}

/// What everything drawn next has in common.
#[derive(Clone, Copy)]
pub struct Layer {
    pub alpha: f32,
    pub clip: Rect,
    pub flags: u8,
    /// Moves what's drawn, in points.
    pub dy: f32,
    /// Scales what's drawn around a point.
    pub zoom: Option<(f32, f32, f32)>,
}

/// What animates by itself between two layouts, so those frames reuse the last one.
#[derive(Clone, Copy, Default)]
pub struct Loops {
    /// Spinner angle in radians.
    pub angle: f32,
    /// The pulsing dot's opacity, ring spread in points and ring opacity.
    pub pulse: [f32; 3],
}

/// The panel and the list fade in it, in points.
#[derive(Clone, Copy, Default)]
pub struct Frame {
    pub panel: Rect,
    pub radius: f32,
    pub list: Rect,
    pub fade: f32,
}

#[derive(PartialEq, Eq, Hash)]
enum Sprite {
    Glyph(CacheKey),
    Icon(Icon, u32),
}

#[derive(Clone, Copy)]
struct Slot {
    uv: [f32; 4],
    left: i32,
    top: i32,
    color: bool,
}

struct Atlas {
    size: u32,
    slots: HashMap<Sprite, Option<Slot>>,
    // Where the next image goes, and the height of the row it goes in.
    at: (u32, u32),
    row: u32,
    /// An image that didn't fit; the atlas starts over before the next layout.
    full: bool,
    texture: wgpu::Texture,
}

impl Atlas {
    fn new(gpu: &Gpu, size: u32) -> Self {
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            // The pixels are sRGB-encoded and blend as stored, like the browser's canvas.
            format: wgpu::TextureFormat::Rgba8Unorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        Self {
            size,
            slots: HashMap::new(),
            at: (0, 0),
            row: 0,
            full: false,
            texture,
        }
    }

    // Puts a premultiplied RGBA image in the atlas, one pixel away from its neighbors.
    fn add(&mut self, gpu: &Gpu, (w, h): (u32, u32), pixels: &[u8]) -> Option<[f32; 4]> {
        if self.at.0 + w > self.size {
            self.at = (0, self.at.1 + self.row + 1);
            self.row = 0;
        }
        if w > self.size || self.at.1 + h > self.size {
            self.full = true;
            return None;
        }
        let (x, y) = self.at;
        gpu.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                origin: wgpu::Origin3d { x, y, z: 0 },
                ..self.texture.as_image_copy()
            },
            pixels,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * 4),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: w,
                height: h,
                depth_or_array_layers: 1,
            },
        );
        self.at.0 += w + 1;
        self.row = self.row.max(h);
        Some([x as f32, y as f32, w as f32, h as f32])
    }
}

/// Shaped lines, kept while they're drawn.
struct Runs {
    engine: &'static Mutex<TextEngine>,
    lines: HashMap<u64, (Arc<Run>, u64)>,
    frame: u64,
}

impl Runs {
    fn get(&mut self, text: &str, face: Face) -> Arc<Run> {
        let mut hasher = DefaultHasher::new();
        text.hash(&mut hasher);
        face.hash(&mut hasher);
        let frame = self.frame;
        let (run, used) = self
            .lines
            .entry(hasher.finish())
            .or_insert_with(|| (Arc::new(self.engine.lock().run(text, face)), frame));
        *used = frame;
        run.clone()
    }
}

/// The instances of one layout.
pub struct Canvas {
    gpu: Arc<Gpu>,
    atlas: Atlas,
    runs: Runs,
    data: Vec<f32>,
    pub scale: f32,
    pub layer: Layer,
}

impl Canvas {
    fn new(gpu: &Arc<Gpu>, engine: &'static Mutex<TextEngine>) -> Self {
        Self {
            gpu: gpu.clone(),
            atlas: Atlas::new(gpu, ATLAS),
            runs: Runs {
                engine,
                lines: HashMap::new(),
                frame: 0,
            },
            data: Vec::new(),
            scale: 1.0,
            layer: Layer {
                alpha: 1.0,
                clip: Rect::default(),
                flags: 0,
                dy: 0.0,
                zoom: None,
            },
        }
    }

    fn begin(&mut self, size: (u32, u32), scale: f32) {
        if self.atlas.full {
            let size = if self.atlas.size < MAX_ATLAS {
                self.atlas.size * 2
            } else {
                MAX_ATLAS
            };
            self.atlas = Atlas::new(&self.gpu, size);
        }
        self.runs.frame += 1;
        let oldest = self.runs.frame.saturating_sub(KEEP_RUNS);
        if self.runs.frame.is_multiple_of(KEEP_RUNS) {
            self.runs.lines.retain(|_, (_, used)| *used >= oldest);
        }
        self.data.clear();
        self.scale = scale;
        self.layer = Layer {
            alpha: 1.0,
            clip: Rect::new(0.0, 0.0, size.0 as f32 / scale, size.1 as f32 / scale),
            flags: 0,
            dy: 0.0,
            zoom: None,
        };
    }

    /// The nearest whole pixel, in points.
    pub fn snap(&self, v: f32) -> f32 {
        (v * self.scale).round() / self.scale
    }

    /// Draws with the layer changed, then puts it back.
    pub fn with<R>(
        &mut self,
        change: impl FnOnce(&mut Layer),
        draw: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let before = self.layer;
        change(&mut self.layer);
        let result = draw(self);
        self.layer = before;
        result
    }

    fn push(&mut self, rect: [f32; 4], uv: [f32; 4], color: Color, more: [f32; 3]) {
        let layer = self.layer;
        let [r, g, b, a] = color.0;
        let a = a * layer.alpha;
        if a <= 0.002 {
            return;
        }
        let [mut x, mut y, mut w, mut h] = rect;
        let [mut radius, edge, kind] = more;
        if let Some((ox, oy, by)) = layer.zoom {
            let (ox, oy) = (ox * self.scale, oy * self.scale);
            (x, y) = (ox + (x - ox) * by, oy + (y - oy) * by);
            (w, h, radius) = (w * by, h * by, radius * by);
        }
        let clip = layer.clip;
        self.data.extend_from_slice(&[
            x,
            y,
            w,
            h,
            uv[0],
            uv[1],
            uv[2],
            uv[3],
            r,
            g,
            b,
            a,
            radius,
            edge,
            kind,
            f32::from(layer.flags),
            clip.x * self.scale,
            clip.y * self.scale,
            clip.right() * self.scale,
            clip.bottom() * self.scale,
        ]);
    }

    fn shape(&mut self, rect: Rect, radius: f32, edge: f32, kind: f32, color: Color) {
        let (s, dy) = (self.scale, self.layer.dy);
        self.push(
            [rect.x * s, (rect.y + dy) * s, rect.w * s, rect.h * s],
            [0.0; 4],
            color,
            [radius.min(rect.w.min(rect.h) / 2.0) * s, edge * s, kind],
        );
    }

    fn on_pixels(&self, r: Rect) -> Rect {
        let (x, y) = (
            self.snap(r.x),
            self.snap(r.y + self.layer.dy) - self.layer.dy,
        );
        Rect::new(
            x,
            y,
            self.snap(r.right()) - x,
            self.snap(r.bottom() + self.layer.dy) - self.layer.dy - y,
        )
    }

    pub fn fill(&mut self, rect: Rect, radius: f32, color: Color) {
        let rect = self.on_pixels(rect);
        self.shape(rect, radius, 0.0, FILL, color);
    }

    /// A line `width` points thick, inside `rect`.
    pub fn stroke(&mut self, rect: Rect, radius: f32, width: f32, color: Color) {
        let rect = self.on_pixels(rect);
        let width = self.snap(width).max(1.0 / self.scale);
        self.shape(rect, radius, width, STROKE, color);
    }

    /// CSS's `box-shadow: 0 dy blur`.
    pub fn shadow(&mut self, rect: Rect, radius: f32, dy: f32, blur: f32, color: Color) {
        let rect = Rect {
            y: rect.y + dy,
            ..rect
        };
        self.shape(rect, radius, blur / 2.0, SHADOW, color);
    }

    /// A dot that isn't tied to whole pixels.
    pub fn dot(&mut self, center: (f32, f32), size: f32, color: Color) {
        let rect = Rect::new(center.0 - size / 2.0, center.1 - size / 2.0, size, size);
        self.shape(rect, size, 0.0, FILL, color);
    }

    /// A dot that beats with [`Loops::pulse`].
    pub fn pulsing_dot(&mut self, center: (f32, f32), size: f32, color: Color) {
        let rect = Rect::new(center.0 - size / 2.0, center.1 - size / 2.0, size, size);
        self.shape(rect, size, 0.0, PULSE, color);
    }

    pub fn icon(&mut self, icon: Icon, center: (f32, f32), size: f32, color: Color) {
        self.sprite(icon, center, size, MASK, color);
    }

    /// An icon that turns with [`Loops::angle`].
    pub fn spinner(&mut self, icon: Icon, center: (f32, f32), size: f32, color: Color) {
        self.sprite(icon, center, size, SPIN, color);
    }

    fn sprite(&mut self, icon: Icon, center: (f32, f32), size: f32, kind: f32, color: Color) {
        let px = (size * self.scale).round().max(1.0);
        let key = Sprite::Icon(icon, px as u32);
        let Some(slot) = self.slot(key, |_| rasterize_icon(icon, px as u32)) else {
            return;
        };
        let x = (center.0 * self.scale - px / 2.0).round();
        let y = ((center.1 + self.layer.dy) * self.scale - px / 2.0).round();
        self.push([x, y, px, px], slot.uv, color, [0.0, 0.0, kind]);
    }

    fn slot(
        &mut self,
        key: Sprite,
        raster: impl FnOnce(&Mutex<TextEngine>) -> Option<Raster>,
    ) -> Option<Slot> {
        if let Some(slot) = self.atlas.slots.get(&key) {
            return *slot;
        }
        let raster = raster(self.runs.engine);
        let slot = match raster.filter(|r| r.size.0 > 0 && r.size.1 > 0) {
            Some(r) => Some(Slot {
                uv: self.atlas.add(&self.gpu, r.size, &r.pixels)?,
                left: r.left,
                top: r.top,
                color: r.color,
            }),
            None => None,
        };
        self.atlas.slots.insert(key, slot);
        slot
    }

    pub fn run(&mut self, text: &str, face: Face) -> Arc<Run> {
        self.runs.get(text, face)
    }

    pub fn width(&mut self, text: &str, face: Face) -> f32 {
        self.run(text, face).width
    }

    /// Draws one line with its top left at `x`, `top`, and returns its width.
    pub fn text(&mut self, text: &str, face: Face, x: f32, top: f32, color: Color) -> f32 {
        let ink = Ink {
            color,
            dy: 0.0,
            blur: 0.0,
        };
        self.text_with(text, face, x, top, |_| Some(ink))
    }

    /// Draws one line cut with an ellipsis where it doesn't fit in `max` points.
    pub fn text_cut(
        &mut self,
        text: &str,
        face: Face,
        (x, top): (f32, f32),
        max: f32,
        color: Color,
    ) -> f32 {
        let full = self.run(text, face);
        if full.width <= max + 0.5 {
            return self.text(text, face, x, top, color);
        }
        let room = max - self.width("…", face);
        // Glyphs are in drawing order; the cut is where the string leaves the room.
        let end = full
            .glyphs
            .iter()
            .filter(|g| g.x + g.w > room)
            .map(|g| g.start)
            .min()
            .unwrap_or(0);
        let kept = format!("{}…", text[..end].trim_end());
        self.text(&kept, face, x, top, color)
    }

    /// Draws one line, asking `ink` how to draw the glyph at each byte; None leaves it out.
    pub fn text_with(
        &mut self,
        text: &str,
        face: Face,
        x: f32,
        top: f32,
        ink: impl Fn(usize) -> Option<Ink>,
    ) -> f32 {
        let run = self.runs.get(text, face);
        // Every line sits on the same baseline, whatever fonts its characters fall back to.
        let drop = self.runs.get("x", face).baseline;
        let baseline = ((top + self.layer.dy + drop) * self.scale).round();
        let scale = self.scale;
        for glyph in &run.glyphs {
            let Some(ink) = ink(glyph.start) else {
                continue;
            };
            let physical = glyph.physical((x * scale, baseline), scale);
            let mut key = physical.cache_key;
            // Below 2x, hinted outlines sit on the pixel grid like the system's own text.
            if scale < 2.0 {
                key.flags.remove(CacheKeyFlags::DISABLE_HINTING);
            }
            let slot = self.slot(Sprite::Glyph(key), |engine| {
                rasterize_glyph(&mut engine.lock(), key)
            });
            let Some(slot) = slot else { continue };
            let [_, _, w, h] = slot.uv;
            let rect = [
                (physical.x + slot.left) as f32,
                (physical.y - slot.top) as f32 + (ink.dy * scale).round(),
                w,
                h,
            ];
            let kind = if slot.color { COLOR } else { MASK };
            self.push(rect, slot.uv, ink.color, [0.0, ink.blur * scale, kind]);
        }
        run.width
    }
}

struct Raster {
    size: (u32, u32),
    left: i32,
    top: i32,
    color: bool,
    /// Premultiplied RGBA.
    pixels: Vec<u8>,
}

fn rasterize_glyph(engine: &mut TextEngine, key: CacheKey) -> Option<Raster> {
    let image = engine.raster(key)?;
    let color = match image.content {
        SwashContent::Mask => false,
        SwashContent::Color => true,
        SwashContent::SubpixelMask => return None,
    };
    let pixels = if !color {
        image.data.iter().flat_map(|a| [*a; 4]).collect()
    } else if text::premultiplied(&image) {
        image.data
    } else {
        image
            .data
            .as_chunks()
            .0
            .iter()
            .flat_map(|&[r, g, b, a]| {
                let by = |c: u8| (u32::from(c) * u32::from(a) / 255) as u8;
                [by(r), by(g), by(b), a]
            })
            .collect()
    };
    Some(Raster {
        size: (image.placement.width, image.placement.height),
        left: image.placement.left,
        top: image.placement.top,
        color,
        pixels,
    })
}

fn rasterize_icon(icon: Icon, px: u32) -> Option<Raster> {
    let by = px as f32 / 256.0;
    let (mask, _) = zeno::Mask::new(icon.path())
        .transform(Some(zeno::Transform::scale(by, by)))
        .size(px, px)
        .render();
    Some(Raster {
        size: (px, px),
        left: 0,
        top: 0,
        color: false,
        pixels: mask.iter().flat_map(|a| [*a; 4]).collect(),
    })
}

/// Turns canvases into frames in one window.
pub struct Painter {
    screen: Screen,
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    sampler: wgpu::Sampler,
    instances: wgpu::Buffer,
    count: u32,
    bind_group: wgpu::BindGroup,
    /// The atlas `bind_group` holds.
    bound: wgpu::Texture,
    canvas: Canvas,
    frame: Frame,
    size: (u32, u32),
}

impl Painter {
    pub fn new(target: &Target, engine: &'static Mutex<TextEngine>) -> anyhow::Result<Self> {
        let screen = Screen::new(target)?;
        let device = &screen.gpu.device;
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let shader = device.create_shader_module(wgpu::include_wgsl!("canvas.wgsl"));
        let attributes = wgpu::vertex_attr_array![
            0 => Float32x4, 1 => Float32x4, 2 => Float32x4, 3 => Float32x4, 4 => Float32x4
        ];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: None,
            layout: None,
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: STRIDE,
                    step_mode: wgpu::VertexStepMode::Instance,
                    attributes: &attributes,
                })],
                compilation_options: Default::default(),
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                targets: &[Some(wgpu::ColorTargetState {
                    format: screen.format(),
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
                compilation_options: Default::default(),
            }),
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        if let Some(err) = tauri::async_runtime::block_on(scope.pop()) {
            anyhow::bail!("pipeline: {err}");
        }
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (UNIFORM_FLOATS * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let canvas = Canvas::new(&screen.gpu, engine);
        let bound = canvas.atlas.texture.clone();
        let bind_group = bind(device, &pipeline, &uniforms, &bound, &sampler);
        Ok(Self {
            instances: instance_buffer(device, 1024),
            pipeline,
            uniforms,
            sampler,
            count: 0,
            bind_group,
            bound,
            canvas,
            frame: Frame::default(),
            size: (0, 0),
            screen,
        })
    }

    pub fn lost(&self) -> bool {
        self.screen.gpu.lost()
    }

    /// For measuring text between layouts.
    pub fn canvas(&mut self) -> &mut Canvas {
        &mut self.canvas
    }

    /// Lets go of the frames the window holds, until it's drawn again.
    pub fn release(&mut self, target: &Target) {
        self.screen.release(target);
    }

    /// Lays the window out again. `build` draws into the canvas.
    pub fn layout(
        &mut self,
        size: (u32, u32),
        scale: f32,
        mut build: impl FnMut(&mut Canvas) -> Frame,
    ) {
        loop {
            self.canvas.begin(size, scale);
            self.frame = build(&mut self.canvas);
            // A full atlas starts over, larger, until everything on screen fits.
            if !self.canvas.atlas.full || self.canvas.atlas.size == MAX_ATLAS {
                break;
            }
        }
        self.size = size;
        let device = &self.screen.gpu.device;
        if self.bound != self.canvas.atlas.texture {
            self.bound = self.canvas.atlas.texture.clone();
            self.bind_group = bind(
                device,
                &self.pipeline,
                &self.uniforms,
                &self.bound,
                &self.sampler,
            );
        }
        let bytes: Vec<u8> = self
            .canvas
            .data
            .iter()
            .flat_map(|f| f.to_ne_bytes())
            .collect();
        if bytes.len() as u64 > self.instances.size() {
            self.instances =
                instance_buffer(device, (bytes.len() as u64 / STRIDE).next_power_of_two());
        }
        if !bytes.is_empty() {
            self.screen
                .gpu
                .queue
                .write_buffer(&self.instances, 0, &bytes);
        }
        self.count = (self.canvas.data.len() / FLOATS) as u32;
    }

    /// Draws the last layout, with what loops by itself at `loops`.
    pub fn draw(
        &mut self,
        target: &Target,
        loops: Loops,
        hold: Option<&SyncSender<Held>>,
    ) -> Drawn {
        let s = self.canvas.scale;
        let Frame {
            panel,
            radius,
            list,
            fade,
        } = self.frame;
        let [opacity, spread, ring] = loops.pulse;
        let data: [f32; UNIFORM_FLOATS] = [
            self.size.0 as f32,
            self.size.1 as f32,
            s,
            loops.angle,
            panel.x * s,
            panel.y * s,
            panel.right() * s,
            panel.bottom() * s,
            radius * s,
            list.y * s,
            list.bottom() * s,
            fade * s,
            opacity,
            spread * s,
            ring,
            0.0,
        ];
        let bytes: Vec<u8> = data.iter().flat_map(|f| f.to_ne_bytes()).collect();
        self.screen
            .gpu
            .queue
            .write_buffer(&self.uniforms, 0, &bytes);
        let (pipeline, bind_group) = (&self.pipeline, &self.bind_group);
        let (instances, count) = (&self.instances, self.count);
        self.screen.draw(target, self.size, hold, |pass| {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, bind_group, &[]);
            pass.set_vertex_buffer(0, instances.slice(..));
            pass.draw(0..4, 0..count);
        })
    }
}

fn instance_buffer(device: &wgpu::Device, count: u64) -> wgpu::Buffer {
    device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: count * STRIDE,
        usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}

fn bind(
    device: &wgpu::Device,
    pipeline: &wgpu::RenderPipeline,
    uniforms: &wgpu::Buffer,
    atlas: &wgpu::Texture,
    sampler: &wgpu::Sampler,
) -> wgpu::BindGroup {
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[
            wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: 1,
                resource: wgpu::BindingResource::TextureView(
                    &atlas.create_view(&Default::default()),
                ),
            },
            wgpu::BindGroupEntry {
                binding: 2,
                resource: wgpu::BindingResource::Sampler(sampler),
            },
        ],
    })
}
