// The UI's paint pass (src/ui/paint.rs): og-ui's paint arena drawn with one
// pipeline per target format, every variant a branch on the instance's kind,
// so nothing is compiled after boot. Each instance is a box in CSS pixels
// (origin top left, y down) with its clip: a box shaped per corner in a
// colour or an OKLab gamut-mapped gradient (with optional procedural surface
// shading), a border ring (solid, 4-side-colour, or gradient), an exact
// 2D Evan Wallace outer or inset Gaussian box shadow, an MSDF/coverage glyph
// (with optional bg-clip-text gradient fill), a nine-sliced or pixelated
// image, a polyline, a built-in icon, or a group/backdrop composite.
//
// Colours are linear and straight until the end, which encodes them: the
// target stores what is returned, so the pass blends sRGB-encoded values, as
// CSS does. Where the output is no such target, the pass draws a layer that
// fs_layer draws over it (src/ui/paint.rs).
//
// A glyph's coverage, a raster's or a distance field's, goes through
// Skia's text preblend first, with Chrome on Linux's gamma and contrast:
// a port of SkTMaskGamma (Skia,
// src/core/SkMaskGamma.cpp; BSD-3-Clause, Copyright (c) 2011 Google Inc.;
// third_party/skia-mask-gamma), its tables built by paint.rs
// `preblend_table`.

struct PaintFrame {
  // xy: the target in device pixels; z: device pixels per CSS pixel.
  output: vec4<f32>,
  // x: one code value of the target (a gradient's dither); zw: the
  // target's top left on the output, device pixels (a group's layer).
  extra: vec4<f32>,
  // xy: full screen size in device pixels (for scene_depth UV mapping inside layers).
  screen: vec4<f32>,
  // The preblend's eight rows of 256 coverages, a byte each.
  preblend: array<vec4<u32>, 128>,
};
@group(0) @binding(0) var<uniform> frame: PaintFrame;

struct PaintGpu {
  // x, y, width, height, CSS px (a glyph's: its quad).
  rect: vec4<f32>,
  // x0, y0, x1, y1, CSS px.
  clip: vec4<f32>,
  color: vec4<f32>,
  // A glyph's atlas region, u0 v0 u1 v1; or border secondary side colour.
  uv: vec4<f32>,
  // A box's corner radii, top left, top right, bottom right, bottom left.
  r: vec4<f32>,
  // A glyph's weight in x; a border's widths, top right bottom left; a
  // shadow's offset (xy), blur (z) and spread (w); CSS px.
  p: vec4<f32>,
  // x: the kind (0 solid, 1 gradient, 3 icon, 4 border, 5 shadow,
  // 6 inset shadow, 7 image, 8 polyline segment, 9 glyph raster,
  // 10 group composite, 11 iris, 12 dissolve), y and z kind-specific args,
  // w transform index (0 none).
  k: vec4<u32>,
  // Image radial wipe (xyz) or Raster bg-clip-text gradient index + 1 (x);
  // w: mask gradient index + 1 (0 none).
  w: vec4<f32>,
  // x: colour matrix first row in `gradients` + 1;
  // y: rounded clip first row in `gradients` + 1;
  // z: blend mode (0 normal, 1 add, 2 screen, 3 multiply);
  // w: packed corner shape (bits 0..3), corner mask (bits 4..7), surface flags (bits 8..19).
  f: vec4<u32>,
};
// A data texture (data_texture.rs), a quad nine texels in a row
// (paint.rs `PaintGpu`): a vertex stage reads no storage under WebGPU's
// compatibility mode. The fragment stage reads the same array directly
// through `quads_fs` (binding 6), avoiding 9 textureLoads per fragment.
@group(0) @binding(1) var quads: texture_2d<u32>;
// Five entries a gradient: x the angle (radians, CSS: 0 up, clockwise), y
// its first stop, z its stops, w its shape (0 linear, 1 radial, 2 conic);
// then its centre (xy, CSS px from the box's centre) and a radial one's radii
// (zw); then a mask's box (x y w h, CSS px before transforms), its inverse
// linear transform and translation + projective terms (ie, iff, ig, ih). After
// the gradients, five rows a colour matrix: its rows r, g, b, a, then offsets;
// then five rows a rounded clip: its box (x0 y0 x1 y1), its radii, the inverse
// of its homography (linear part a b c d, translation xy + flags/parent zw, and
// projective terms ig ih + det_inv in row 4).
@group(0) @binding(2) var<storage, read> gradients: array<vec4<f32>>;
// Two entries a stop: its colour (linear, straight), then its offset in x.
@group(0) @binding(3) var<storage, read> stops: array<vec4<f32>>;
// Paint-time transforms, two entries each: CSS's matrix a b c d, then e f;
// a data texture (data_texture.rs) the vertex stage reads.
@group(0) @binding(4) var transforms: texture_2d<f32>;
// The quads as a fragment-only storage buffer (3 FS storage buffers total,
// within WebGPU compatibility mode's limit of 4).
@group(0) @binding(5) var<storage, read> quads_fs: array<PaintGpu>;
// Scene linear view depth (prepass `lindepth`, or 1x1 FAR_DEPTH fallback) for
// per-pixel UI depth occlusion (`ROUND_DEPTH`).
@group(0) @binding(6) var scene_depth: texture_2d<f32>;

@group(1) @binding(0) var page: texture_2d<f32>;
@group(1) @binding(1) var page_sampler: sampler;
// x: the distance range in atlas pixels, yz: the atlas size.
@group(1) @binding(2) var<uniform> page_params: vec4<f32>;

struct PaintOut {
  @builtin(position) position: vec4<f32>,
  // The fragment's place in the box, CSS px from its centre.
  @location(0) local: vec2<f32>,
  @location(1) uv: vec2<f32>,
  @location(2) @interpolate(flat, either) index: u32,
  // Device pixels per CSS pixel of the box, its transform's scale included.
  @location(3) @interpolate(flat, either) aa: f32,
  // The fragment's place in CSS px before transforms, which a mask reads.
  @location(4) at: vec2<f32>,
};

fn vs_quad_rect(ii: u32) -> vec4<f32> { return bitcast<vec4<f32>>(textureLoad(quads, data_at(ii * 9u), 0)); }
fn vs_quad_uv(ii: u32) -> vec4<f32> { return bitcast<vec4<f32>>(textureLoad(quads, data_at(ii * 9u + 3u), 0)); }
fn vs_quad_p(ii: u32) -> vec4<f32> { return bitcast<vec4<f32>>(textureLoad(quads, data_at(ii * 9u + 5u), 0)); }
fn vs_quad_k(ii: u32) -> vec4<u32> { return textureLoad(quads, data_at(ii * 9u + 6u), 0); }

@vertex
fn vs_paint(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> PaintOut {
  var corners = array<vec2<f32>, 6>(
    vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 0.0), vec2<f32>(1.0, 1.0),
    vec2<f32>(0.0, 0.0), vec2<f32>(1.0, 1.0), vec2<f32>(0.0, 1.0));
  // Load only the fields the vertex stage needs (3 for most quads, 4 for
  // outer shadows / MSDF glyphs) instead of all 9 rows of PaintGpu.
  let rect = vs_quad_rect(ii);
  let uv = vs_quad_uv(ii);
  let k = vs_quad_k(ii);
  let c = corners[vi];
  var m = vec4<f32>(1.0, 0.0, 0.0, 1.0);
  var t_row = vec4<f32>(0.0);
  if (k.w != 0u) {
    m = textureLoad(transforms, data_at(2u * k.w), 0);
    t_row = textureLoad(transforms, data_at(2u * k.w + 1u), 0);
  }
  let projective = (t_row.z != 0.0) || (t_row.w != 0.0);
  let half = 0.5 * rect.zw;
  let center = rect.xy + half;
  let w_center = max(t_row.z * center.x + t_row.w * center.y + 1.0, 1e-4);
  let aa = frame.output.z * sqrt(max(abs(m.x * m.w - m.y * m.z), 1e-6)) / w_center;
  let px = 1.0 / max(aa, 1e-3);
  var lo = -half - vec2<f32>(px);
  var hi = half + vec2<f32>(px);
  let transformed_img = (k.x == 7u) && (k.w != 0u) && ((k.z & 8u) == 0u);
  let transformed_unshaped_grp = (k.x == 10u) && ((k.z & 1u) == 0u) && (k.w != 0u);
  if ((k.x == 7u && !transformed_img) || (k.x == 9u && k.y != 2u) || (k.x == 10u && (k.z & 1u) == 0u && !transformed_unshaped_grp)) {
    lo = -half;
    hi = half;
  } else if (k.x == 9u && k.y == 2u) {
    let p = vs_quad_p(ii);
    let pad = max(p.w, 0.0);
    lo = -half - vec2<f32>(pad);
    hi = half + vec2<f32>(pad);
  } else if (k.x == 5u) {
    let p = vs_quad_p(ii);
    let reach = max(half + vec2<f32>(p.w + 1.5 * p.z + px), vec2<f32>(0.0));
    lo = p.xy - reach;
    hi = p.xy + reach;
  }
  let local = mix(lo, hi, c);
  let at = center + local;
  let w = max(t_row.z * at.x + t_row.w * at.y + 1.0, 1e-4);
  let css = (vec2<f32>(m.x * at.x + m.z * at.y, m.y * at.x + m.w * at.y) + t_row.xy) / w;
  let screen = css * frame.output.z;
  let device = screen - frame.extra.zw;
  let ndc = vec2<f32>(device.x / frame.output.x * 2.0 - 1.0, 1.0 - device.y / frame.output.y * 2.0);
  var o: PaintOut;
  o.position = vec4<f32>(ndc * w, 0.0, w);
  o.local = local;
  if (k.x == 9u && k.y == 2u) {
    let t_uv = (local + half) / max(rect.zw, vec2<f32>(1e-4));
    o.uv = vec2<f32>(mix(uv.x, uv.z, t_uv.x), mix(uv.y, uv.w, t_uv.y));
  } else {
    o.uv = vec2<f32>(mix(uv.x, uv.z, c.x), mix(uv.y, uv.w, c.y));
  }
  if (k.x == 10u) {
    o.uv = (screen - uv.xy) / uv.zw;
  }
  o.index = ii;
  o.aa = select(aa, -aa, projective);
  o.at = at;
  return o;
}

