// The disturbance (systems/water/disturbance.rs): a square of dynamic waves over a body of water, stepped
// once per tick of what cuts it and drawn on top of the body's own waves (water_surface.wgsl `stir_at`): a clipmap's
// vertices are displaced by it, every surface's normal and foam take its slopes and foam. Picture only: the tick floats
// bodies on its own waves.
//
// The waves are eWave's (Tessendorf, "eWave: Using an Exponential Solver on the iWave Problem", 2014; the algorithm,
// re-derived here): linear deep water, h'' = -g sqrt(-laplacian) (h + p), solved exactly per Fourier mode over the
// tick, each wave vector k turning (U, V) by its own omega = sqrt(g |k|), so every wavelength runs at deep water's own
// speed, a moving hull draws a Kelvin wedge of 19.5 degrees with its transverse and diverging waves (rather than the
// Mach cone of a plain wave equation), and the step is stable at any tick. A hull is a pressure patch p, the head of
// the water it pushes aside under each part of its footprint, so it weighs on the water what the water bears of it and
// nothing once it is clear of it: a still hull settles in its own dent with no waves, a moving one radiates its bow
// wave, its wake and its stern's trough. The grid's edge soaks the waves up in real space, so the transform's wrap
// never shows. No face stands steeper than water does: what is over that slides down it, white. Foam is laid there,
// where a crest grows steep enough to break and along a moving hull's sides, then spreads and thins.
//
// A step is four passes: `press` moves the grid with the view and writes the hulls' dent and their side foam (state
// A into B; on the first step from calm water the surface starts resting in the dents); `rows` transforms (h + p, v) along x; `columns` along z, turns each mode, and transforms back along z;
// `unrows` back along x into the new state (B and the spectrum into A). `compose` writes what the surfaces draw.
//
// Prepended by the grid's side (N points, LOGN = log2 N, HALF = N / 2: a workgroup's threads), the library and
// fft.wgsl, whose transform is ported from Noniv/web-ocean's js/wgsl/sim.js (MIT, Copyright (c) 2026 Maksymilian
// Dendura).

struct Params {
  // x: local wind impulse duration (s, first step only), y: cell (m), z: step dt (s), w: waves' damping (1/s)
  size: vec4<f32>,
  // xy: the cells the grid moved since the last step (`press` reads from i + shift), z: the tick's first cut, w: its cuts
  shift: vec4<f32>,
  // xy: the grid's centre (frame xz), z: the foam kept a step, w: 1 on the first step from calm water (its hulls
  // settle into their dents: a floating hull's equilibrium, h = -p, so starting raises no waves)
  centre: vec4<f32>,
  // x: the foam laid a step at full steepness, y: the edge's fade (a fraction of the side), z: the hulls' side foam a
  // step, w: the highest crest (m; a trough twice as deep)
  foam: vec4<f32>,
  // x: the tick's first stir among the cuts, y: its stirs, z: the tick's first hull among the presses, w: the most
  // the hulls press with at a point (m)
  stirs: vec4<f32>,
};

// A hull as it cut the water after the tick: its footprint's centre (frame xz) and own x axis (xz), then its half
// extents along its axes and, last, its horizontal speed (m/s).
struct Cut {
  frame: vec4<f32>,
  extra: vec4<f32>,
  // A hull's xy: its cells along its axes. An og.WaterStir's x: 0 a disc, 1 a ring, 2 a strip, y: the ring's band (m), z: the water it throws (0..1)
  stir: vec4<f32>,
  // xyz: the head of water it bears with (m), along the way it pushes
  press: vec4<f32>,
};

const G: f32 = 9.81;
// og_env's Draft::CELLS.
const PRESS_CELLS: u32 = 48u;
// The steepest water stands (Stokes' limit, ak 0.44): past it the water slides down its own face.
const BREAK_SLOPE: f32 = 0.44;
// How fast it slides (1/s), and the most of a step's difference that may cross between two points.
const BREAK_RATE: f32 = 12.0;
const BREAK_MOST: f32 = 0.24;

