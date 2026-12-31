// W2: a sea's surface curvature about the camera (water_caustics.wgsl), a uniform (the lit pipelines' storage
// buffers are spent): per texel its Hessian (xx, zz, xz) as three signed 10-bit words, each the square root of its
// share of CAUSTIC_H (finer near zero, where most of the sea's curvature lies); after its rows, the surface's height
// over its rest level on a wider grid about the same centre, two half floats a word.
struct CausticGrid { w: array<vec4<u32>, 1024> };
@group(0) @binding(10) var<uniform> caustic_grid: CausticGrid;
const CAUSTIC_H: f32 = 8.0;

fn caustic_word(q: u32) -> f32 {
  let s = (f32(q & 1023u) - 511.0) / 511.0;
  return sign(s) * s * s * CAUSTIC_H;
}

fn caustic_h(i: vec2<i32>, n: i32) -> vec3<f32> {
  let k = u32(clamp(i.y, 0, n - 1) * n + clamp(i.x, 0, n - 1));
  let w = caustic_grid.w[k / 4u][k % 4u];
  return vec3<f32>(caustic_word(w), caustic_word(w >> 10u), caustic_word(w >> 20u));
}

fn caustic_height(i: vec2<i32>, n: i32) -> f32 {
  let half = n / 2;
  let c = clamp(i, vec2<i32>(0), vec2<i32>(half - 1));
  let k = u32(n * n + c.y * (half / 2) + c.x / 2);
  return unpack2x16float(caustic_grid.w[k / 4u][k % 4u])[c.x % 2];
}

// How far `p` lies under the drawn surface (m; not above 0 out of the water): under the waves where the grid holds
// them, some 35 m about the camera, and past it under half their significant height below the rest level, so what
// stands dry in a trough is not lit as a bed.
fn water_depth(p: vec3<f32>) -> f32 {
  let rest = frame.caustics.x - p.y;
  let swing = frame.caustics_cells[1].z;
  if (swing <= 0.0 || rest <= -3.0 * swing) { return rest; }
  if (frame.caustics_cells[1].w < 0.5) { return rest - swing; }
  let g = frame.caustics_cells[0];
  let n = i32(g.w);
  let half = f32(n / 2);
  // The Hessian's texel by 6, about the same centre (water_caustics.wgsl).
  let u = (p.xz - g.xy) / (6.0 * g.z) + half / 3.0;
  let i = vec2<i32>(floor(u));
  let f = fract(u);
  let h = mix(mix(caustic_height(i, n), caustic_height(i + vec2<i32>(1, 0), n), f.x),
              mix(caustic_height(i + vec2<i32>(0, 1), n), caustic_height(i + vec2<i32>(1, 1), n), f.x), f.y);
  let edge = max(abs(u.x / half - 0.5), abs(u.y / half - 0.5)) * 2.0;
  return rest + mix(h, -swing, smoothstep(0.75, 0.92, edge));
}

// The reach of the frame's rivers nearest `p` (frame.river_shores), which alone says what water stands by it: past a
// reach's ends its neighbour's stands, higher or lower. Its first row, how far `p` lies off its line across the ground
// and how high over its water (m).
struct RiverReach {
  row: u32,
  at: vec2<f32>,
};

fn river_reach(p: vec3<f32>) -> RiverReach {
  var o = RiverReach(0u, vec2<f32>(0.0));
  var nearest = 1e12;
  for (var i = 0u; i < 16u; i++) {
    let ends = frame.river_shores[3u * i];
    let water = frame.river_shores[3u * i + 1u];
    if (water.z <= 0.0) { break; }
    let ab = ends.zw - ends.xy;
    let t = saturate(dot(p.xz - ends.xy, ab) / max(dot(ab, ab), 1e-12));
    let by = vec2<f32>(length(p.xz - (ends.xy + ab * t)), p.y - mix(water.x, water.y, t));
    if (dot(by, by) < nearest) { nearest = dot(by, by); o = RiverReach(3u * i, by); }
  }
  return o;
}

// How far down the river `p` lies past the end of the reach at `row` (m).
fn river_past(p: vec3<f32>, row: u32) -> f32 {
  let ends = frame.river_shores[row];
  let run = ends.zw - ends.xy;
  return dot(p.xz - ends.zw, run) / max(length(run), 1e-6);
}