// srgb_encode, srgb_decode, oklab_encode, oklab_decode, gamut_map are color.wgsl's.

fn sd_box_2d(p: vec2<f32>, b: vec2<f32>) -> f32 {
  let q = abs(p) - b;
  return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0);
}

// Corner radius for `p`'s quadrant, respecting `mask` (0 = all 4 corners;
// otherwise TL=1, TR=2, BR=4, BL=8 — unmasked corners stay sharp 0-radius).
fn corner_radius_masked(p: vec2<f32>, half: vec2<f32>, r: vec4<f32>, mask: u32) -> f32 {
  let idx = select(select(2u, 3u, p.x <= 0.0), select(1u, 0u, p.x <= 0.0), p.y <= 0.0);
  if (mask != 0u && (mask & (1u << idx)) == 0u) {
    return 0.0;
  }
  var k = r.x;
  if (idx == 1u) {
    k = r.y;
  } else if (idx == 2u) {
    k = r.z;
  } else if (idx == 3u) {
    k = r.w;
  }
  return clamp(k, 0.0, max(min(half.x, half.y), 0.0));
}

fn sd_seg(p: vec2<f32>, a: vec2<f32>, ab: vec2<f32>) -> f32 {
  let q = p - a;
  let t = clamp(dot(q, ab) / max(dot(ab, ab), 1e-6), 0.0, 1.0);
  return length(q - t * ab);
}

// Signed distance to a box of half size `half` with per-corner radii `r` and
// packed `corner_byte` (bits 0..3 shape: 0 Round, 1 Squircle, 2 Bevel,
// 3 Notch, 4 Scoop, 5 PixelStepped, 6 Hex, 7 Octagon, 8 Diamond, 9 Slant;
// bits 4..7 per-corner mask or polygonal orientation variant).
fn sd_shaped_box(p: vec2<f32>, half: vec2<f32>, r: vec4<f32>, corner_byte: u32) -> f32 {
  let shape = corner_byte & 0xfu;
  let mask = (corner_byte >> 4u) & 0xfu;
  if (shape >= 6u) {
    let a = abs(p);
    switch shape {
      case 6u: {
        // Hex: pointy-top (`clip-hex`, bit 0 == 0) or flat-top (`clip-hex-flat`, bit 0 == 1).
        let flat = (mask & 1u) != 0u;
        let ha = select(a, a.yx, flat);
        let hh = select(half, half.yx, flat);
        let d1 = sd_seg(ha, vec2<f32>(0.0, hh.y), vec2<f32>(hh.x, -0.5 * hh.y));
        let d2 = length(vec2<f32>(ha.x - hh.x, max(ha.y - 0.5 * hh.y, 0.0)));
        let dist = min(d1, d2);
        let inside = (ha.x <= hh.x) && ((ha.x * 0.5 * hh.y + ha.y * hh.x) <= hh.x * hh.y);
        return select(dist, -dist, inside);
      }
      case 7u: {
        // Octagon: 45° chamfered regular octagon (`clip-octagon`).
        let cut = 0.58578644 * max(min(half.x, half.y), 0.0);
        let start = half - vec2<f32>(cut, 0.0);
        let q = a - start;
        let d_cut = sd_seg(a, start, vec2<f32>(cut, -cut));
        let d_top = length(vec2<f32>(max(q.x, 0.0), a.y - half.y));
        let d_side = length(vec2<f32>(a.x - half.x, max(a.y - half.y + cut, 0.0)));
        let dist = min(d_cut, min(d_top, d_side));
        let inside = (max(a.x - half.x, a.y - half.y) <= 0.0) && ((q.x + q.y) <= 0.0);
        return select(dist, -dist, inside);
      }
      case 8u: {
        // Diamond: exact rhombus SDF (`clip-diamond`).
        let dist = sd_seg(a, vec2<f32>(0.0, half.y), vec2<f32>(half.x, -half.y));
        let inside = (a.x * half.y + a.y * half.x) <= half.x * half.y;
        return select(dist, -dist, inside);
      }
      case 9u: {
        // Slant: skewed parallelogram card (`clip-slant`, bit 0 == 1 slants left).
        let pt = select(p, vec2<f32>(-p.x, p.y), (mask & 1u) != 0u);
        let s = max(min(half.y * 0.55, half.x * 0.45), 0.0);
        let u = 0.5 * s;
        let w = max(half.x - u, 0.0);
        let h = max(half.y, 0.0);
        let d_top = length(vec2<f32>(pt.x - clamp(pt.x, u - w, u + w), pt.y + h));
        let d_bot = length(vec2<f32>(pt.x - clamp(pt.x, -u - w, -u + w), pt.y - h));
        let d_r = sd_seg(pt, vec2<f32>(half.x, -h), vec2<f32>(-s, 2.0 * h));
        let d_l = sd_seg(-pt, vec2<f32>(half.x, -h), vec2<f32>(-s, 2.0 * h));
        let dist = min(min(d_top, d_bot), min(d_r, d_l));
        let cx = -u * (pt.y / max(h, 1e-6));
        let inside = (abs(pt.y) <= h) && (abs(pt.x - cx) <= w);
        return select(dist, -dist, inside);
      }
      default: {
        return sd_box_2d(p, half);
      }
    }
  }
  let rad = corner_radius_masked(p, half, r, mask);
  if (rad <= 1e-4) {
    return sd_box_2d(p, half);
  }
  let a = abs(p);
  switch shape {
    case 1u: {
      // Squircle: continuous superellipse |x|^4 + |y|^4 = r^4, gradient-normalized.
      let q = a - half + vec2<f32>(rad);
      if (q.x > 0.0 && q.y > 0.0) {
        let u = q / rad;
        let u2 = u * u;
        let u3 = u2 * u;
        let s = pow(u2.x * u2.x + u2.y * u2.y, 0.25);
        if (s < 1e-3) {
          return -rad;
        }
        let g = u3 / max(s * s * s, 1e-6);
        return (s - 1.0) * rad / max(length(g), 1e-4);
      }
      return max(q.x, q.y) - rad;
    }
    case 2u: {
      // Bevel: exact Euclidean distance to 45° chamfer and adjoining sides.
      let start = half - vec2<f32>(rad, 0.0);
      let edge_v = vec2<f32>(rad, -rad);
      let q = a - start;
      let t = clamp(dot(q, edge_v) / max(dot(edge_v, edge_v), 1e-6), 0.0, 1.0);
      let cut = length(q - t * edge_v);
      let top = length(vec2<f32>(max(q.x, 0.0), a.y - half.y));
      let side = length(vec2<f32>(a.x - half.x, max(a.y - half.y + rad, 0.0)));
      let dist = min(cut, min(top, side));
      let box_d = max(a.x - half.x, a.y - half.y);
      let inside = box_d <= 0.0 && (q.x + q.y) <= 0.0;
      return select(dist, -dist, inside);
    }
    case 3u: {
      // Notch: inward 90° rectangular corner cutout.
      let b = sd_box_2d(p, half);
      let u = half - a;
      return max(b, min(rad - u.x, rad - u.y));
    }
    case 4u: {
      // Scoop: inward quarter-circle concave cutout.
      let b = sd_box_2d(p, half);
      let c = rad - length(a - half);
      return max(b, c);
    }
    case 5u: {
      // PixelStepped: crisp 1-step (r <= 2.5) or 2-step pixel-art staircase.
      let bh = sd_box_2d(a, vec2<f32>(half.x, max(half.y - rad, 0.0)));
      let bv = sd_box_2d(a, vec2<f32>(max(half.x - rad, 0.0), half.y));
      var d = min(bh, bv);
      if (rad > 2.5) {
        let step = floor(rad * 0.5 + 0.25);
        let bm = sd_box_2d(a, max(half - vec2<f32>(step), vec2<f32>(0.0)));
        d = min(d, bm);
      }
      return d;
    }
    default: {
      let q = a - half + vec2<f32>(rad);
      return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - rad;
    }
  }
}

// A distance's coverage over a device pixel (`scale` of them a CSS px).
fn edge(d: f32, scale: f32) -> f32 {
  return clamp(0.5 - d * scale, 0.0, 1.0);
}

fn edge_px(d: f32, scale: f32, pix: bool) -> f32 {
  return select(edge(d, scale), select(0.0, 1.0, d <= 0.0), pix);
}

// Abramowitz & Stegun 7.1.27 erf approximation (paired vec2 for Evan Wallace shadows).
fn erf2(x: vec2<f32>) -> vec2<f32> {
  let s = sign(x);
  let a = abs(x);
  var y = 1.0 + (0.278393 + (0.230389 + 0.078108 * (a * a)) * a) * a;
  y *= y;
  return s - s / (y * y);
}

fn erf_approx(x: f32) -> f32 {
  return erf2(vec2<f32>(x, 0.0)).x;
}

fn gaussian(x: f32, sigma: f32) -> f32 {
  return exp(-(x * x) / (2.0 * sigma * sigma)) / (2.50662827 * sigma);
}