@group(0) @binding(0) var<uniform> params: Params;
// (height, vertical velocity, foam, the hulls' dent) a point.
@group(0) @binding(1) var state_in: texture_2d<f32>;
@group(0) @binding(2) var state_out: texture_storage_2d<rgba32float, write>;
@group(0) @binding(3) var<storage, read> cuts: array<Cut>;
// Each hull's cells, PRESS_CELLS to a hull, its first axis fastest: the head it presses with (m) and the speed it strikes
// the water with (m/s, negative).
@group(0) @binding(7) var<storage, read> presses: array<vec2<f32>>;
// The spectrum between the passes: per texel (h + p, v) as two complex values, rows of x.
@group(0) @binding(4) var<storage, read_write> spectrum: array<vec4<f32>>;
// What the surfaces draw: (height, d height / dx, d height / dz, foam), faded at the edge and under the hulls.
@group(0) @binding(5) var stir_out: texture_storage_2d<rgba16float, write>;

var<workgroup> wa: array<vec4<f32>, N>;

// The transform of wa in place (its input already bit-reversed): y[j] = Σ x[n] e^{sign 2πi jn/N}.
fn butterflies(t: u32, sign: f32) {
  for (var s = 0u; s < LOGN; s++) {
    let f = butterfly(t, s, sign);
    let a0 = wa[f.i0];
    let a1 = wa[f.i1];
    let ta = vec4<f32>(cmul(a1.xy, f.w), cmul(a1.zw, f.w));
    wa[f.i0] = a0 + ta;
    wa[f.i1] = a0 - ta;
    workgroupBarrier();
  }
}

// The state at grid point `at`, calm water off the grid.
fn load(at: vec2<i32>) -> vec4<f32> {
  if (any(at < vec2<i32>(0)) || any(at >= vec2<i32>(i32(N)))) { return vec4<f32>(0.0); }
  return textureLoad(state_in, at, 0);
}

// The point's xz in the frame.
fn frame_xz(i: vec2<i32>) -> vec2<f32> {
  return params.centre.xy + (vec2<f32>(i) - vec2<f32>(0.5 * f32(N - 1u))) * params.size.y;
}

// How much of the point at `p` a hull covers: its rectangle grown by `grow` metres, its corners rounded, its edge
// softened over `soft` metres.
fn hull_cover(p: vec2<f32>, c: Cut, grow: f32, soft: f32) -> f32 {
  let d = p - c.frame.xy;
  let a = c.frame.zw;
  let local = abs(vec2<f32>(dot(d, a), dot(d, vec2<f32>(-a.y, a.x))));
  let half = c.extra.xy + vec2<f32>(grow);
  let round_ = min(half.x, half.y) * 0.5;
  let q = local - half + vec2<f32>(round_);
  let out = length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - round_;
  return 1.0 - smoothstep(-soft, soft, out);
}

// The place of the point at `p` among a hull's cells, in cells from the first one's centre.
fn hull_cell(p: vec2<f32>, c: Cut) -> vec2<f32> {
  let d = p - c.frame.xy;
  let a = c.frame.zw;
  let local = vec2<f32>(dot(d, a), dot(d, vec2<f32>(-a.y, a.x)));
  return (local / (2.0 * c.extra.xy) + 0.5) * c.stir.xy - 0.5;
}

// What hull `k` of the presses bears on place `g` of its cells with, between their centres; nothing past them, so all of
// it together is what its cells hold.
fn hull_press(k: u32, g: vec2<f32>, count: vec2<f32>) -> vec2<f32> {
  let lo = floor(g);
  let f = g - lo;
  var sum = vec2<f32>(0.0);
  for (var n = 0u; n < 4u; n++) {
    let o = vec2<f32>(f32(n & 1u), f32(n >> 1u));
    let i = lo + o;
    if (any(i < vec2<f32>(0.0)) || any(i >= count)) { continue; }
    let w = mix(1.0 - f, f, o);
    sum += presses[k * PRESS_CELLS + u32(i.y * count.x + i.x)] * w.x * w.y;
  }
  return sum;
}