// How much of a reach's bed lies `past` its end (0..1): a lip is where the bed ends, and past it stands the wall the
// water falls clear of.
fn river_bed(past: f32, row: u32) -> f32 {
  return 1.0 - frame.river_shores[row + 2u].y * smoothstep(-0.5, 0.0, past);
}

// How far past a river's edge its caustics have faded out (m).
const RIVER_EDGE: f32 = 0.5;

// Whether a river's water stands over `p` (0..1), which lies under the level and in the rectangle the frame's caustics
// take it for: the rock beside a fall does too, under the lip and in the air, and under the bed where the wall leans in
// behind the lip. Beyond the reaches the frame carries only those two say.
fn river_over(p: vec3<f32>) -> f32 {
  let r = river_reach(p);
  if (r.at.y >= 0.0) { return 0.0; }
  let off = r.at.x - frame.river_shores[r.row + 1u].z;
  let past = river_past(p, r.row);
  let bed = frame.river_shores[r.row + 2u];
  let below = bed.y * smoothstep(-2.0, -1.0, past) * smoothstep(0.0, 0.5, -r.at.y - bed.x);
  let over = river_bed(past, r.row) * (1.0 - below) * (1.0 - smoothstep(0.0, RIVER_EDGE, off));
  let reach_far = frame.river_shores[2].w;
  if (reach_far <= 0.0) { return over; }
  return mix(over, 1.0, smoothstep(0.6 * reach_far, 0.9 * reach_far, distance(p, frame.view_pos.xyz)));
}

// A sea's long waves' curvature over `p`, `depth` under its surface (water_caustics.wgsl): the Hessian of the drawn
// surface at the point the refracted sun came through, fading out at the grid's edge (it holds 24 m about the
// camera). Its 0.4 m texels hold only waves some 2 m and longer, which move and bend the shorter waves' lines
// (`ripple_caustics`) but focus none of their own at these depths: drawn alone, the few long waves the grid holds
// interfered into a regular lattice of soft blobs.
fn wave_hessian(p: vec3<f32>, depth: f32) -> vec3<f32> {
  let g = frame.caustics_cells[0];
  let n = i32(g.w);
  let l = normalize(frame.light_dir.xyz);
  let t = refract(-l, vec3<f32>(0.0, 1.0, 0.0), 1.0 / 1.33);
  let s = p.xz - t.xz * (depth / max(-t.y, 0.05));
  let u = (s - g.xy) / g.z;
  let i = vec2<i32>(floor(u));
  let f = u - floor(u);
  let h = mix(mix(caustic_h(i, n), caustic_h(i + vec2<i32>(1, 0), n), f.x),
              mix(caustic_h(i + vec2<i32>(0, 1), n), caustic_h(i + vec2<i32>(1, 1), n), f.x), f.y);
  let edge = max(abs(u.x / f32(n) - 0.5), abs(u.y / f32(n) - 0.5)) * 2.0;
  return h * (1.0 - smoothstep(0.7, 1.0, edge));
}

// The ripples that focus a lake's caustics, and a sea's waves shorter than its curvature grid holds: six travelling
// waves over an octave of lengths, their directions spread round the compass, drawn at two neighbouring octaves at once,
// so the cells they leave are large and small together. Per wave: its whole cycles across a tile of 16 cells along x and
// z (so the pattern is exact wherever the frame's origin lies: caustics.rs), one over the square of its cycles (each
// bends the surface alike), and the square root of its cycles (its speed: a deep-water wave's).
const RIPPLES: i32 = 6;
// The curvature (1/m) each gives at 0.7 cells per metre: a breeze's wavelets, a metre or two long and a centimetre or two high.
const RIPPLE_CURVATURE: f32 = 0.52;
// How far past the flat surface's light an octave has bent it where it is drawn alone: its bright lines just formed.
const RIPPLE_FOCUS: f32 = 0.7;
// The most a line gathers over the flat surface's light, and what the lines' mean is so.
const RIPPLE_BRIGHTEST: f32 = 6.0;
const RIPPLE_MEAN: f32 = 1.05;
// How fast what no wave here draws blurs the lines with depth (1/m): the finest ripples' and the sun's own width.
const RIPPLE_BLUR: f32 = 0.12;
// The lines' share of the sun's light on the bed. They reach six times the flat surface's light where the callers
// add them times the albedo and the sun (a diffuse surface returns 1 / pi of that), so at their full value every
// line clipped to white: over pi they are as bright as the light that makes them.
const RIPPLE_LIGHT: f32 = 1.0 / PI;