// Half-width of a shaped box along x at height `y` for a given side's corner radius.
fn box_shadow_half_x(y: f32, corner: f32, half: vec2<f32>, shape: u32) -> f32 {
  let delta = min(half.y - corner - abs(y), 0.0);
  if (corner <= 1e-4 || delta >= 0.0) {
    return half.x;
  }
  let d = -delta;
  switch shape {
    case 1u: {
      let u = min(d / corner, 1.0);
      let u2 = u * u;
      return half.x - corner + corner * pow(max(0.0, 1.0 - u2 * u2), 0.25);
    }
    case 2u: {
      return half.x - d;
    }
    case 3u: {
      return half.x - corner;
    }
    case 4u: {
      let t = corner - d;
      return half.x - sqrt(max(0.0, corner * corner - t * t));
    }
    case 5u: {
      return select(half.x - corner, half.x - 0.5 * corner, corner > 2.5 && d < 0.5 * corner);
    }
    default: {
      return half.x - corner + sqrt(max(0.0, corner * corner - d * d));
    }
  }
}

// Horizontal closed-form Gaussian integral across a shaped box slice at `y`,
// querying left and right corner radii independently so asymmetric rounded boxes
// never exhibit a vertical discontinuity seam at x = 0.
fn box_shadow_x(x: f32, y: f32, sigma: f32, corner_l: f32, corner_r: f32, half: vec2<f32>, corner_byte: u32) -> f32 {
  let shape = corner_byte & 0xfu;
  let variant = (corner_byte >> 4u) & 0xfu;
  var x0 = -half.x;
  var x1 = half.x;
  if (shape >= 6u) {
    let hy = max(half.y, 1e-4);
    if (shape == 6u) {
      let hx = select(
        min(half.x, 2.0 * half.x * max(0.0, 1.0 - abs(y) / hy)),
        half.x * max(0.0, 1.0 - 0.5 * abs(y) / hy),
        (variant & 1u) != 0u,
      );
      x0 = -hx;
      x1 = hx;
    } else if (shape == 7u) {
      let cut = 0.58578644 * max(min(half.x, half.y), 0.0);
      let hx = max(half.x - max(abs(y) - (half.y - cut), 0.0), 0.0);
      x0 = -hx;
      x1 = hx;
    } else if (shape == 8u) {
      let hx = half.x * max(0.0, 1.0 - abs(y) / hy);
      x0 = -hx;
      x1 = hx;
    } else if (shape == 9u) {
      let s = max(min(half.y * 0.55, half.x * 0.45), 0.0);
      let u = 0.5 * s;
      let w = max(half.x - u, 0.0);
      let dir = select(1.0, -1.0, (variant & 1u) != 0u);
      let cx = -dir * u * (y / hy);
      x0 = cx - w;
      x1 = cx + w;
    }
  } else {
    x0 = -box_shadow_half_x(y, corner_l, half, shape);
    x1 = box_shadow_half_x(y, corner_r, half, shape);
  }
  let integral = 0.5 + 0.5 * erf2(vec2<f32>(x - x1, x - x0) * (0.70710678 / sigma));
  return integral.y - integral.x;
}

// Exact separable 2D rounded-box shadow integral (Evan Wallace): analytical
// across x, 8-tap Gaussian quadrature across y; sharp SDF edge below 0.5px sigma.
fn box_shadow_cov(p: vec2<f32>, half: vec2<f32>, r: vec4<f32>, corner_byte: u32, blur: f32, scale: f32) -> f32 {
  if (half.x <= 0.0 || half.y <= 0.0) {
    return 0.0;
  }
  let sigma = 0.5 * blur;
  if (sigma * scale < 0.5) {
    return edge(sd_shaped_box(p, half, r, corner_byte), scale);
  }
  let mask = (corner_byte >> 4u) & 0xfu;
  let low = p.y - half.y;
  let high = p.y + half.y;
  let start = clamp(-3.0 * sigma, low, high);
  let end = clamp(3.0 * sigma, low, high);
  let step = (end - start) / 8.0;
  if (step <= 1e-6) {
    return 0.0;
  }
  var y = start + step * 0.5;
  var value = 0.0;
  for (var i = 0; i < 8; i++) {
    let py = p.y - y;
    let cl = corner_radius_masked(vec2<f32>(-half.x, py), half, r, mask);
    let cr = corner_radius_masked(vec2<f32>(half.x, py), half, r, mask);
    value += box_shadow_x(p.x, py, sigma, cl, cr, half, corner_byte) * gaussian(y, sigma) * step;
    y += step;
  }
  return clamp(value, 0.0, 1.0);
}

// Radii `r` grown by `by` for a shadow's spread; a square corner stays
// square, as CSS keeps it.
fn grown(r: vec4<f32>, by: f32) -> vec4<f32> {
  return select(vec4<f32>(0.0), max(r + vec4<f32>(by), vec4<f32>(0.0)), r > vec4<f32>(0.0));
}

fn linear_t(angle: f32, p: vec2<f32>, half: vec2<f32>) -> f32 {
  let dir = vec2<f32>(sin(angle), -cos(angle));
  let len = abs(2.0 * half.x * dir.x) + abs(2.0 * half.y * dir.y);
  return dot(p, dir) / max(len, 1e-4) + 0.5;
}

// Gradient parameter `t` in 0..1 (with repeat wrapped) for gradient `gi`.
fn gradient_t(gi: u32, p: vec2<f32>, half: vec2<f32>) -> vec3<f32> {
  let g = gradients[5u * gi];
  let shape = gradients[5u * gi + 1u];
  var t: f32;
  let repeat = g.w > 3.5;
  let kind = select(g.w, g.w - 4.0, repeat);
  if (kind > 1.5) {
    let d = p - shape.xy;
    let a = atan2(d.x, -d.y) - g.x;
    t = fract(a / 6.2831853);
  } else if (kind > 0.5) {
    t = length((p - shape.xy) / max(shape.zw, vec2<f32>(1e-4)));
  } else {
    t = linear_t(g.x, p, half);
  }
  let first = g.y;
  let count = max(g.z, 1.0);
  if (repeat) {
    let f0 = u32(first);
    let c0 = u32(count);
    let o0 = stops[2u * f0 + 1u].x;
    let span = stops[2u * (f0 + c0 - 1u) + 1u].x - o0;
    if (span > 1e-6) {
      t = o0 + fract((t - o0) / span) * span;
    }
  }
  return vec3<f32>(t, first, count);
}

// Gradient `gi` at `p` in a box of half size `half`: mixed in premultiplied
// OKLab and gamut-mapped into sRGB (CSS Color 4 §13.2), returned sRGB-encoded
// straight RGBA.
fn gradient_at(gi: u32, p: vec2<f32>, half: vec2<f32>) -> vec4<f32> {
  let g_hdr = gradients[5u * gi];
  let info = gradient_t(gi, p, half);
  let t = info.x;
  let first = u32(info.y);
  let count = u32(info.z);
  var lo = 0u;
  var right = count - 1u;
  while (lo < right) {
    let mid = (lo + right + 1u) >> 1u;
    if (stops[2u * (first + mid) + 1u].x <= t) {
      lo = mid;
    } else {
      right = mid - 1u;
    }
  }
  let hi = min(lo + 1u, count - 1u);
  let a = stops[2u * (first + lo)];
  let b = stops[2u * (first + hi)];
  let oa = stops[2u * (first + lo) + 1u].x;
  let ob = stops[2u * (first + hi) + 1u].x;
  let f = select(clamp((t - oa) / max(ob - oa, 1e-6), 0.0, 1.0), 0.0, hi == lo);
  let la = oklab_encode(a.rgb);
  let lb = oklab_encode(b.rgb);
  let pa = vec4<f32>(la * a.a, a.a);
  let pb = vec4<f32>(lb * b.a, b.a);
  var m = mix(pa, pb, f);
  // Anti-alias the conic gradient 0/1 angular seam over 1 device pixel.
  let repeat = g_hdr.w > 3.5;
  let kind = select(g_hdr.w, g_hdr.w - 4.0, repeat);
  if (kind > 1.5 && count >= 2u) {
    let shape = gradients[5u * gi + 1u];
    let r_px = length(p - shape.xy) * max(frame.output.z, 1.0);
    let aa_t = 0.75 / max(6.2831853 * r_px, 1.0);
    if (t < aa_t || t > 1.0 - aa_t) {
      let s0 = stops[2u * first];
      let s1 = stops[2u * (first + count - 1u)];
      let p0 = vec4<f32>(oklab_encode(s0.rgb) * s0.a, s0.a);
      let p1 = vec4<f32>(oklab_encode(s1.rgb) * s1.a, s1.a);
      let dist_seam = select(t, t - 1.0, t > 0.5);
      let blend_w = clamp(0.5 + dist_seam / max(2.0 * aa_t, 1e-5), 0.0, 1.0);
      m = mix(p1, p0, blend_w);
    }
  }
  if (m.a <= 1e-6) {
    return vec4<f32>(0.0);
  }
  let lin = gamut_map(m.rgb / m.a, false);
  return vec4<f32>(srgb_encode(lin), m.a);
}

// Fast alpha-only gradient evaluation for masks (skips OKLab + gamut map).
fn gradient_alpha(gi: u32, p: vec2<f32>, half: vec2<f32>) -> f32 {
  let info = gradient_t(gi, p, half);
  let t = info.x;
  let first = u32(info.y);
  let count = u32(info.z);
  var lo = 0u;
  var right = count - 1u;
  while (lo < right) {
    let mid = (lo + right + 1u) >> 1u;
    if (stops[2u * (first + mid) + 1u].x <= t) {
      lo = mid;
    } else {
      right = mid - 1u;
    }
  }
  let hi = min(lo + 1u, count - 1u);
  let aa = stops[2u * (first + lo)].a;
  let ba = stops[2u * (first + hi)].a;
  let oa = stops[2u * (first + lo) + 1u].x;
  let ob = stops[2u * (first + hi) + 1u].x;
  let f = select(clamp((t - oa) / max(ob - oa, 1e-6), 0.0, 1.0), 0.0, hi == lo);
  return mix(aa, ba, f);
}