// How much of the point at `p` a stir covers: at least a cell's width, softened like a hull.
fn stir_cover(p: vec2<f32>, c: Cut) -> f32 {
  let soft = max(1.5 * params.size.y, 0.3 * min(c.extra.x, c.extra.y));
  if (c.stir.x > 1.5) { return hull_cover(p, c, 0.0, soft); }
  let r = length(p - c.frame.xy);
  if (c.stir.x < 0.5) { return 1.0 - smoothstep(-soft, soft, r - c.extra.x); }
  let half = 0.5 * c.stir.y;
  let edge = max(params.size.y, 0.5 * half);
  return 1.0 - smoothstep(-edge, edge, abs(r - c.extra.x + half) - half);
}

// The head the stirs bear on the point with, down: a pressure patch as a hull's draft is, but with the water still
// drawn under it. Added before the transform and taken off after it, so the water keeps its volume.
fn stir_head(i: vec2<i32>) -> f32 {
  var head = 0.0;
  let first = u32(params.stirs.x);
  for (var k = 0u; k < u32(params.stirs.y); k++) {
    let c = cuts[first + k];
    head -= c.press.y * stir_cover(frame_xz(i), c);
  }
  return clamp(head, -2.0, 2.0);
}

// 1 inside the square, falling to 0 over its last `params.foam.y` at each edge: the waves die there unseen.
fn inside(i: vec2<i32>) -> f32 {
  let q = vec2<f32>(i) / f32(N - 1u);
  let d = min(min(q.x, q.y), min(1.0 - q.x, 1.0 - q.y));
  return smoothstep(0.0, max(params.foam.y, 1e-3), d);
}

// Pressure and speed rasterized over the wet surface before the first step.
@group(0) @binding(6) var stress: texture_2d<f32>;
fn stress_at(i: vec2i) -> vec2f {
  if (any(i < vec2i(0)) || any(i >= vec2i(i32(N)))) { return vec2f(0.0); }
  return textureLoad(stress, i, 0).xy;
}

@compute @workgroup_size(8, 8)
fn press(@builtin(global_invocation_id) id: vec3<u32>) {
  if (id.x >= N || id.y >= N) { return; }
  let i = vec2<i32>(id.xy);
  let p = frame_xz(i);
  let cell = params.size.y;
  var dent = 0.0;
  var side_foam = 0.0;
  var impact = 0.0;
  let first = u32(params.shift.z);
  for (var k = 0u; k < u32(params.shift.w); k++) {
    let c = cuts[first + k];
    let g = hull_cell(p, c);
    let hull = u32(params.stirs.z) + k;
    let bears = hull_press(hull, g, c.stir.xy);
    dent += bears.x;
    impact = min(impact, bears.y);
    // Contact foam: a band some cell wide along the hull's sides, as it moves, where they are in the water.
    // Asked half way in to its keel: a hull's sides rise out of the water, its bottom does not.
    let last = c.stir.xy - 1.0;
    let in_ = select(vec2<f32>(0.0, 0.5), vec2<f32>(0.5, 0.0), c.extra.x < c.extra.y);
    let wet = hull_press(hull, mix(clamp(g, vec2<f32>(0.0), last), 0.5 * last, in_), c.stir.xy).x;
    let band = hull_cover(p, c, 1.5 * cell, cell) - hull_cover(p, c, 0.0, cell);
    side_foam = max(side_foam, max(band, 0.0) * smoothstep(0.5, 3.0, c.extra.w) * smoothstep(0.0, 0.01, wet));
  }
  dent = min(dent, params.stirs.w);
  var s = load(i + vec2<i32>(params.shift.xy));
  if (params.centre.w > 0.5) { s = vec4<f32>(-dent, 0.0, s.zw); }
  s.y += 0.25 * impact;
  s.z += 0.6 * smoothstep(0.5, 6.0, -impact);
  let stirring = u32(params.stirs.x);
  for (var k = 0u; k < u32(params.stirs.y); k++) {
    let c = cuts[stirring + k];
    // Driven along the water it piles up ahead and sinks behind, as much as it moves: the pressure's gradient.
    let along = length(c.press.xz);
    if (along > 0.0) {
      let step_ = c.press.xz / along * cell;
      s.y -= params.size.z * G * along * (stir_cover(p + step_, c) - stir_cover(p - step_, c)) / (2.0 * cell);
    }
    s.z += params.size.z * 8.0 * c.stir.z * stir_cover(p, c);
  }
  if (params.size.x > 0.0) {
    let wind = stress_at(i);
    // Difference the pressure so sustained downwash never pumps the mean
    // water level. Wind adds no hull dent: its crests stay visible.
    let near = stress_at(i + vec2i(1, 0)).x + stress_at(i - vec2i(1, 0)).x
             + stress_at(i + vec2i(0, 1)).x + stress_at(i - vec2i(0, 1)).x;
    s.y += params.size.x * (wind.x - 0.25 * near);
    s.z += params.size.x * 2.0 * smoothstep(3.0, 14.0, wind.y);
  }
  textureStore(state_out, i, vec4<f32>(s.xy, min(s.z + side_foam * params.foam.z, 1.0), dent));
}