fn ripple(i: i32) -> vec4<f32> {
  var waves = array<vec4<f32>, 6>(
    vec4<f32>(11.0, -2.0, 0.0080, 3.3437), vec4<f32>(13.0, 11.0, 0.003448, 4.1267),
    vec4<f32>(9.0, 10.0, 0.005525, 3.6679), vec4<f32>(0.0, 20.0, 0.0025, 4.4721),
    vec4<f32>(-9.0, 12.0, 0.004444, 3.8730), vec4<f32>(-10.0, 6.0, 0.007353, 3.4149));
  return waves[i];
}

// How the ripples `octave` times two as long bend the light at `cell` (cells of the surface, from the tile's corner),
// each by `bend`: how far they carry it (cells) and that's derivative (xx, zz, xz).
struct RippleBend {
  to: vec2<f32>,
  h: vec3<f32>,
};

fn ripple_bend(cell: vec2<f32>, octave: f32, bend: f32, seconds: f32) -> RippleBend {
  let size = exp2(octave);
  let u = fract(cell / (16.0 * size)) * 2.0 * PI;
  let rate = seconds * inverseSqrt(size);
  var o = RippleBend(vec2<f32>(0.0), vec3<f32>(0.0));
  for (var i = 0; i < RIPPLES; i++) {
    let w = ripple(i);
    let a = dot(w.xy, u) + rate * w.w + f32(i) * 2.4 + octave * 1.7;
    o.to -= w.xy * (sin(a) * w.z);
    o.h -= vec3<f32>(w.x * w.x, w.y * w.y, w.x * w.y) * (cos(a) * w.z);
  }
  o.to *= bend * 16.0 * size / (2.0 * PI);
  o.h *= bend;
  return o;
}

// Both octaves' bend, `octave`'s by bend.x and the next's by bend.y, over a sea's long waves' (`long`: a derivative).
fn ripples_bend(cell: vec2<f32>, octave: f32, bend: vec2<f32>, seconds: f32, long: vec3<f32>) -> RippleBend {
  var o = RippleBend(vec2<f32>(0.0), long);
  if (bend.x > 0.0) { let b = ripple_bend(cell, octave, bend.x, seconds); o.to += b.to; o.h += b.h; }
  if (bend.y > 0.0) { let b = ripple_bend(cell, octave + 1.0, bend.y, seconds); o.to += b.to; o.h += b.h; }
  return o;
}

// The light the ripples gather at the bed under `cell`, less the flat surface's. What reaches it left the surface
// somewhere else: a step of Newton's method finds where, and there 1 / |det(I + H)| is what the bent light is
// gathered by (Watt's refracted area). Taken straight over the bed instead, a bright place was as wide as the piece of
// surface that lights it, and the lines were blobs and rings.
fn ripple_light(cell: vec2<f32>, octave: f32, bend: vec2<f32>, seconds: f32, long: vec3<f32>) -> f32 {
  let b = ripples_bend(cell, octave, bend, seconds, long);
  let j = vec2<f32>(1.0) + b.h.xy;
  let d = j.x * j.y - b.h.z * b.h.z;
  let steep = select(-1.0, 1.0, d >= 0.0) * max(abs(d), 0.35);
  let s = cell - vec2<f32>(j.y * b.to.x - b.h.z * b.to.y, j.x * b.to.y - b.h.z * b.to.x) / steep;
  let h = ripples_bend(s, octave, bend, seconds, long).h;
  let det = (1.0 + h.x) * (1.0 + h.y) - h.z * h.z;
  return min(1.0 / max(abs(det), 0.12), RIPPLE_BRIGHTEST) - RIPPLE_MEAN;
}