// Procedural GPU surface shading applied in perceptual sRGB-encoded space.
// `flags`: bit 0 rim, 1 bevel, 2 lip, 3 grain, 4 brushed, 5 wood, 6 scanlines, 7 halftone
// (bits 9..11, the drawn marks, are `surface_marks`).
fn apply_surface(
  base_srgb: vec3<f32>,
  local: vec2<f32>,
  half: vec2<f32>,
  r: vec4<f32>,
  corner_byte: u32,
  d: f32,
  scale: f32,
  pixel: vec2<f32>,
  flags: u32,
) -> vec3<f32> {
  var c = base_srgb;
  let luma = dot(srgb_decode(base_srgb), vec3<f32>(0.2126, 0.7152, 0.0722));
  // Central-difference analytic SDF normal when rim or bevel needs it.
  if ((flags & 3u) != 0u) {
    let eps = max(0.45 / max(scale, 1e-3), 0.25);
    let gx = sd_shaped_box(local + vec2<f32>(eps, 0.0), half, r, corner_byte)
      - sd_shaped_box(local - vec2<f32>(eps, 0.0), half, r, corner_byte);
    let gy = sd_shaped_box(local + vec2<f32>(0.0, eps), half, r, corner_byte)
      - sd_shaped_box(local - vec2<f32>(0.0, eps), half, r, corner_byte);
    let nrm = normalize(vec2<f32>(gx, gy) + vec2<f32>(1e-6));
    if ((flags & 1u) != 0u) {
      // Adaptive glass specular rim following the exact shaped corner SDF:
      // crisp top-left catchlight + subtle bottom edge grounding.
      let inv_s = 1.0 / max(scale, 1e-3);
      let rim_w = max(1.35, 1.25 * inv_s);
      let band = smoothstep(-rim_w - 0.5 * inv_s, -0.15 * inv_s, d);
      let top_lit = pow(clamp(-nrm.y * 0.90 - nrm.x * 0.22, 0.0, 1.0), 1.25);
      let rim_strength = mix(0.32, 0.42, smoothstep(0.55, 0.92, luma));
      c = mix(c, vec3<f32>(1.0), rim_strength * band * top_lit);
      let bot_lit = clamp(nrm.y * 0.85 + nrm.x * 0.15, 0.0, 1.0);
      let bot_shade = mix(0.04, 0.08, smoothstep(0.45, 0.88, luma));
      c *= 1.0 - bot_shade * band * bot_lit;
    }
    if ((flags & 2u) != 0u) {
      // Sculpted inner bevel: smooth top-left highlight + ridge crest + chroma-preserving shadow.
      let bw = clamp(min(half.x, half.y) * 0.16, 2.0, 5.5);
      let band = smoothstep(-bw, -0.35, d);
      let crest = exp(-pow((d + bw * 0.42) / max(bw * 0.34, 0.5), 2.0));
      let lit = dot(nrm, vec2<f32>(-0.35, -0.937));
      if (lit > 0.0) {
        c = mix(c, vec3<f32>(1.0), (0.20 * band + 0.09 * crest) * lit);
      } else {
        let shade = (0.28 * band + 0.06 * crest) * (-lit);
        c = c * (1.0 - shade) + (c * c) * (0.14 * shade);
      }
    }
  }
  if ((flags & 4u) != 0u) {
    // Corner-hugging 3D tactile button lip: bold lower shelf + crisp upper plastic gloss band.
    let lip_h = clamp(half.y * 0.24, 3.0, 6.0);
    let d_bot = sd_shaped_box(local + vec2<f32>(0.0, lip_h), half, r, corner_byte);
    let bottom_lip = smoothstep(-0.55, 0.55, d_bot) * smoothstep(-half.y * 0.15, half.y * 0.35, local.y);
    let glint_h = clamp(half.y * 0.12, 1.8, 3.2);
    let d_top = sd_shaped_box(local - vec2<f32>(0.0, glint_h), half, r, corner_byte);
    let top_glint = smoothstep(-0.5, 0.75, d_top) * smoothstep(half.y * 0.15, -half.y * 0.35, local.y);
    // Curved upper specular gloss band across the top ~36% of the face, inset from the rim.
    let yn = local.y / max(half.y, 1.0);
    let gloss_y = smoothstep(-0.18, -0.32, yn) * smoothstep(-0.98, -0.78, yn);
    let gloss_inset = smoothstep(-0.8, -2.2, d);
    let gloss_strength = mix(0.16, 0.07, smoothstep(0.55, 0.90, luma));
    let lip_shade = 0.36 * bottom_lip;
    c = c * (1.0 - lip_shade) + (c * c) * (0.18 * lip_shade);
    c = mix(c, vec3<f32>(1.0), gloss_strength * gloss_y * gloss_inset);
    c = mix(c, vec3<f32>(1.0), 0.34 * top_glint);
  }
  if ((flags & 8u) != 0u) {
    // Subtle organic 2-octave film/paper micro-grain anchored in element-local
    // device coordinates so grain travels smoothly with scrolling/sliding panels.
    let gp = floor((local + half) * max(scale, 1.0));
    let fine = ign(gp) - 0.5;
    let coarse = ign(floor(gp * 0.5)) - 0.5;
    c += vec3<f32>((fine * 0.72 + coarse * 0.28) * 0.036);
  }
  if ((flags & 16u) != 0u) {
    // Seamless anisotropic brushed-metal streaks (interpolated horizontally) + dual-lobe sheen.
    let row = u32(max(floor(local.y * 1.5 + 4096.0), 0.0));
    let x_scaled = max(local.x * 0.055 + 4096.0, 0.0);
    let col0 = u32(floor(x_scaled));
    let fx = smoothstep(0.0, 1.0, fract(x_scaled));
    let s0 = hash_unit((row * 73856093u) ^ (col0 * 19349663u));
    let s1 = hash_unit((row * 73856093u) ^ ((col0 + 1u) * 19349663u));
    let streak = (mix(s0, s1, fx) - 0.5) * 0.044;
    let yn = local.y / max(half.y, 1.0);
    let sheen = 0.055 * exp(-pow((yn + 0.28) * 2.1, 2.0)) - 0.025 * exp(-pow((yn - 0.55) * 2.2, 2.0));
    c += vec3<f32>(streak + sheen);
  }
  if ((flags & 32u) != 0u) {
    // Multi-octave domain-warped organic woodgrain with subtle warm pore veins.
    let warp1 = sin(local.x * 0.017 + sin(local.y * 0.082) * 1.45) * 2.8;
    let warp2 = sin(local.x * 0.049 - local.y * 0.029) * 1.05;
    let yw = local.y + warp1 + warp2;
    let rings = sin(yw * 0.36) * 0.5 + 0.5;
    let fine = sin(yw * 1.55 + local.x * 0.032) * 0.5 + 0.5;
    let pore = pow(sin(yw * 3.1 + local.x * 0.075) * 0.5 + 0.5, 4.0);
    let fiber = rings * 0.62 + fine * 0.28 + pore * 0.10;
    let grain_mod = 0.92 + 0.135 * fiber;
    // Slightly warm the darker grain troughs while preserving overall fill luminance.
    c *= vec3<f32>(grain_mod, mix(grain_mod, grain_mod * 0.985, 1.0 - fiber), mix(grain_mod, grain_mod * 0.955, 1.0 - fiber));
  }
  if ((flags & 64u) != 0u) {
    // DPR-independent crisp horizontal CRT scanlines (2 CSS px pitch, zero Retina moiré).
    let css_y = pixel.y / max(frame.output.z, 1.0);
    let scan = sin(css_y * 3.14159265) * 0.5 + 0.5;
    c *= 1.0 - 0.075 * scan;
  }
  if ((flags & 128u) != 0u) {
    // Classic 45°-rotated Ben-Day comic halftone dot screen toward lower surface,
    // adaptive across light (warm ink dots) and dark (screen-print highlight dots) modes.
    let t = clamp((local.y / max(half.y, 1.0)) * 0.5 + 0.5, 0.0, 1.0);
    let p_rot = vec2<f32>(local.x + local.y, local.y - local.x) * 0.70710678;
    let cell = fract(p_rot / 6.0) - vec2<f32>(0.5);
    let dot_r = 0.14 + 0.24 * t;
    let mask = (1.0 - smoothstep(dot_r - 0.07, dot_r + 0.07, length(cell))) * smoothstep(0.22, 0.92, t);
    if (luma > 0.45) {
      c *= 1.0 - 0.11 * mask;
    } else {
      c = mix(c, min(c + vec3<f32>(0.22), vec3<f32>(1.0)), 0.18 * mask);
    }
  }
  return clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
}

// A stroke of width `w` centred `inset` CSS px inside the shaped edge (`d` < 0 inside).
fn stroke_cov(d: f32, inset: f32, w: f32, scale: f32) -> f32 {
  return clamp(0.5 - (abs(d + inset) - 0.5 * w) * scale, 0.0, 1.0);
}

