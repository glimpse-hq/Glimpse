// Rectangles, borders, shadows, icons and glyphs, one instance each, painted in order.

struct U {
  view: vec4f,   // window width px, height px, pixels per pt, spinner angle
  panel: vec4f,  // left, top, right, bottom px
  look: vec4f,   // panel radius px, fade top px, fade bottom px, fade length px
  pulse: vec4f,  // opacity, ring spread px, ring alpha, unused
}
@group(0) @binding(0) var<uniform> u: U;
@group(0) @binding(1) var atlas: texture_2d<f32>;
@group(0) @binding(2) var atlas_sampler: sampler;

const FILL = 0u;
const STROKE = 1u;
const SHADOW = 2u;
const MASK = 3u;
const COLOR = 4u;
const PULSE = 5u;
const SPIN = 6u;
const IN_PANEL = 1u;
const IN_LIST = 2u;
const RED = vec3f(255.0, 59.0, 48.0) / 255.0;

struct In {
  @location(0) rect: vec4f,   // left, top, width, height px
  @location(1) uv: vec4f,     // the same in atlas texels
  @location(2) color: vec4f,  // straight alpha
  @location(3) more: vec4f,   // corner radius px; stroke width, blur or sigma px; kind; flags
  @location(4) clip: vec4f,   // left, top, right, bottom px
}

struct Out {
  @builtin(position) at: vec4f,
  @location(0) @interpolate(flat) rect: vec4f,
  @location(1) @interpolate(flat) uv: vec4f,
  @location(2) @interpolate(flat) color: vec4f,
  @location(3) @interpolate(flat) more: vec4f,
  @location(4) @interpolate(flat) clip: vec4f,
}

@vertex
fn vs(@builtin(vertex_index) i: u32, in: In) -> Out {
  let kind = u32(in.more.z);
  var pad = 1.0;
  if (kind == SHADOW) { pad = in.more.y * 3.0; }
  if (kind == PULSE) { pad = u.pulse.y + 1.0; }
  if (kind == MASK || kind == COLOR) { pad = ceil(in.more.y * 2.0); }
  let corner = vec2f(f32(i & 1u), f32(i >> 1u));
  let p = in.rect.xy - pad + corner * (in.rect.zw + 2.0 * pad);
  var out: Out;
  out.at = vec4f(p / u.view.xy * vec2f(2.0, -2.0) + vec2f(-1.0, 1.0), 0.0, 1.0);
  out.rect = in.rect;
  out.uv = in.uv;
  out.color = in.color;
  out.more = in.more;
  out.clip = in.clip;
  return out;
}

fn sd_rect(p: vec2f, rect: vec4f, r: f32) -> f32 {
  let half = rect.zw * 0.5;
  let q = abs(p - rect.xy - half) - half + vec2f(r);
  return length(max(q, vec2f(0.0))) + min(max(q.x, q.y), 0.0) - r;
}

fn cover(d: f32) -> f32 {
  return clamp(0.5 - d, 0.0, 1.0);
}

fn erf(x: vec2f) -> vec2f {
  let a = abs(x);
  var r = 1.0 + (0.278393 + (0.230389 + 0.078108 * (a * a)) * a) * a;
  r *= r;
  return sign(x) - sign(x) / (r * r);
}

// The Gaussian blur of a rounded rectangle: exact along x, sampled along y.
fn shadow(p: vec2f, rect: vec4f, r: f32, sigma: f32) -> f32 {
  let half = rect.zw * 0.5;
  let q = p - rect.xy - half;
  let start = clamp(-3.0 * sigma, q.y - half.y, q.y + half.y);
  let end = clamp(3.0 * sigma, q.y - half.y, q.y + half.y);
  let step = (end - start) / 6.0;
  var y = start + step * 0.5;
  var sum = 0.0;
  for (var i = 0; i < 6; i++) {
    let delta = min(half.y - r - abs(q.y - y), 0.0);
    let curved = half.x - r + sqrt(max(0.0, r * r - delta * delta));
    let ends = 0.5 + 0.5 * erf((q.x + vec2f(-curved, curved)) * (0.70710678 / sigma));
    sum += (ends.y - ends.x) * exp(-(y * y) / (2.0 * sigma * sigma)) / (2.50662827 * sigma) * step;
    y += step;
  }
  return sum;
}

fn texel(p: vec2f, in: Out) -> vec4f {
  let at = (p - in.rect.xy) / in.rect.zw;
  if (any(at < vec2f(0.0)) || any(at > vec2f(1.0))) {
    return vec4f(0.0);
  }
  return textureSampleLevel(atlas, atlas_sampler, (in.uv.xy + at * in.uv.zw) / vec2f(textureDimensions(atlas)), 0.0);
}

fn image(p: vec2f, in: Out) -> vec4f {
  let blur = in.more.y;
  if (blur < 0.05) {
    return texel(p, in);
  }
  var sum = texel(p, in) * 2.0;
  for (var i = 0; i < 8; i++) {
    let a = f32(i) * 0.7853982;
    let o = vec2f(cos(a), sin(a)) * blur;
    sum += texel(p + o * 0.7, in) * 1.25 + texel(p + o * 1.5, in) * 0.6;
  }
  return sum / 16.8;
}

@fragment
fn fs(in: Out) -> @location(0) vec4f {
  let p = in.at.xy;
  let kind = u32(in.more.z);
  let flags = u32(in.more.w);
  var a = clamp(min(p.x - in.clip.x, in.clip.z - p.x) + 0.5, 0.0, 1.0)
    * clamp(min(p.y - in.clip.y, in.clip.w - p.y) + 0.5, 0.0, 1.0);
  if ((flags & IN_PANEL) != 0u) {
    a *= cover(sd_rect(p, vec4f(u.panel.xy, u.panel.zw - u.panel.xy), u.look.x));
  }
  if ((flags & IN_LIST) != 0u) {
    a *= clamp((p.y - u.look.y) / u.look.w, 0.0, 1.0) * clamp((u.look.z - p.y) / u.look.w, 0.0, 1.0);
  }
  if (a <= 0.0) {
    discard;
  }
  a *= in.color.a;
  var rgb = in.color.rgb;
  if (kind == FILL) {
    a *= cover(sd_rect(p, in.rect, in.more.x));
  } else if (kind == STROKE) {
    let d = sd_rect(p, in.rect, in.more.x);
    a *= cover(d) * (1.0 - cover(d + in.more.y));
  } else if (kind == SHADOW) {
    a *= shadow(p, in.rect, in.more.x, in.more.y);
  } else if (kind == MASK) {
    a *= image(p, in).a;
  } else if (kind == COLOR) {
    let c = image(p, in);
    return c * a;
  } else if (kind == PULSE) {
    let d = sd_rect(p, in.rect, in.more.x);
    let dot = cover(d);
    let ring = (cover(d - u.pulse.y) - dot) * u.pulse.z;
    return vec4f(rgb * dot + RED * ring, dot + ring) * a * u.pulse.x;
  } else {
    let mid = in.rect.xy + in.rect.zw * 0.5;
    let c = cos(u.view.w);
    let s = sin(u.view.w);
    let q = p - mid;
    a *= texel(mid + vec2f(c * q.x + s * q.y, c * q.y - s * q.x), in).a;
  }
  return vec4f(rgb * a, a);
}
