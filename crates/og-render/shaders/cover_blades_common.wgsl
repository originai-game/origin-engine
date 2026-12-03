// Grass (blades.rs): what the chunks' fill, the blade draws and the
// terrain's far tint share. No bindings; needs wind_common.wgsl before it.
//
// Ported from bevy_grass v0.20.3 (src/shaders/common.wesl, wind.wesl;
// third_party/bevy-grass). MIT License, Copyright (c) 2026 Gediminas
// Mikelenas. Permission is hereby granted, free of charge, to any person
// obtaining a copy of this software and associated documentation files
// (the "Software"), to deal in the Software without restriction,
// including without limitation the rights to use, copy, modify, merge,
// publish, distribute, sublicense, and/or sell copies of the Software,
// and to permit persons to whom the Software is furnished to do so,
// subject to the following conditions: The above copyright notice and
// this permission notice shall be included in all copies or substantial
// portions of the Software. THE SOFTWARE IS PROVIDED "AS IS", WITHOUT
// WARRANTY OF ANY KIND, EXPRESS OR IMPLIED, INCLUDING BUT NOT LIMITED TO
// THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR PURPOSE AND
// NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE
// LIABLE FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION
// OF CONTRACT, TORT OR OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION
// WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE SOFTWARE.

// A blade's width is stored up to this many times the field's.
const GRASS_WIDTH_RANGE: f32 = 4.0;
// Vertex indices between one level of detail and the next: a draw's
// base vertex is (its record * 4 + its level) * GRASS_LOD_STRIDE
// (blades.rs LOD_STRIDE).
const GRASS_LOD_STRIDE: u32 = 64u;
// Local vertex offset of the second orthogonal plane in a crossed blade.
const GRASS_PLANE_STRIDE: u32 = 32u;
// How much a gust brightens the blades it presses down.
const GRASS_GUST_SHEEN: f32 = 1.5;

// The shiver of a full-detail blade's tip, in metres sideways: `t` 0 at
// the root and 1 at the tip.
fn grass_flutter(w: WindField, amount: f32, seed: f32, t: f32, height: f32, previous: bool) -> f32 {
  let time = select(w.time.x, w.time.y, previous);
  let shiver = sin(time * wind_periodic(11.0) + seed * 37.0 + t * 4.0);
  return shiver * 0.06 * w.dir.z * amount * t * t * height;
}

// The clump (a Voronoi cell of side `size`) at point `p` of the terrain's
// space: x its tint, y another value of it (its height and dryness), both
// in [0, 1); zw the point's offset from the clump's centre.
fn grass_clump(p: vec2<f32>, size: f32, seed: u32) -> vec4<f32> {
  let q = p / size;
  let base = floor(q);
  var best = 1e9;
  var id = 0u;
  var centre = q;
  for (var dz = -1; dz <= 1; dz++) {
    for (var dx = -1; dx <= 1; dx++) {
      let c = base + vec2<f32>(f32(dx), f32(dz));
      let ci = vec2<i32>(c);
      let h = wind_hash2(wind_hash2(bitcast<u32>(ci.x), bitcast<u32>(ci.y)), seed);
      let site = c + vec2<f32>(hash_to_unit(h), hash_to_unit(pcg(h)));
      let d = dot(site - q, site - q);
      if (d < best) {
        best = d;
        id = h;
        centre = site;
      }
    }
  }
  return vec4<f32>(hash_to_unit(pcg(id ^ 0x5bd1e995u)), hash_to_unit(pcg(id ^ 0x1b873593u)), (q - centre) * size);
}

// How much brighter grass at world point `at` shows where a gust presses
// it down (its paler, glossier sides turned up), by `amount` (blades.rs
// GUST_SHEEN): the same on the blades and on the ground past them, so a
// gust band rolls across both.
fn grass_gust_sheen(w: WindField, at: vec2<f32>, amount: f32) -> f32 {
  let g = wind_gust(w, at, false);
  return 1.0 + amount * w.dir.z * (smoothstep(0.4, 0.75, g) - 0.2);
}