// A lake's caustics at `p`, `depth` under its surface, as a sample `width` metres across there sees them: what its
// ripples focus there, traced back along the refracted sun to the surface. Ripples of every length cross a lake,
// the longer ones flatter (their slope as the square root of their length), so each depth has the ripples that
// focus on it: the surface is drawn in octaves, the two about the receiver's depth together, and its cells grow with
// depth as its two-thirds power (a hand wide in the shallows, metres wide ten metres down) while the lines stay as
// sharp. Where the sample holds whole cells they fade to their mean.
// `tile`: the frame's origin in the ripples' tile (cells); `long`: a sea's long waves' Hessian (1/m; zero on a lake).
fn ripple_caustics(p: vec3<f32>, depth: f32, width: f32, tile: vec2<f32>, long_h: vec3<f32>) -> f32 {
  let l = normalize(frame.light_dir.xyz);
  if (l.y <= 0.0) { return 0.0; }
  let scale = frame.caustics.z;
  let t = refract(-l, vec3<f32>(0.0, 1.0, 0.0), 1.0 / 1.33);
  let run = depth / max(-t.y, 0.05);
  let cell = (p.xz - t.xz * run) * scale + tile;
  let long = long_h * (run * 0.248);
  let k = run * 0.248 * scale / 0.7;
  // An octave up the ripples are twice as long and 2^1.5 as flat.
  let at = clamp(log2(max(k / RIPPLE_FOCUS, 1e-4)) / 1.5, -2.0, 4.0);
  let octave = floor(at);
  // The sample's width in the ripples' radians.
  let reach = width * 6.7 * scale * exp2(-octave);
  let keep = 1.0 - smoothstep(vec2<f32>(0.5), vec2<f32>(2.0), vec2<f32>(reach, reach * 0.5));
  // The sun's seconds to the ripples': a deep-water wave's sqrt(g k), k a cycle of the tile.
  let seconds = frame.time.x * 1.963 * sqrt(scale);
  // Both octaves on one surface, the nearer its focus the more of each.
  let bend = RIPPLE_CURVATURE * k * exp2(-1.5 * octave) * vec2<f32>(1.0, 0.35355339) * sqrt(vec2<f32>(1.0 - (at - octave), at - octave)) * keep;
  if (max(bend.x, bend.y) <= 0.0) { return 0.0; }
  let light = ripple_light(cell, octave, bend, seconds, long) * max(keep.x, keep.y) * exp(-depth * RIPPLE_BLUR);
  return clamp(light, -0.8, 5.0);
}

// A pixel's reach along a level bed at `p` (m): a pixel some 1.2 mrad wide, stretched by a grazing view (0 for an
// orthographic eye).
fn bed_reach(p: vec3<f32>) -> f32 {
  let to = frame.view_pos.xyz - p;
  let dist = length(to);
  return select(0.0012 * dist * dist / max(abs(to.y), 0.25 * dist), 0.0, frame.view_pos.w > 0.5);
}

// Whether a pipeline has the caustics' code (pipeline_features.rs).
override OG_CAUSTICS: bool = true;

// The sun's light at `p` under the frame's water over what a flat surface would pass there, less 1 (0: as the flat
// surface lights it; 0 above the water and outside it), as a sample `width` metres across sees it: the one light
// field the waves make of the sun in the water. What lies under the water is lit by it (`caustics`), and the water
// itself scatters it to the eye as the light shafts (volumetric.wgsl `water_in`), so a shaft ends in the bright
// line it draws on the bed. Its short waves' lines (`ripple_caustics`), under a sea (W2) bent and moved by its long
// waves (`wave_hessian`); fading in below the surface and out with depth, as the light scatters.
fn water_focus(p: vec3<f32>, width: f32) -> f32 {
  if (!OG_CAUSTICS) { return 0.0; }
  let c = frame.caustics;
  if (c.y <= 0.0) { return 0.0; }
  let area = frame.caustics_area;
  if (any(p.xz < area.xy) || any(p.xz > area.zw)) { return 0.0; }
  let depth = water_depth(p);
  if (depth <= 0.0) { return 0.0; }
  var fade = c.y * smoothstep(0.0, 0.4, depth) * exp(-depth * c.w);
  if (frame.caustics_cells[1].z < 0.0) { fade *= river_over(p); }
  if (fade <= 0.0) { return 0.0; }
  if (frame.caustics_cells[1].w > 0.5) {
    return ripple_caustics(p, depth, width, frame.caustics_cells[1].xy, wave_hessian(p, depth)) * fade;
  }
  return ripple_caustics(p, depth, width, frame.caustics_cells[0].xy, vec3<f32>(0.0)) * fade;
}

// Caustics on a surface at `p` under the frame's water: the water's light there (`water_focus`) as a pixel sees it,
// a lake's at RIPPLE_LIGHT.
fn caustics(p: vec3<f32>) -> f32 {
  if (!OG_CAUSTICS) { return 0.0; }
  let light = water_focus(p, bed_reach(p));
  // A sea's too: it was added at the full light, pi times what a diffuse surface returns of it.
  return light * RIPPLE_LIGHT;
}