// Rows: workgroup z transforms row z of (h + p, v) along x.
@compute @workgroup_size(HALF)
fn rows(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) t: u32) {
  let z = wg.x;
  for (var e = t; e < N; e += HALF) {
    let s = textureLoad(state_in, vec2<u32>(e, z), 0);
    wa[bitrev(e)] = vec4<f32>(s.x + s.w + stir_head(vec2<i32>(i32(e), i32(z))), 0.0, s.y, 0.0);
  }
  workgroupBarrier();
  butterflies(t, -1.0);
  for (var e = t; e < N; e += HALF) {
    spectrum[z * N + e] = wa[e];
  }
}

// Columns: workgroup x transforms column x along z, turns each mode over the step, and transforms it back.
@compute @workgroup_size(HALF)
fn columns(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) t: u32) {
  let x = wg.x;
  for (var e = t; e < N; e += HALF) {
    wa[bitrev(e)] = spectrum[e * N + x];
  }
  workgroupBarrier();
  butterflies(t, -1.0);
  let dk = 2.0 * PI / (f32(N) * params.size.y);
  let dt = params.size.z;
  var turned: array<vec4<f32>, 2>;
  for (var r = 0u; r < 2u; r++) {
    let e = t + r * HALF;
    let k = length(vec2<f32>(signed_index(x), signed_index(e))) * dk;
    let w = sqrt(G * k);
    let c = cos(w * dt);
    // sin(w dt) / w, dt for the mean.
    let sw = select(sin(w * dt) / max(w, 1e-6), dt, w < 1e-4);
    // The damping: the grid's own plus viscosity's k², which takes the cell-sized waves the hulls' edges make within a
    // few ticks and leaves the wake's.
    let keep = exp(-(params.size.w + 0.6 * k * k * params.size.y * params.size.y) * dt);
    let m = wa[e];
    let u = m.xy;
    let v = m.zw;
    turned[r] = vec4<f32>((u * c + v * sw) * keep, (v * c - u * (w * w * sw)) * keep);
  }
  workgroupBarrier();
  for (var r = 0u; r < 2u; r++) {
    let e = t + r * HALF;
    wa[bitrev(e)] = turned[r];
  }
  workgroupBarrier();
  butterflies(t, 1.0);
  for (var e = t; e < N; e += HALF) {
    spectrum[e * N + x] = wa[e];
  }
}

// How much of a neighbour's water falls to the point in a step, of the difference between them: none until the face they
// stand on is steeper than water holds. `rise` is the face's rise from one to the other, `across` across them. Both
// points read the same of the face between them, so what leaves one is what the other gains.
fn slides(rise: f32, across: f32) -> f32 {
  let slope = length(vec2<f32>(rise, across)) / params.size.y;
  return min(BREAK_RATE * params.size.z, BREAK_MOST) * max(1.0 - BREAK_SLOPE / max(slope, BREAK_SLOPE), 0.0);
}