// How cured the ground's grass is at world point `at` (0 green, 1 straw),
// `dryness` of it on average: drifts tens of metres across where the
// ground is drier, softer patches a dozen metres across within them
// (two octaves of the noise, turned off the world's axes), with no
// clump-sized spots: dryness follows the ground, not the clumps.
fn grass_dry_share(at: vec2<f32>, dryness: f32) -> f32 {
  let q = at / 48.0;
  let r = vec2<f32>(q.x * 0.8 - q.y * 0.6, q.x * 0.6 + q.y * 0.8);
  let drift = 0.65 * wind_noise(r + vec2<f32>(13.0, 71.0)) + 0.35 * wind_noise(r * 3.7 + vec2<f32>(5.0, 29.0));
  return min(dryness * 2.2 * smoothstep(0.3, 0.75, drift), 1.0);
}

// How cured the blades of clump `clump` (its tint, 0..1) at `at` are: the
// ground's (grass_dry_share), each clump a little more or less.
fn grass_dryness(at: vec2<f32>, dryness: f32, clump: f32) -> f32 {
  return clamp(grass_dry_share(at, dryness) * (0.75 + 0.5 * clump), 0.0, 1.0);
}

// The colour of dried grass as bright as `c`.
fn grass_straw(c: vec3<f32>) -> vec3<f32> {
  return vec3<f32>(dot(c, vec3<f32>(0.3, 0.59, 0.11))) * vec3<f32>(1.25, 1.1, 0.6);
}

// A blade as a chunk's fill stores it (cover_blades_fill.wgsl) and the draws
// read it, 16 bytes, its place in its chunk's terrain space: x its root's
// x and z across the chunk (16 bits each), y its height over the
// terrain's range (16 bits), its facing and seed (8 each); z its height
// and width (shares of the field's tallest and of GRASS_WIDTH_RANGE times
// its width, 8 each), its clump's tint (8) and its variant tile (4:
// 0..variants); w its rank over the share its spot keeps (12 bits: a
// draw keeps it while the distance's share is above it), and how far it
// leans out of its clump at rest (8 bits each, x and z, -1..1, the
// terrain's space).
struct GrassBlade {
  root: vec3<f32>,
  facing: f32,
  height: f32,
  width: f32,
  seed: f32,
  clump: f32,
  variant: u32,
  rank: f32,
  away: vec2<f32>,
};

fn grass_q(v: f32, max_value: f32) -> u32 {
  return u32(round(clamp(v, 0.0, 1.0) * max_value));
}

// `b` packed, its root (the terrain's space) over the chunk from
// `corner` (x, z) `side` across and the terrain's heights from `low`
// `range` up.
fn grass_pack(b: GrassBlade, corner: vec2<f32>, side: f32, low: f32, range: f32) -> vec4<u32> {
  let r = (b.root.xz - corner) / side;
  let y = (b.root.y - low) / max(range, 1e-6);
  let facing = u32(fract(b.facing) * 256.0) & 0xffu;
  return vec4<u32>(
    grass_q(r.x, 65535.0) | (grass_q(r.y, 65535.0) << 16u),
    grass_q(y, 65535.0) | (facing << 16u) | (grass_q(b.seed, 255.0) << 24u),
    grass_q(b.height, 255.0) | (grass_q(b.width, 255.0) << 8u) | (grass_q(b.clump, 255.0) << 16u) | ((b.variant & 0xfu) << 24u),
    grass_q(b.rank, 4095.0) | (grass_q(b.away.x * 0.5 + 0.5, 255.0) << 12u) | (grass_q(b.away.y * 0.5 + 0.5, 255.0) << 20u),
  );
}