// The drawn HUD marks (`flags` bits 9 brackets, 10 filigree, 11 ticks):
// x is their coverage, y how strongly they lift the fill's alpha. Every
// length is in CSS px, so they stay crisp at any device scale and size.
fn surface_marks(local: vec2<f32>, half: vec2<f32>, d: f32, scale: f32, flags: u32) -> vec2<f32> {
  var cov = 0.0;
  var lift = 0.0;
  let small = min(half.x, half.y);
  if ((flags & 512u) != 0u) {
    // Four L brackets on the edge itself: the edge stroke kept only where
    // both axes are within an arm's length of a corner, so it follows a
    // chamfer, scoop or round exactly.
    let arm = clamp(small * 0.55, 5.0, 16.0);
    let near_x = clamp((abs(local.x) - (half.x - arm)) * scale + 0.5, 0.0, 1.0);
    let near_y = clamp((abs(local.y) - (half.y - arm)) * scale + 0.5, 0.0, 1.0);
    let near = near_x * near_y;
    let w = select(1.25, 1.75, small >= 14.0);
    let s = stroke_cov(d, 0.5 * w, w, scale) * near;
    cov = max(cov, s);
    lift = max(lift, s);
  }
  if ((flags & 1024u) != 0u && small >= 12.0) {
    // A hairline rule inside the rim and diamond studs at the long edges'
    // midpoints (and the short edges' on tall boxes).
    let inset = select(2.5, 3.5, small >= 16.0);
    let rule = stroke_cov(d, inset, 0.75, scale) * 0.7;
    cov = max(cov, rule);
    lift = max(lift, rule * 0.6);
    if (small >= 15.0) {
      let r = select(2.25, 3.25, small >= 24.0);
      let top = abs(local.x) + abs(local.y + half.y - inset);
      let bot = abs(local.x) + abs(local.y - half.y + inset);
      var dd = min(top, bot);
      if (half.y >= 28.0) {
        dd = min(dd, min(abs(local.x + half.x - inset) + abs(local.y), abs(local.x - half.x + inset) + abs(local.y)));
      }
      let stud = clamp(0.5 - ((dd - r) * 0.70710678) * scale, 0.0, 1.0);
      cov = max(cov, stud);
      lift = max(lift, stud);
    }
  }
  if ((flags & 2048u) != 0u && half.x >= 24.0) {
    // Ticks every 8 px up from the bottom edge, every fourth twice as long,
    // starting clear of the corners.
    let margin = clamp(small * 0.5, 6.0, 14.0);
    let x = local.x + half.x - margin;
    let span = 2.0 * (half.x - margin);
    let k = floor(x / 8.0 + 0.5);
    let off = abs(x - k * 8.0);
    let major = (i32(k) % 4) == 0;
    let len = select(2.5, 5.0, major);
    let base = half.y - 1.5;
    let along = clamp(0.5 - (off - 0.5) * scale, 0.0, 1.0);
    let height = clamp(0.5 - (local.y - base) * scale, 0.0, 1.0) * clamp(0.5 - (base - len - local.y) * scale, 0.0, 1.0);
    let inside = clamp(x * scale + 0.5, 0.0, 1.0) * clamp((span - x) * scale + 0.5, 0.0, 1.0);
    let t = along * height * inside * select(0.38, 0.62, major);
    cov = max(cov, t);
    lift = max(lift, t * 0.8);
  }
  return vec2<f32>(cov, lift);
}

// The marks' ink: tinted by the quad's border/accent hint (`hint.a > 0`) when
// present and adjusted for contrast against `base_srgb`; otherwise a warm
// highlight on dark fills or a deep shade on light ones.
fn mark_ink(base_srgb: vec3<f32>, hint: vec4<f32>) -> vec3<f32> {
  let luma = dot(base_srgb, vec3<f32>(0.2126, 0.7152, 0.0722));
  if (hint.a > 0.0) {
    let tint = srgb_encode(hint.rgb);
    let tluma = dot(tint, vec3<f32>(0.2126, 0.7152, 0.0722));
    if (luma < 0.52) {
      let lifted = mix(tint, min(tint * 1.42 + vec3<f32>(0.16), vec3<f32>(1.0)), smoothstep(0.56, 0.16, tluma));
      return mix(lifted, vec3<f32>(1.0), 0.10);
    } else {
      return mix(tint, tint * 0.42, smoothstep(0.38, 0.78, tluma));
    }
  }
  let warm_hi = mix(base_srgb, vec3<f32>(0.98, 0.95, 0.88), 0.72);
  return select(base_srgb * 0.24, warm_hi, luma < 0.52);
}

// Analytic circular arc SDF with semicircular endcaps (`BORDER_WIPE_ROUND`).
// `start` is radians clockwise from up (0, -1); `sweep` is radians in [0, 2π].
fn sd_arc_round(p: vec2<f32>, radius: f32, half_thick: f32, start: f32, sweep: f32, ccw: bool) -> f32 {
  if (sweep <= 1e-5) {
    return 1e6;
  }
  if (sweep >= 6.283185) {
    return abs(length(p) - radius) - half_thick;
  }
  let half_a = 0.5 * sweep;
  let mid = start + select(half_a, -half_a, ccw);
  let u_up = vec2<f32>(sin(mid), -cos(mid));
  let u_right = vec2<f32>(cos(mid), sin(mid));
  let q = vec2<f32>(abs(dot(p, u_right)), dot(p, u_up));
  let sc = vec2<f32>(sin(half_a), cos(half_a));
  if (sc.y * q.x > sc.x * q.y) {
    return length(q - radius * sc) - half_thick;
  }
  return abs(length(q) - radius) - half_thick;
}

// Analytic screen-space antialiased radial wedge coverage: `w.x` is the hidden
// fraction (0 none, 1 fully hidden), `w.y` start angle in radians (0 up,
// clockwise), `w.z > 0.5` sweeps counter-clockwise.
fn radial_wipe(local: vec2<f32>, w: vec4<f32>, scale: f32) -> f32 {
  if (w.x <= 0.0) {
    return 1.0;
  }
  let shown = clamp(1.0 - w.x, 0.0, 1.0);
  if (shown <= 0.0) {
    return 0.0;
  }
  let turn = 6.2831853;
  var t = (atan2(local.x, -local.y) - w.y) / turn;
  t = select(t, -t, w.z > 0.5);
  t = fract(t);
  let inside = t <= shown;
  let ang_sd = select(max(shown - t, t - 1.0), min(t, shown - t), inside);
  let r_px = length(local) * scale;
  let cov = clamp(ang_sd * turn * r_px + 0.5, 0.0, 1.0);
  return mix(shown, cov, clamp(r_px, 0.0, 1.0));
}

// One axis of a nine-slice.
fn slice_axis(x: f32, w: f32, a: f32, b: f32, sa: f32, sb: f32, n: f32, tile: bool) -> vec3<f32> {
  if (x < a) {
    return vec3<f32>(inside(x / max(a, 1e-4) * sa, 0.0, sa), 0.0, sa / max(a, 1e-4));
  }
  if (x > w - b) {
    return vec3<f32>(inside(n - (w - x) / max(b, 1e-4) * sb, n - sb, n), 0.0, sb / max(b, 1e-4));
  }
  let centre = max(n - sa - sb, 1e-4);
  let span = max(w - a - b, 1e-4);
  var t = (x - a) / span;
  var k = centre / span;
  if (tile) {
    let s = select(1.0, a / sa, sa > 0.0 && a > 0.0);
    let tiles = max(round(span / (centre * s)), 1.0);
    t = fract(t * tiles);
    k *= tiles;
  }
  return vec3<f32>(inside(sa + t * centre, sa, n - sb), 1.0, k);
}

fn inside(v: f32, lo: f32, hi: f32) -> f32 {
  return clamp(v, min(lo + 0.5, 0.5 * (lo + hi)), max(hi - 0.5, 0.5 * (lo + hi)));
}

fn segment_distance(p: vec2<f32>, a: vec2<f32>, b: vec2<f32>) -> f32 {
  let ab = b - a;
  let h = clamp(dot(p - a, ab) / max(dot(ab, ab), 1e-8), 0.0, 1.0);
  return length(p - a - ab * h);
}

fn median(r: f32, g: f32, b: f32) -> f32 {
  return max(min(r, g), min(max(r, g), b));
}

fn preblend(c: f32, row: u32) -> f32 {
  let i = (row & 7u) * 256u + u32(round(clamp(c, 0.0, 1.0) * 255.0));
  let word = frame.preblend[i / 16u][(i / 4u) % 4u];
  return f32((word >> ((i % 4u) * 8u)) & 0xffu) / 255.0;
}

// ── Slug GPU quadratic Bézier paths (`PaintKind::Path = 13`) ─────────────