// Back along x: workgroup z writes row z of the new state (the height less the dent, the velocity, the foam).
@compute @workgroup_size(HALF)
fn unrows(@builtin(workgroup_id) wg: vec3<u32>, @builtin(local_invocation_index) t: u32) {
  let z = wg.x;
  for (var e = t; e < N; e += HALF) {
    wa[bitrev(e)] = spectrum[z * N + e];
  }
  workgroupBarrier();
  butterflies(t, 1.0);
  let norm = 1.0 / f32(N * N);
  let cap = params.foam.w;
  for (var e = t; e < N; e += HALF) {
    let i = vec2<i32>(i32(e), i32(z));
    let s = load(i);
    let edge = inside(i);
    // Foam where a crest grows steep enough to break (slopes past some 0.3, a steepness ak that breaks in a group of
    // waves, towards Stokes' limit of 0.44; the step's start), spread to its neighbours a little and thinning: the
    // wake's arms stay waves, white only at the bow's cusps.
    let ea = load(i + vec2<i32>(1, 0));
    let we = load(i + vec2<i32>(-1, 0));
    let so = load(i + vec2<i32>(0, 1));
    let no = load(i + vec2<i32>(0, -1));
    // What stands too steep slides, a hull's own weight on it borne: its height and speed from point to point, so no
    // water is lost.
    let rise = vec4<f32>(ea.x + ea.w, we.x + we.w, so.x + so.w, no.x + no.w) - (s.x + s.w);
    let se = load(i + vec2<i32>(1, 1));
    let sw = load(i + vec2<i32>(-1, 1));
    let ne = load(i + vec2<i32>(1, -1));
    let nw = load(i + vec2<i32>(-1, -1));
    let corner = vec4<f32>(se.x + se.w, sw.x + sw.w, ne.x + ne.w, nw.x + nw.w) - (s.x + s.w);
    let down = rise.z - rise.w;
    let along = rise.x - rise.y;
    let falls = vec4<f32>(
      slides(rise.x, 0.25 * (down + corner.x - corner.z)), slides(rise.y, 0.25 * (down + corner.y - corner.w)),
      slides(rise.z, 0.25 * (along + corner.x - corner.y)), slides(rise.w, 0.25 * (along + corner.z - corner.w)),
    );
    let h = clamp(wa[e].x * norm - s.w - stir_head(i) + dot(falls, rise), -2.0 * cap, cap) * mix(0.96, 1.0, edge);
    let v = (wa[e].z * norm + dot(falls, vec4<f32>(ea.y, we.y, so.y, no.y) - s.y)) * mix(0.9, 1.0, edge);
    let slid = dot(falls, abs(rise)) / params.size.y;
    let slope = length(vec2<f32>(ea.x - we.x, so.x - no.x)) / (2.0 * params.size.y);
    let white = max(smoothstep(0.3, 0.5, slope) * step(0.0, s.x), smoothstep(0.0, 0.04, slid));
    let breaking = white * (1.0 - smoothstep(0.02, 0.2, s.w));
    let spread = (ea.z + we.z + so.z + no.z) * 0.25;
    let foam = clamp(mix(s.z, spread, 0.02) * params.centre.z + breaking * params.foam.x, 0.0, 1.0) * edge;
    textureStore(state_out, i, vec4<f32>(h, v, foam, s.w));
  }
}

@compute @workgroup_size(8, 8)
fn compose(@builtin(global_invocation_id) id: vec3<u32>) {
  if (id.x >= N || id.y >= N) { return; }
  let i = vec2<i32>(id.xy);
  let here = load(i);
  // Under a hull the water is the hull's: nothing drawn there (its dent is the pressure, not a hole).
  let open_ = 1.0 - smoothstep(0.02, 0.2, here.w);
  let fade = inside(i) * open_;
  let grad = vec2<f32>(load(i + vec2<i32>(1, 0)).x - load(i - vec2<i32>(1, 0)).x,
    load(i + vec2<i32>(0, 1)).x - load(i - vec2<i32>(0, 1)).x) / (2.0 * params.size.y);
  textureStore(stir_out, i, vec4<f32>(here.x * fade, grad * fade, here.z * inside(i)));
}

// Calm water: the state written by this group set to zero.
@compute @workgroup_size(8, 8)
fn calm(@builtin(global_invocation_id) id: vec3<u32>) {
  if (id.x >= N || id.y >= N) { return; }
  textureStore(state_out, vec2<i32>(id.xy), vec4<f32>(0.0));
}