// grass_pack's inverse, the root in the terrain's space.
fn grass_unpack(words: vec4<u32>, corner: vec2<f32>, side: f32, low: f32, range: f32) -> GrassBlade {
  var b: GrassBlade;
  b.root = vec3<f32>(
    corner.x + f32(words.x & 0xffffu) / 65535.0 * side,
    low + f32(words.y & 0xffffu) / 65535.0 * range,
    corner.y + f32(words.x >> 16u) / 65535.0 * side,
  );
  b.facing = f32((words.y >> 16u) & 0xffu) / 256.0;
  b.seed = f32(words.y >> 24u) / 255.0;
  b.height = f32(words.z & 0xffu) / 255.0;
  b.width = f32((words.z >> 8u) & 0xffu) / 255.0;
  b.clump = f32((words.z >> 16u) & 0xffu) / 255.0;
  b.variant = (words.z >> 24u) & 0xfu;
  b.rank = f32(words.w & 0xfffu) / 4095.0;
  b.away = vec2<f32>(f32((words.w >> 12u) & 0xffu), f32((words.w >> 20u) & 0xffu)) / 255.0 * 2.0 - 1.0;
  return b;
}

// The four control points of a blade `height` tall whose tip is offset
// by `offset` (a share of its height, world x and z), drooping by `droop`
// (0..1), relative to its root: a cubic Bezier as Ghost of Tsushima's
// blades (Wohllaib, *Procedural Grass in Ghost of Tsushima*, GDC 2021):
// the stem rises from the root, the midpoint control carries the tilt
// and the arch, and the tip lands where the bend puts it, the curve
// scaled so its length stays the blade's (Gravesen's length estimate for
// a cubic, the mean of its chord and its control polygon, twice).
fn grass_curve(height: f32, offset: vec2<f32>, droop_wanted: f32) -> array<vec3<f32>, 4> {
  let wanted = offset * height;
  let leaning = dot(wanted, wanted) > 1e-12;
  let droop = select(0.0, droop_wanted, leaning);
  let horizontal = min(length(wanted) + droop * 0.7 * height, height * 0.95);
  let dir = select(vec2<f32>(0.0), normalize(wanted), horizontal > 1e-6 && leaning);
  let ratio = horizontal / max(height, 1e-6);
  let p0 = vec3<f32>(0.0);
  var p3 = vec3<f32>(dir.x * horizontal, sqrt(max(height * height - horizontal * horizontal, 0.0)) * (1.0 - 0.7 * droop), dir.y * horizontal);
  // The stem: straight up a third of the blade, leaning a little.
  var p1 = vec3<f32>(dir.x * horizontal * 0.05, height * 0.33, dir.y * horizontal * 0.05);
  // The midpoint control: most of the lean, high enough for the arch.
  let arch = mix(height * max(0.72 * (1.0 - 0.5 * ratio), 0.3), height * 0.95, min(droop * 2.0, 1.0));
  var p2 = vec3<f32>(dir.x * horizontal * 0.6, arch, dir.y * horizontal * 0.6);
  for (var i = 0; i < 2; i++) {
    let chord = distance(p3, p0);
    let polygon = distance(p1, p0) + distance(p2, p1) + distance(p3, p2);
    let scale = height / max((chord + polygon) * 0.5, 1e-6);
    p1 *= scale;
    p2 *= scale;
    p3 *= scale;
  }
  return array<vec3<f32>, 4>(p0, p1, p2, p3);
}

// The point of cubic `c` at `t`.
fn grass_curve_point(c: array<vec3<f32>, 4>, t: f32) -> vec3<f32> {
  let u = 1.0 - t;
  return c[0] * (u * u * u) + c[1] * (3.0 * u * u * t) + c[2] * (3.0 * u * t * t) + c[3] * (t * t * t);
}

// The (unnormalised) tangent of cubic `c` at `t`.
fn grass_curve_tangent(c: array<vec3<f32>, 4>, t: f32) -> vec3<f32> {
  let u = 1.0 - t;
  return (c[1] - c[0]) * (3.0 * u * u) + (c[2] - c[1]) * (6.0 * u * t) + (c[3] - c[2]) * (3.0 * t * t);
}