fn dist_quad(a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> vec2<f32> {
  let qa = b - a;
  let qb = a - 2.0 * b + c;
  let qc = qa * 2.0;
  let qd = a;
  let kk = 1.0 / max(dot(qb, qb), 1e-12);
  let kx = kk * dot(qa, qb);
  let ky = kk * (2.0 * dot(qa, qa) + dot(qd, qb)) / 3.0;
  let kz = kk * dot(qd, qa);
  let pp = ky - kx * kx;
  let p3 = pp * pp * pp;
  let q = kx * (2.0 * kx * kx - 3.0 * ky) + kz;
  var h = q * q + 4.0 * p3;
  var res: f32;
  var tt: f32;
  if (h >= 0.0) {
    h = sqrt(h);
    let x = (vec2<f32>(h, -h) - q) * 0.5;
    let uv = sign(x) * pow(abs(x), vec2<f32>(1.0 / 3.0));
    tt = clamp(uv.x + uv.y - kx, 0.0, 1.0);
    let e = qd + (qc + qb * tt) * tt;
    res = dot(e, e);
  } else {
    let z = sqrt(-pp);
    let v = acos(clamp(q / (pp * z * 2.0), -1.0, 1.0)) / 3.0;
    let m = cos(v);
    let n = sin(v) * 1.732050808;
    let t = clamp(vec2<f32>(m + m, -n - m) * z - kx, vec2<f32>(0.0), vec2<f32>(1.0));
    let e0 = qd + (qc + qb * t.x) * t.x;
    let e1 = qd + (qc + qb * t.y) * t.y;
    res = dot(e0, e0);
    tt = t.x;
    if (dot(e1, e1) < res) {
      res = dot(e1, e1);
      tt = t.y;
    }
  }
  if (dot(a, a) < res) {
    res = dot(a, a);
    tt = 0.0;
  }
  if (dot(c, c) < res) {
    res = dot(c, c);
    tt = 1.0;
  }
  return vec2<f32>(sqrt(res), tt);
}

fn quad_crossings(a: vec2<f32>, b: vec2<f32>, c: vec2<f32>) -> i32 {
  let shift = select(0u, 2u, a.y > 0.0) + select(0u, 4u, b.y > 0.0) + select(0u, 8u, c.y > 0.0);
  let code = (0x2E74u >> shift) & 3u;
  if (code == 0u) {
    return 0;
  }
  let ay = a.y - 2.0 * b.y + c.y;
  let by = a.y - b.y;
  let ax = a.x - 2.0 * b.x + c.x;
  let bx = a.x - b.x;
  var t1: f32;
  var t2: f32;
  if (abs(ay) < 1.0 / 65536.0) {
    t1 = a.y * 0.5 / by;
    t2 = t1;
  } else {
    let d = sqrt(max(by * by - ay * a.y, 0.0));
    t1 = (by - d) / ay;
    t2 = (by + d) / ay;
  }
  var w = 0;
  if ((code & 1u) != 0u && (ax * t1 - bx * 2.0) * t1 + a.x > 0.0) {
    w += 1;
  }
  if (code > 1u && (ax * t2 - bx * 2.0) * t2 + a.x > 0.0) {
    w -= 1;
  }
  return w;
}

struct PathCurve {
  a: vec2<f32>,
  b: vec2<f32>,
  c: vec2<f32>,
  line: bool,
};

fn path_band(y: f32, geo: vec4<f32>) -> vec2<u32> {
  let nb = u32(geo.z);
  let header = u32(geo.y);
  let top = gradients[header + 1u].x;
  let band = u32(clamp(floor((y - top) / max(geo.w, 1e-6)), 0.0, f32(nb - 1u)));
  let head = gradients[header + 2u + band];
  return vec2<u32>(u32(head.x), u32(head.y));
}

fn path_curve(geo: vec4<f32>, start: u32, k: u32, p: vec2<f32>) -> PathCurve {
  let ci = u32(gradients[start + k / 4u][k % 4u]);
  let r0 = gradients[u32(geo.x) + 2u * ci];
  let r1 = gradients[u32(geo.x) + 2u * ci + 1u];
  return PathCurve(r0.xy - p, r0.zw - p, r1.xy - p, r1.z > 0.5);
}

fn path_winding(p: vec2<f32>, geo: vec4<f32>) -> i32 {
  let band = path_band(p.y, geo);
  var w = 0;
  for (var k = 0u; k < band.y; k++) {
    let q = path_curve(geo, band.x, k, p);
    w += quad_crossings(q.a, q.b, q.c);
  }
  return w;
}

fn path_inside(w: i32, rule: f32) -> bool {
  if (rule > 0.5) {
    return (w & 1) != 0;
  }
  return w != 0;
}

fn sd_path(p: vec2<f32>, geo: vec4<f32>, rule: f32) -> vec2<f32> {
  if (geo.z < 0.5) {
    return vec2<f32>(1e9);
  }
  let margin = gradients[u32(geo.y) + 1u].y;
  let band = path_band(p.y, geo);
  let here = path_inside(path_winding(p, geo), rule);
  var fill = 1e9;
  var line = 1e9;
  for (var k = 0u; k < band.y; k++) {
    let q = path_curve(geo, band.x, k, p);
    var d: f32;
    var t: f32;
    if (q.line) {
      let ab = q.c - q.a;
      t = clamp(-dot(q.a, ab) / max(dot(ab, ab), 1e-12), 0.0, 1.0);
      d = length(q.a + ab * t);
    } else {
      let dt = dist_quad(q.a, q.b, q.c);
      d = dt.x;
      t = dt.y;
    }
    line = min(line, d);
    if (d >= fill || d > margin) {
      continue;
    }
    let u = 1.0 - t;
    let at = q.a * (u * u) + q.b * (2.0 * u * t) + q.c * (t * t);
    let tangent = (q.b - q.a) * u + (q.c - q.b) * t;
    let cr = tangent.x * -at.y - tangent.y * -at.x;
    var s = 0;
    if (abs(cr) > 1e-9) {
      s = select(-1, 1, cr > 0.0);
    }
    let near = at * (1.0 - min(0.01 / max(d, 0.01), 1.0));
    let w = path_winding(p + near, geo);
    if (s == 0 || path_inside(w, rule) != path_inside(w + s, rule)) {
      fill = d;
    }
  }
  let sg = select(1.0, -1.0, here);
  return vec2<f32>(sg * fill, sg * line);
}

fn shade_paint(in: PaintOut, emissive: bool) -> vec4<f32> {
  // Derivatives before any branch: WGSL requires uniform control flow.
  let uv_dx = dpdxFine(in.uv);
  let uv_dy = dpdyFine(in.uv);
  let local_dx = dpdx(in.local);
  let local_dy = dpdy(in.local);
  let q = quads_fs[in.index];
  let css = (in.position.xy + frame.extra.zw) / frame.output.z;
  let glow_u = (q.f.w >> 20u) & 0x7fu;
  var cut = (emissive && glow_u == 0u) || css.x < q.clip.x || css.y < q.clip.y || css.x >= q.clip.z || css.y >= q.clip.w;
  var rgb = q.color.rgb;
  var a = q.color.a;
  var dither = false;
  var encoded = false;
  let corner_byte = q.f.w & 0xffu;
  let surface_flags = (q.f.w >> 8u) & 0xfffu;
  let pix_edge = (surface_flags & 256u) != 0u;
  if (!cut) {
    let det_local = abs(local_dx.x * local_dy.y - local_dx.y * local_dy.x);
    let scale = select(in.aa, 1.0 / sqrt(max(det_local, 1e-8)), in.aa < 0.0);
    let half = 0.5 * q.rect.zw;
    switch q.k.x {
      case 1u: {
        // pack_fade stores encoded RGB, the middle offset (1 for two stops),
        // and the angle and three alpha values in p.
        if (q.k.z != 0u) {
          let mid = bitcast<f32>(q.k.z);
          let t = clamp(linear_t(q.p.x, in.local, half), 0.0, 1.0);
          let alpha = select(mix(q.p.y, q.p.z, t / mid),
            mix(q.p.z, q.p.w, (t - mid) / max(1.0 - mid, 1e-6)), t >= mid);
          a *= select(0.0, alpha, alpha > 1e-6);
        } else {
          let g = gradient_at(q.k.y, in.local, half);
          rgb = g.rgb;
          a *= g.a;
        }
        dither = true;
        encoded = true;
        let d = sd_shaped_box(in.local, half, q.r, corner_byte);
        if ((surface_flags & 0xffu) != 0u) {
          rgb = apply_surface(rgb, in.local, half, q.r, corner_byte, d, scale, in.position.xy, surface_flags);
        }
        if ((surface_flags & 0xe00u) != 0u) {
          let m = surface_marks(in.local, half, d, scale, surface_flags);
          rgb = mix(rgb, mark_ink(rgb, q.uv), m.x);
          a += (1.0 - a) * m.y * clamp(a * 2.5, 0.0, 1.0);
        }
        a *= edge_px(d, scale, pix_edge) * radial_wipe(in.local, q.w, scale);
      }
      case 9u: {
        let size = vec2<f32>(textureDimensions(page));
        let pix_glyph = (q.k.z & 16u) != 0u;
        let skip_preblend = (q.k.z & 8u) != 0u;
        let preblend_row = q.k.z & 7u;
        var sample_uv = in.uv;
        var g_dx = uv_dx;
        var g_dy = uv_dy;
        if (pix_glyph && q.k.y == 0u) {
          sample_uv = (floor(sample_uv * size) + vec2<f32>(0.5)) / size;
          g_dx = vec2<f32>(0.0);
          g_dy = vec2<f32>(0.0);
        } else if (q.k.y == 2u && q.p.w > 0.0) {
          let half_tex = vec2<f32>(0.5) / size;
          let uv_lo = min(q.uv.xy + half_tex, q.uv.zw);
          let uv_hi = max(q.uv.zw - half_tex, q.uv.xy);
          sample_uv = clamp(in.uv, uv_lo, uv_hi);
        }
        let m = textureSampleGrad(page, page_sampler, sample_uv, g_dx, g_dy);
        if (q.k.y == 0u) {
          a *= select(preblend(m.r, preblend_row), m.r, skip_preblend);
        } else if (q.k.y == 1u) {
          let c = color_glyph(m);
          rgb = c.rgb;
          a *= c.a;
          encoded = true;
        } else {
          let screen_tex = vec2<f32>(1.0) / max(abs(uv_dx) + abs(uv_dy), vec2<f32>(1e-6));
          let px_range = max(0.5 * dot(vec2<f32>(q.p.z) / size, screen_tex), 1.0);
          let grow = min(q.p.x * scale, max(0.5 * px_range - 0.75, 0.0));
          // Keep sharp 3-channel MSDF corners for fill and subtle strokes; only
          // fall back to single-channel SDF for thick outlines or blurred shadows.
          let use_sdf = (q.p.y > 0.0) || (q.p.x * scale > 1.5);
          let sd = select(median(m.r, m.g, m.b), m.a, use_sdf);
          let outside = length(max(abs(in.local) - half, vec2<f32>(0.0))) * scale;
          let d = px_range * (sd - 0.5) + grow - outside;
          var cov = clamp(d + 0.5, 0.0, 1.0);
          if (q.p.y * scale > 1.0) {
            cov = 0.5 + 0.5 * erf_approx(d / (0.5 * q.p.y * scale * 1.4142135));
          }
          a *= select(preblend(cov, preblend_row), cov, skip_preblend);
        }
        // `bg-clip-text`: fill non-colour glyph with element's background gradient.
        if (q.k.y != 1u && q.w.x > 0.5) {
          let gi = u32(q.w.x) - 1u;
          let box = gradients[5u * gi + 2u];
          let inv = gradients[5u * gi + 3u];
          let origin = gradients[5u * gi + 4u];
          let mw = origin.z * css.x + origin.w * css.y + 1.0;
          let at = (mat2x2<f32>(inv.xy, inv.zw) * css + origin.xy) / select(mw, 1.0, abs(mw) < 1e-6);
          let mh = 0.5 * box.zw;
          let g = gradient_at(gi, at - box.xy - mh, mh);
          rgb = g.rgb;
          a *= g.a;
          dither = true;
          encoded = true;
        }
      }
      case 4u: {
        // Border ring: the analytic coverage difference
        // clamp(edge(outer) - edge(inner), 0, 1). A box that only moves
        // comes with its edges and widths on whole device pixels already
        // (og-ui's paint), so its ring is crisp.
        let w = q.p;
        let b_local = in.local;
        let b_half = half;
        let ihalf = b_half - 0.5 * vec2<f32>(w.w + w.y, w.x + w.z);
        let ic = 0.5 * vec2<f32>(w.w - w.y, w.x - w.z);
        let cshape = corner_byte & 0xfu;
        let max_w = vec4<f32>(max(w.x, w.w), max(w.x, w.y), max(w.z, w.y), max(w.z, w.w));
        // For 45° Bevel/Cut (cshape == 2), inset chamfer radius by (2 - sqrt(2)) * w
        // so the diagonal border keeps exact uniform thickness instead of bloating +35%.
        let bevel_shrink = select(1.0, 0.58578644, cshape == 2u);
        let ir = select(
          max(q.r - max_w * bevel_shrink, vec4<f32>(0.0)),
          q.r,
          cshape >= 3u && cshape <= 5u,
        );
        let d_outer = sd_shaped_box(b_local, b_half, q.r, corner_byte);
        let outer = edge_px(d_outer, scale, pix_edge);
        var inner = 0.0;
        let uniform_w = (w.x == w.y) && (w.y == w.z) && (w.z == w.w);
        let min_r = min(min(q.r.x, q.r.y), min(q.r.z, q.r.w));
        let min_h = min(b_half.x, b_half.y);
        var ring = 0.0;
        if (q.w.x > 0.0 && (q.k.z & 64u) != 0u && uniform_w && cshape == 0u && min_r >= min_h - 1.0 && min_h > 0.0) {
          let ht = 0.5 * min(w.x, min_h);
          let arc_r = max(min_h - ht, 0.0);
          let sweep = clamp(1.0 - q.w.x, 0.0, 1.0) * 6.2831853;
          ring = edge_px(sd_arc_round(b_local, arc_r, ht, q.w.y, sweep, q.w.z > 0.5), scale, pix_edge);
        } else {
          if (cshape >= 6u && uniform_w) {
            inner = edge_px(d_outer + w.x, scale, pix_edge);
          } else if (ihalf.x > 0.0 && ihalf.y > 0.0) {
            inner = edge_px(sd_shaped_box(b_local - ic, ihalf, ir, corner_byte), scale, pix_edge);
          }
          ring = clamp(outer - inner, 0.0, 1.0) * radial_wipe(b_local, q.w, scale);
        }
        if ((q.k.z & 32u) != 0u) {
          // Gradient border (`BORDER_GRADIENT`).
          let g = gradient_at(q.k.y, b_local, b_half);
          rgb = g.rgb;
          a = q.color.a * g.a * ring;
          dither = true;
          encoded = true;
        } else if ((q.k.z & 16u) != 0u) {
          // Four independent side colours (`BORDER_FOUR_COLORS`) with smooth 1px diagonal miter AA.
          let e = vec4<f32>(b_local.y + b_half.y, b_half.x - b_local.x, b_half.y - b_local.y, b_local.x + b_half.x)
            / max(w, vec4<f32>(1e-4));
          var side = 0u;
          var side2 = 0u;
          var best = e.x;
          var second = 1e9;
          let vals = array<f32, 4>(e.x, e.y, e.z, e.w);
          for (var si = 1u; si < 4u; si++) {
            if (vals[si] < best) {
              second = best;
              side2 = side;
              best = vals[si];
              side = si;
            } else if (vals[si] < second) {
              second = vals[si];
              side2 = si;
            }
          }
          let sc1 = stops[2u * (q.k.y + side)];
          let sc2 = stops[2u * (q.k.y + side2)];
          let w_ref = max(min(w[side], w[side2]), 1.0);
          let miter_t = clamp(0.5 - (second - best) * w_ref * scale * 0.5, 0.0, 0.5);
          let sc = mix(sc1, sc2, miter_t);
          rgb = sc.rgb;
          a = sc.a * ring;
        } else {
          a *= ring;
          if ((q.k.z & 15u) != 0u) {
            let e = vec4<f32>(b_local.y + b_half.y, b_half.x - b_local.x, b_half.y - b_local.y, b_local.x + b_half.x)
              / max(w, vec4<f32>(1e-4));
            var side = 0u;
            var side2 = 0u;
            var best = e.x;
            var second = 1e9;
            let vals = array<f32, 4>(e.x, e.y, e.z, e.w);
            for (var si = 1u; si < 4u; si++) {
              if (vals[si] < best) {
                second = best;
                side2 = side;
                best = vals[si];
                side = si;
              } else if (vals[si] < second) {
                second = vals[si];
                side2 = si;
              }
            }
            let c1_on = (q.k.z & (1u << side)) != 0u;
            let c2_on = (q.k.z & (1u << side2)) != 0u;
            let c1 = select(vec4<f32>(rgb, q.color.a), q.uv, c1_on);
            let c2 = select(vec4<f32>(rgb, q.color.a), q.uv, c2_on);
            let w_ref = max(min(w[side], w[side2]), 1.0);
            let miter_t = clamp(0.5 - (second - best) * w_ref * scale * 0.5, 0.0, 0.5);
            let sc = mix(c1, c2, miter_t);
            rgb = sc.rgb;
            a = sc.a * ring;
          }
        }
      }
      case 5u: {
        // Outer shadow: Evan Wallace separable 2D rounded-box shadow integral.
        // Under the box the shadow is wholly hidden: skip its integral.
        let body = edge(sd_shaped_box(in.local, half, q.r, corner_byte), scale);
        if (body >= 1.0) {
          cut = true;
        } else {
          let cov = box_shadow_cov(in.local - q.p.xy, half + vec2<f32>(q.p.w), grown(q.r, q.p.w), corner_byte, q.p.z, scale);
          a *= cov * (1.0 - body) * radial_wipe(in.local - q.p.xy, q.w, scale);
          dither = true;
        }
      }
      case 6u: {
        // Inset shadow: Evan Wallace separable 2D integral inside shaped box.
        let hole_half = half - vec2<f32>(q.p.w);
        var hole = 0.0;
        if (hole_half.x > 0.0 && hole_half.y > 0.0) {
          hole = box_shadow_cov(in.local - q.p.xy, hole_half, grown(q.r, -q.p.w), corner_byte, q.p.z, scale);
        }
        a *= edge(sd_shaped_box(in.local, half, q.r, corner_byte), scale) * (1.0 - hole) * radial_wipe(in.local, q.w, scale);
        dither = true;
      }
      case 7u: {
        let size = vec2<f32>(textureDimensions(page));
        let region = (q.uv.zw - q.uv.xy) * size;
        let tile = (q.k.z & 2u) != 0u;
        let fill = (q.k.z & 1u) != 0u;
        let pix = (q.k.z & 8u) != 0u;
        let at = in.local + half;
        let x = slice_axis(at.x, 2.0 * half.x, q.r.w, q.r.y, q.p.w, q.p.y, region.x, tile);
        let y = slice_axis(at.y, 2.0 * half.y, q.r.x, q.r.z, q.p.x, q.p.z, region.y, tile);
        var kx = x.z;
        var ky = y.z;
        if (!tile && x.y > 0.5) { kx = min(kx, ky); }
        if (!tile && y.y > 0.5) { ky = min(ky, x.z); }
        let k = vec2<f32>(kx, ky) / size;
        var sample_uv = q.uv.xy + vec2<f32>(x.x, y.x) / size;
        var dx = local_dx * k;
        var dy = local_dy * k;
        if (pix) {
          sample_uv = (floor(sample_uv * size) + vec2<f32>(0.5)) / size;
          dx = vec2<f32>(0.0);
          dy = vec2<f32>(0.0);
        }
        let s = textureSampleGrad(page, page_sampler, sample_uv, dx, dy);
        if ((q.k.z & 4u) == 0u) {
          rgb *= s.rgb;
        }
        a *= s.a;
        if (!fill && x.y > 0.5 && y.y > 0.5) {
          a = 0.0;
        }
        if (q.k.w != 0u && !pix) {
          a *= edge(sd_box_2d(in.local, half), scale);
        }
        a *= radial_wipe(in.local, q.w, scale);
      }
      case 10u: {
        let g_uv = (in.position.xy + frame.extra.zw - q.uv.xy) / q.uv.zw;
        let m = textureSampleGrad(
          page,
          page_sampler,
          g_uv,
          vec2<f32>(1.0 / q.uv.z, 0.0),
          vec2<f32>(0.0, 1.0 / q.uv.w),
        );
        if (m.a <= 0.0) {
          cut = true;
        } else {
          rgb = m.rgb / m.a;
          a *= m.a;
          encoded = true;
          dither = true;
          if ((q.k.z & 1u) != 0u) {
            let d = sd_shaped_box(in.local, half, q.r, corner_byte);
            if ((surface_flags & 0xffu) != 0u) {
              rgb = apply_surface(rgb, in.local, half, q.r, corner_byte, d, scale, in.position.xy, surface_flags);
            }
            a *= edge_px(d, scale, pix_edge);
          } else if (q.k.w != 0u) {
            a *= edge(sd_box_2d(in.local, half), scale);
          }
          a *= radial_wipe(in.local, q.w, scale);
        }
      }
      case 8u: {
        let at = q.rect.xy + half + in.local;
        let flags = u32(q.p.y);
        let d = segment_distance(at, q.uv.xy, q.uv.zw);
        if ((flags & 1u) != 0u) {
          let dp = segment_distance(at, q.r.xy, q.uv.xy);
          if (dp < d || ((flags & 4u) != 0u && dp == d)) {
            cut = true;
          }
        }
        if ((flags & 2u) != 0u) {
          let dn = segment_distance(at, q.uv.zw, q.r.zw);
          if (dn < d || ((flags & 8u) != 0u && dn == d)) {
            cut = true;
          }
        }
        a *= edge(d - 0.5 * q.p.x, scale);
      }
      case 11u: {
        a *= 1.0 - edge(length(in.local) - q.p.x, scale);
      }
      case 12u: {
        let cell = vec2<u32>(floor((in.local + half) / q.p.y));
        var h = (cell.x * 0x9e3779b9u) ^ (cell.y * 0x85ebca6bu);
        h ^= h >> 15u;
        h *= 0x2c1b3c6du;
        h ^= h >> 12u;
        let scatter = f32(h & 0xffffu) / 65536.0;
        a *= clamp((q.p.x * 1.25 - scatter) * 6.0, 0.0, 1.0);
      }
      case 13u: {
        let pflags = q.k.y;
        let sd = sd_path(in.local, q.p, f32(pflags & 1u));
        var fill_a = 0.0;
        var fill_rgb = rgb;
        if ((pflags & 2u) != 0u) {
          let fc = edge_px(sd.x, scale, pix_edge);
          if ((pflags & 8u) != 0u) {
            let g = gradient_at(q.k.z, in.local, half);
            fill_rgb = srgb_decode(g.rgb);
            fill_a = q.color.a * g.a * fc;
            dither = true;
          } else {
            fill_a = a * fc;
          }
        }
        var stroke_a = 0.0;
        if ((pflags & 4u) != 0u && q.r.x > 0.0) {
          stroke_a = q.uv.a * edge_px(abs(sd.y) - 0.5 * q.r.x, scale, pix_edge);
        }
        let out_a = stroke_a + fill_a * (1.0 - stroke_a);
        if (out_a > 1e-5) {
          rgb = (q.uv.rgb * stroke_a + fill_rgb * fill_a * (1.0 - stroke_a)) / out_a;
        }
        a = out_a * radial_wipe(in.local, q.w, scale);
      }
      default: {
        let d = sd_shaped_box(in.local, half, q.r, corner_byte);
        if ((surface_flags & 0xeffu) != 0u) {
          var s = srgb_encode(rgb);
          if ((surface_flags & 0xffu) != 0u) {
            s = apply_surface(s, in.local, half, q.r, corner_byte, d, scale, in.position.xy, surface_flags);
          }
          if ((surface_flags & 0xe00u) != 0u) {
            let m = surface_marks(in.local, half, d, scale, surface_flags);
            s = mix(s, mark_ink(s, q.uv), m.x);
            a += (1.0 - a) * m.y * clamp(a * 2.5, 0.0, 1.0);
          }
          rgb = s;
          encoded = true;
          dither = true;
        }
        a *= edge_px(d, scale, pix_edge) * radial_wipe(in.local, q.w, scale);
      }
    }
    // Its mask's alpha where it falls in the mask's box (CSS's mask-image).
    if (!cut && q.w.w > 0.5) {
      let mi = u32(q.w.w) - 1u;
      let box = gradients[5u * mi + 2u];
      let inv = gradients[5u * mi + 3u];
      let origin = gradients[5u * mi + 4u];
      let mw = origin.z * css.x + origin.w * css.y + 1.0;
      let at = (mat2x2<f32>(inv.xy, inv.zw) * css + origin.xy) / select(mw, 1.0, abs(mw) < 1e-6);
      let mh = 0.5 * box.zw;
      a *= gradient_alpha(mi, at - box.xy - mh, mh);
    }
    // Its rounded/shaped/oriented clip chain, in each clip's own space.
    if (!cut && q.f.y != 0u) {
      var next_round = q.f.y;
      loop {
        let ri = next_round - 1u;
        let box = gradients[ri];
        let t = gradients[ri + 3u];
        let rflags = u32(t.z + 0.5);
        if ((rflags & 512u) != 0u) {
          let inv_z = box.x * css.x + box.y * css.y + box.z;
          let panel_d = 1.0 / max(inv_z, 1e-6);
          let dims = vec2<f32>(textureDimensions(scene_depth));
          let sc = clamp(
            (in.position.xy + frame.extra.zw) * dims / max(frame.screen.xy, vec2<f32>(1.0)),
            vec2<f32>(0.0),
            dims - vec2<f32>(1.0),
          );
          let scene_d = textureLoad(scene_depth, vec2<i32>(sc), 0).r;
          if (scene_d < 5.0e8) {
            let depth_cfg = gradients[ri + 1u];
            let soft = max(depth_cfg.y, 1e-4);
            let vis = smoothstep(panel_d - box.w - soft, panel_d - box.w + soft, scene_d);
            a *= mix(depth_cfg.x, 1.0, vis);
          }
        } else {
          let inv = gradients[ri + 2u];
          let inv_p = gradients[ri + 4u];
          let pw = inv_p.x * css.x + inv_p.y * css.y + 1.0;
          let p = (mat2x2<f32>(inv.xy, inv.zw) * css + t.xy) / select(pw, 1.0, abs(pw) < 1e-6);
          let k = frame.output.z * abs(pw) * sqrt(abs(pw)) / sqrt(max(abs(inv_p.z), 1e-12));
          let rc = (rflags >> 1u) & 0xffu;
          var c = edge(sd_shaped_box(p - 0.5 * (box.xy + box.zw), 0.5 * (box.zw - box.xy), gradients[ri + 1u], rc), k);
          if ((rflags & 1u) != 0u) {
            c = 1.0 - c;
          }
          a *= c;
        }
        next_round = u32(t.w);
        if (next_round == 0u || a <= 0.0) { break; }
      }
    }
    if (a <= 0.0) {
      cut = true;
    }
    if (!cut) {
      if (!encoded) {
        rgb = srgb_encode(rgb);
      }
      if (q.f.x != 0u) {
        let fi = q.f.x - 1u;
        let c = vec4<f32>(rgb, a);
        let o = clamp(
          vec4<f32>(
            dot(gradients[fi], c),
            dot(gradients[fi + 1u], c),
            dot(gradients[fi + 2u], c),
            dot(gradients[fi + 3u], c),
          ) + gradients[fi + 4u],
          vec4<f32>(0.0),
          vec4<f32>(1.0),
        );
        rgb = o.rgb;
        a = o.a;
        if (a <= 0.0) {
          cut = true;
        }
      }
    }
  }
  if (cut) {
    discard;
  }
  if (emissive) {
    let gain = (f32(glow_u) / 127.0) * 4.0;
    return vec4<f32>(srgb_decode(rgb) * (a * gain), 0.0);
  }
  if (dither) {
    // Triangular-distribution IGN dither (Gjøl, "Banding in Games", 2016).
    let u = ign(in.position.xy) * 2.0 - 1.0;
    let n = sign(u) * (1.0 - sqrt(1.0 - abs(u))) * frame.extra.x;
    rgb = clamp(rgb + vec3<f32>(n), vec3<f32>(0.0), vec3<f32>(1.0));
    if ((q.k.x == 5u || q.k.x == 6u) && a > 0.002 && a < 0.998) {
      a = clamp(a + n, 0.0, 1.0);
    }
  }
  // Blend mode adaptation (`q.f.z`: 0 normal, 1 add, 2 screen, 3 multiply).
  if (q.f.z == 2u) {
    return vec4<f32>(rgb * a, a);
  }
  if (q.f.z == 3u) {
    return vec4<f32>(mix(vec3<f32>(1.0), rgb, a), a);
  }
  return vec4<f32>(rgb, a);
}

@fragment
fn fs_paint(in: PaintOut) -> @location(0) vec4<f32> {
  return shade_paint(in, false);
}

@fragment
fn fs_paint_glow(in: PaintOut) -> @location(0) vec4<f32> {
  return shade_paint(in, true);
}

@vertex
fn vs_layer(@builtin(vertex_index) vi: u32) -> @builtin(position) vec4<f32> {
  return fullscreen_clip(vi);
}

@fragment
fn fs_layer(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
  let c = textureLoad(page, vec2<i32>(at.xy), 0);
  if (c.a <= 0.0) {
    discard;
  }
  return vec4<f32>(srgb_decode(c.rgb / c.a), c.a);
}

@group(2) @binding(0) var behind: texture_2d<f32>;

@fragment
fn fs_layer_over(@builtin(position) at: vec4<f32>) -> @location(0) vec4<f32> {
  let p = vec2<i32>(at.xy);
  let c = textureLoad(page, p, 0);
  if (c.a <= 0.0) {
    discard;
  }
  let b = textureLoad(behind, p, 0);
  let rgb = c.rgb + srgb_encode(b.rgb) * (1.0 - c.a);
  return vec4<f32>(srgb_decode(rgb), c.a + b.a * (1.0 - c.a));
}
