// The wave composer's side of the water's shaders (systems/water/waves/): a body's waves as its vertices move and as
// its pixels see them. They are two sources over one spectrum:
//
// - the sea's Gerstner waves (og_env::ocean, the very waves the tick floats bodies on), their phases at the frame's
//   origin now, each shoaled by the seabed under its rest point (og_env::ocean::Ocean::shoaling: tanh(k d), capped at
//   the breaking height) with the shore trains rolling in and their swash running up the beach;
// - the body's wave field: its spectrum's waves shorter than those (a sea's) or all of it (the lakes' and rivers'
//   inland field), Tessendorf's FFT in cascades whose tiles are incommensurate, each holding the displacement
//   (Dx, H, Dz), the slopes, their second moments (LEAN mapping, Olano and Baker 2010) and the displacement's
//   derivatives (the Jacobian), mipped whole (water_fft.wgsl).
//
// A vertex takes the Gerstner waves its spacing holds and the displacement of the first cascades (at most
// DETAIL_HEIGHT up or down: what the tick does not float bodies on). A pixel takes every wave's slope it holds and turns
// what it cannot hold into the covariance of the slopes under it: a Gerstner wave fades by the Gaussian of the phase
// it turns across the pixel (its mean's attenuation, so no step), its variance moving into the covariance; a cascade
// is read over the pixel's footprint (textureSampleGrad) with its moments; and the slopes no wave or cascade draws
// (Cox and Munk's total less what is drawn) are the facets' roughness. A river's field is carried along its flow by
// two phases of a flow map (Vlachos 2010) and stretched along it; a rapid adds its standing waves and boils.
//
// Reads only `water.waves`, `water_waves` (the field), `water_repeat` (a repeating linear sampler) and `shore_at`
// (the seabed, from the module that includes this), so the compute passes that need the waves include it too.

// og_env::ocean::DETAIL_HEIGHT: the most the field moves the drawn surface up or down (m).
const DETAIL_HEIGHT: f32 = 0.25;
const WAVE_G: f32 = 9.81;
// A river's flow map cycles every this many seconds (each of its two phases resets unseen, at its weight's zero).
const FLOW_PERIOD: f32 = 1.6;

// A body's block of the wave composer (waves/block.rs `WavesGpu`).
struct WavesBlock {
  // x: the sea's Gerstner waves (0 or 48), y: the field's cascades, z: how many of them displace the vertices, w: how
  // far the field is raised under the vertices (a lake's exposure; 1 for a sea).
  head: vec4<f32>,
  // x: the waves' clock (s, folded as the body's), y: the frame's step (s), z: a river's deepest (m), w: its fastest
  // current (m/s).
  clock: vec4<f32>,
  // x: the significant height of the body's waves (m), y: the standard deviation of the Jacobian of all its drawn
  // waves, z: the wind's speed (m/s), w: Cox and Munk's mean square slope at that wind.
  stats: vec4<f32>,
  // x: the mean square slope no wave or cascade draws (Cox and Munk's less theirs), y: its share along the wind,
  // zw: the wind's direction (unit, frame xz).
  tail: vec4<f32>,
  // The shore trains (og_env::shore::ShoreTrains): x their wavenumber (rad/m), y angular frequency (rad/s),
  // z amplitude (m; 0 none), w phase now ((φ - ω t) mod 2π).
  trains: vec4<f32>,
  // The clipmap: x its levels, y cells along a level's edge, z the horizon ring's radius (m; 0 without it), w 1 when
  // clip_grid holds this frame's displacement of its points.
  clip: vec4<f32>,
  // The rectangle its rest points are clamped to: xy its centre (frame xz), zw its half extents along its axes.
  rect: vec4<f32>,
  // xy: the rectangle's x axis (unit, frame xz), z: 1 when clamped to it.
  rect_axis: vec4<f32>,
  // Per level: its centre (frame xz) and its cell (m).
  levels: array<vec4<f32>, 12>,
  // Per cascade: x one over its tile (1/m), yz the frame origin's uv in it, w its texel (m).
  cascades: array<vec4<f32>, 4>,
  // Per cascade: x its band's middle wavenumber (rad/m), y the mean square slope it holds (both axes), zw unused.
  bands: array<vec4<f32>, 4>,
  // The Gerstner waves, two rows each: (k x, k z, amplitude, phase at the frame's origin now), (lean x, lean z,
  // angular frequency, unused).
  waves: array<vec4<f32>, 96>,
};

// The surface's displacement at rest point `rest` (frame xz) now and a frame earlier.
struct WaveVertex {
  d: vec3<f32>,
  d_prev: vec3<f32>,
};

// The pixel's mean slope (dh/dx, dh/dz over the frame's xz), the covariance of the slopes it does not hold
// (xx, zz, xz), the surface's Jacobian there and its height over the rest level.
struct WaveSurface {
  slope: vec2<f32>,
  cov: vec3<f32>,
  jacobian: f32,
  height: f32,
};

// ---- The seabed ------------------------------------------------------------------------------------------------------

// What the seabed under a rest point does to the sea there (og_env::ocean::Ocean::shoaling): how deep it is, how far
// inside the seabed's grid (the rest fades to the open sea), the cap at the breaking height, the trains' amplitude,
// lean, direction and phase there, and their swash's run-up there (m; times swash_level).
struct Shoal {
  depth: f32,
  inside: f32,
  cap: f32,
  amp: f32,
  lean: f32,
  inshore: vec2<f32>,
  phase: f32,
  run_up: f32,
};

const OPEN_SEA: Shoal = Shoal(0.0, 0.0, 1.0, 0.0, 0.0, vec2<f32>(0.0), 0.0, 0.0);

// tanh(x) for x >= 0 that holds for any x: Metal's fast-math tanh overflows to NaN past x of some 40.
fn wave_tanh(x: f32) -> f32 {
  return tanh(min(x, 15.0));
}

// How much of a wave of wavenumber k the seabed leaves (tanh(k d) inside the grid, capped with the rest).
fn shoal_keep(k: f32, sh: Shoal) -> f32 {
  return (1.0 + (wave_tanh(k * sh.depth) - 1.0) * sh.inside) * sh.cap;
}

fn wave_row(i: u32) -> vec4<f32> { return water.waves.waves[2u * i]; }
fn wave_lean(i: u32) -> vec4<f32> { return water.waves.waves[2u * i + 1u]; }

// The swash's level over its run-up at the trains' `phase` at the waterline (og_env::shore::ShoreTrains::swash): from
// a fifth under the rest level up to the run-up in the third of a period after the bore arrives, back in the rest.
fn swash_level(phase: f32) -> f32 {
  let age = fract((0.5 * PI - phase) / (2.0 * PI));
  let up = age < 0.35;
  let x = select((age - 0.35) / 0.65, age / 0.35, up);
  let e = x * x * x * (x * (6.0 * x - 15.0) + 10.0);
  return select(1.0 - 1.2 * e, -0.2 + 1.2 * e, up);
}

fn shoaling(p: vec2<f32>) -> Shoal {
  let sp = shore_at(p);
  if (!sp.on) { return OPEN_SEA; }
  var o = OPEN_SEA;
  o.depth = max(sp.depth, 0.0);
  o.inside = sp.inside;
  let glen = length(sp.gradient);
  let coherence = smoothstep(0.5, 0.9, glen);
  let n = u32(water.waves.head.x);
  var v = 0.0;
  for (var i = 0u; i < n; i++) {
    let a = wave_row(i);
    let f = shoal_keep(length(a.xy), o);
    v += (a.z * f) * (a.z * f) * 0.5;
  }
  let t = water.waves.trains;
  let half = PI / max(t.x, 1e-6);
  let a_s = t.z * (1.0 - smoothstep(0.5 * half, half, o.depth)) * coherence * o.inside;
  v += a_s * a_s * 0.5;
  let hs = 4.0 * sqrt(v);
  let limit = 0.78 * o.depth;
  if (hs > limit) { o.cap = 1.0 + (limit / hs - 1.0) * o.inside; }
  var steep = 0.0;
  for (var i = 0u; i < n; i++) {
    let a = wave_row(i);
    steep += dot(a.xy, wave_lean(i).xy) * shoal_keep(length(a.xy), o);
  }
  o.amp = a_s * o.cap;
  o.phase = t.w - t.x * sp.distance;
  if (o.amp > 0.0) {
    let q = min(0.9 * (1.0 - smoothstep(0.1 * half, half, o.depth)), max(0.95 - steep, 0.0));
    o.lean = min(q / t.x, 3.0 * o.amp);
    o.inshore = select(vec2<f32>(0.0), -sp.gradient / glen, glen > 1e-6);
  }
  // The swash (ShoreTrains::run_up): Hunt's R = ξ H over the mean slope from the waterline, fading seaward over the
  // inner surf zone.
  let height = 2.0 * t.z * coherence * o.inside;
  if (height > 0.0) {
    let slope = clamp(abs(sp.depth) / max(abs(sp.distance), 0.5), 0.01, 1.0);
    let length0 = 2.0 * PI / max(t.x, 1e-6);
    let xi = min(slope / sqrt(height / length0), 2.3);
    o.run_up = xi * height * (1.0 - smoothstep(0.0, height, sp.depth));
  }
  return o;
}

// ---- The vertices ----------------------------------------------------------------------------------------------------

// How much of a wave of wavenumber k vertices `cell` metres apart hold: all of one eight cells long, none under four.
fn vertex_keep(k: f32, cell: f32) -> f32 {
  return 1.0 - smoothstep(0.785, 1.571, k * cell);
}

// The field's cascade c's uv at rest point p (frame xz).
fn cascade_uv(c: u32, p: vec2<f32>) -> vec2<f32> {
  let t = water.waves.cascades[c];
  return p * t.x + t.yz;
}

// The field's displacement under vertices `cell` metres apart at rest point p: its first cascades', each read at the
// mip whose texel is the spacing, shoaled, raised by the body's exposure, at most DETAIL_HEIGHT long (a soft limit).
fn field_displacement(p: vec2<f32>, cell: f32, sh: Shoal) -> vec3<f32> {
  var d = vec3<f32>(0.0);
  let n = u32(water.waves.head.z);
  for (var c = 0u; c < n; c++) {
    let lod = max(log2(cell / water.waves.cascades[c].w), 0.0);
    let a = textureSampleLevel(water_waves, water_repeat, cascade_uv(c, p), 3u * c, lod);
    d += a.xyz * shoal_keep(water.waves.bands[c].x, sh);
  }
  d *= water.waves.head.w;
  let m = length(d);
  if (m > 1e-6) { d *= DETAIL_HEIGHT * tanh(min(m / DETAIL_HEIGHT, 15.0)) / m; }
  return d;
}

// The surface's displacement at rest point `rest` (frame xz) under vertices `cell` metres apart, now and a frame
// earlier: the Gerstner waves the spacing holds (each at its phase a step back too: the phase grows by ω a second
// back in time), the trains and their swash, and the field's displacement (whose own motion over a frame is left out).
fn wave_vertex(rest: vec2<f32>, cell: f32) -> WaveVertex {
  let sh = shoaling(rest);
  let dt = water.waves.clock.y;
  var d = vec3<f32>(0.0);
  var dp = vec3<f32>(0.0);
  let n = u32(water.waves.head.x);
  for (var i = 0u; i < n; i++) {
    let a = wave_row(i);
    let b = wave_lean(i);
    let k = length(a.xy);
    let keep = vertex_keep(k, cell) * shoal_keep(k, sh);
    if (keep > 0.0) {
      let th = dot(a.xy, rest) + a.w;
      let tp = th + b.z * dt;
      d += vec3<f32>(b.x * cos(th), a.z * sin(th), b.y * cos(th)) * keep;
      dp += vec3<f32>(b.x * cos(tp), a.z * sin(tp), b.y * cos(tp)) * keep;
    }
  }
  let t = water.waves.trains;
  if (sh.amp > 0.0) {
    let keep = vertex_keep(t.x, cell);
    let lean = sh.inshore * sh.lean;
    let tp = sh.phase + t.y * dt;
    d += vec3<f32>(lean.x * cos(sh.phase), sh.amp * sin(sh.phase), lean.y * cos(sh.phase)) * keep;
    dp += vec3<f32>(lean.x * cos(tp), sh.amp * sin(tp), lean.y * cos(tp)) * keep;
  }
  if (sh.run_up > 0.0) {
    d.y += sh.run_up * swash_level(t.w);
    dp.y += sh.run_up * swash_level(t.w + t.y * dt);
  }
  let f = field_displacement(rest, cell, sh);
  return WaveVertex(d + f, dp + f);
}

// ---- The clipmap -----------------------------------------------------------------------------------------------------

// The clipmap's rest point of level `level`'s grid point `g` cells from its centre (waves/clipmap.rs): clamped to the
// body's rectangle when it has one, so the cells past it fold onto its edge.
fn clip_rest(level: u32, g: vec2<f32>) -> vec2<f32> {
  let lv = water.waves.levels[level];
  let p = lv.xy + g * lv.z;
  if (water.waves.rect_axis.z < 0.5) { return p; }
  let ax = water.waves.rect_axis.xy;
  let az = vec2<f32>(-ax.y, ax.x);
  let q = p - water.waves.rect.xy;
  let local = clamp(vec2<f32>(dot(q, ax), dot(q, az)), -water.waves.rect.zw, water.waves.rect.zw);
  return water.waves.rect.xy + ax * local.x + az * local.y;
}

// The displacement of level `level`'s grid point `g` cells from its centre, now and a frame earlier: towards the
// level's outer edge it morphs onto the next level's lattice (its odd points take the mean of their even neighbours,
// along the edge or the cells' diagonal, and every point reads the waves at a spacing growing from its own cell to
// twice it), so its edge is the next level's, point for point.
fn clip_point(level: u32, g: vec2<f32>) -> WaveVertex {
  let c = water.waves.levels[level].z;
  let half = water.waves.clip.y * 0.5;
  let m = smoothstep(0.7, 0.95, max(abs(g.x), abs(g.y)) / half);
  let spacing = c * (1.0 + m);
  var w = wave_vertex(clip_rest(level, g), spacing);
  let odd = vec2<bool>(abs(g.x) % 2.0 > 0.5, abs(g.y) % 2.0 > 0.5);
  if (m > 0.0 && (odd.x || odd.y)) {
    let e = vec2<f32>(select(0.0, 1.0, odd.x), select(0.0, 1.0, odd.y));
    let lo = wave_vertex(clip_rest(level, g - e), spacing);
    let hi = wave_vertex(clip_rest(level, g + e), spacing);
    w.d = mix(w.d, 0.5 * (lo.d + hi.d), m);
    w.d_prev = mix(w.d_prev, 0.5 * (lo.d_prev + hi.d_prev), m);
  }
  return w;
}

// ---- The pixels ------------------------------------------------------------------------------------------------------

// How much of a wave of vector k a pixel that moves gx and gy metres over the surface across and down the screen
// holds: the attenuation of its mean over the pixel, the Gaussian of the phase it turns across it (exp(-s^2 / 2), s^2 a
// quarter of the phase's squared change over a pixel), so the filter is the pixel's own shape and has no step.
fn pixel_keep(k: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> f32 {
  let a = dot(k, gx);
  let b = dot(k, gy);
  return exp(-0.125 * (a * a + b * b));
}

// The covariance (xx, zz, xz) of slopes of variance `v` along unit direction `d`.
fn along(d: vec2<f32>, v: f32) -> vec3<f32> {
  return vec3<f32>(d.x * d.x, d.y * d.y, d.x * d.y) * v;
}

// What the pixels gather of the waves: the slope, its unresolved covariance, the displacement's derivatives (xx, zz,
// xz) and the height.
struct WaveSum {
  s: vec2<f32>,
  cov: vec3<f32>,
  j: vec3<f32>,
  h: f32,
};

// The sea's Gerstner waves and the trains at rest point p, each faded by what the pixel (gx, gy) holds of it, its
// faded variance moved into the covariance.
fn gerstner_surface(p: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, sh: Shoal) -> WaveSum {
  var o = WaveSum(vec2<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
  let n = u32(water.waves.head.x);
  for (var i = 0u; i < n; i++) {
    let a = wave_row(i);
    let b = wave_lean(i);
    let k = length(a.xy);
    let f = shoal_keep(k, sh);
    let keep = pixel_keep(a.xy, gx, gy) * f;
    // (A wave the pixel cannot hold is its slopes' spread alone: its sine and cosine are not needed.)
    if (keep > 1e-3) {
      let th = dot(a.xy, p) + a.w;
      let sn = sin(th) * keep;
      o.s += a.xy * (a.z * cos(th) * keep);
      o.j -= vec3<f32>(b.x * a.x, b.y * a.y, b.x * a.y) * sn;
      o.h += a.z * sn;
    }
    let ka = k * a.z;
    o.cov += along(a.xy / max(k, 1e-6), ka * ka * 0.5 * max(f * f - keep * keep, 0.0));
  }
  if (sh.amp > 0.0) {
    // The shore trains: crests along the distance's lines, travelling inshore (their wave vector k · inshore).
    let k = water.waves.trains.x;
    let kv = sh.inshore * k;
    let keep = pixel_keep(kv, gx, gy);
    let sn = sin(sh.phase) * keep;
    o.s += kv * (sh.amp * cos(sh.phase) * keep);
    o.j -= vec3<f32>(sh.inshore.x * kv.x, sh.inshore.y * kv.y, sh.inshore.x * kv.y) * (sh.lean * sn);
    o.h += sh.amp * sn;
    let ka = k * sh.amp;
    o.cov += along(sh.inshore, ka * ka * 0.5 * (1.0 - keep * keep));
  }
  o.h += sh.run_up * swash_level(water.waves.trains.w);
  return o;
}

// The field's cascades at point q of their (stretched) plane, read over the pixel's footprint (qx, qy) with their
// moments; times `w` (their weight: a flow map's phase, the body's exposure).
fn field_surface(q: vec2<f32>, qx: vec2<f32>, qy: vec2<f32>, w: f32, sh: Shoal) -> WaveSum {
  var o = WaveSum(vec2<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
  let n = u32(water.waves.head.y);
  for (var c = 0u; c < n; c++) {
    let uv = cascade_uv(c, q);
    let r = water.waves.cascades[c].x;
    let f = shoal_keep(water.waves.bands[c].x, sh) * w;
    let da = textureSampleGrad(water_waves, water_repeat, uv, 3u * c, qx * r, qy * r);
    let db = textureSampleGrad(water_waves, water_repeat, uv, 3u * c + 1u, qx * r, qy * r);
    let dm = textureSampleGrad(water_waves, water_repeat, uv, 3u * c + 2u, qx * r, qy * r);
    o.s += db.xy * f;
    o.j += vec3<f32>(da.w, db.z, db.w) * f;
    o.h += da.y * f;
    o.cov += vec3<f32>(max(dm.x - db.x * db.x, 0.0), max(dm.y - db.y * db.y, 0.0), dm.z - db.x * db.y) * (f * f);
  }
  return o;
}

fn wave_add(a: WaveSum, b: WaveSum) -> WaveSum {
  return WaveSum(a.s + b.s, a.cov + b.cov, a.j + b.j, a.h + b.h);
}

// The field carried along a river's `flow` (m/s, frame xz) at p: two phases of the flow map a half period apart, each
// the field moved downstream by the flow over its age and stretched along it by 1 + speed / 2, crossfaded so each
// resets at its weight's zero (Vlachos 2010); the slope variance the crossfade averages away is kept as roughness.
// Then a rapid's own surface (a Froude number over 0.6): the standing waves a current holds in place, a crest every
// 2π v² / g along it, and the boils that well up and drift with it.
fn river_surface(p: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, flow: vec2<f32>, amp: f32) -> WaveSum {
  let speed = length(flow);
  let u = flow / speed;
  let v = vec2<f32>(-u.y, u.x);
  let squeeze = 1.0 / (1.0 + 0.5 * speed);
  // Into the stretched plane: along the flow by `squeeze`, across it as is (a symmetric map).
  let toq = mat2x2<f32>(u * squeeze, v) * transpose(mat2x2<f32>(u, v));
  let phase = fract(water.waves.clock.x / FLOW_PERIOD);
  let phases = vec2<f32>(phase, fract(phase + 0.5));
  let weights = vec2<f32>(1.0 - abs(2.0 * phase - 1.0), abs(2.0 * phase - 1.0));
  var o = WaveSum(vec2<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), 0.0);
  for (var i = 0u; i < 2u; i++) {
    let q = toq * (p - flow * (phases[i] * FLOW_PERIOD));
    o = wave_add(o, field_surface(q, toq * gx, toq * gy, weights[i] * amp, OPEN_SEA));
  }
  // Back to the frame: the slopes and their covariance by the map's transpose (itself).
  o.s = toq * o.s;
  let cm = mat2x2<f32>(o.cov.x, o.cov.z, o.cov.z, o.cov.y);
  let cf = toq * cm * toq;
  var lost = 0.0;
  for (var c = 0u; c < u32(water.waves.head.y); c++) { lost += water.waves.bands[c].y; }
  lost *= (1.0 - dot(weights, weights)) * amp * amp * 0.5;
  o.cov = vec3<f32>(cf[0][0] + lost, cf[1][1] + lost, cf[0][1]);
  let depth = water.waves.clock.z;
  if (depth > 0.0 && speed > 0.05) {
    // The local depth goes with the local current across the channel (og_env::river's bank profile shapes both).
    let froude = sqrt(speed * max(water.waves.clock.w, speed) / (WAVE_G * depth));
    let rapid = smoothstep(0.6, 1.0, froude);
    if (rapid > 0.0) {
      let ks = WAVE_G / (speed * speed);
      let crest = 0.5 + 0.5 * grad_noise2(vec2<f32>(dot(p, u) * 0.05, dot(p, v) * 0.4), 17u);
      let keep = pixel_keep(u * ks, gx, gy);
      let steep = 0.12 * rapid * crest;
      o.s += u * (steep * cos(ks * dot(p, u)) * keep);
      o.cov += along(u, steep * steep * 0.5 * (1.0 - keep * keep));
      let boil = grad_noise2_deriv((p - flow * water.waves.clock.x) * 0.5, 23u);
      o.s += boil.yz * (0.5 * 0.15 * rapid);
      o.cov += vec3<f32>(0.01, 0.01, 0.0) * rapid;
    }
  }
  return o;
}

// The pixel's waves at rest point `rest` (frame xz): `gx`, `gy` how far the rest point moves a pixel across and down
// the screen, `flow` a river's current (m/s, frame xz; 0 elsewhere), `amp` how far the inland field is raised there
// (a sea's is 1). The slope is the displaced surface's (each axis's over its stretch: the inverse Jacobian), its
// covariance what the pixel does not hold, with the Cox–Munk tail no wave draws, along the wind.
fn wave_surface(rest: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, flow: vec2<f32>, amp: f32) -> WaveSurface {
  let sh = shoaling(rest);
  var w = gerstner_surface(rest, gx, gy, sh);
  if (dot(flow, flow) > 1e-6) {
    w = wave_add(w, river_surface(rest, gx, gy, flow, amp));
  } else {
    w = wave_add(w, field_surface(rest, gx, gy, amp, sh));
  }
  let tail = water.waves.tail;
  let wind = tail.zw;
  let cross = vec2<f32>(-wind.y, wind.x);
  w.cov += along(wind, tail.x * tail.y * amp * amp) + along(cross, tail.x * (1.0 - tail.y) * amp * amp);
  // The displaced surface's slope: adj(I + J) s / det(I + J).
  let jxx = 1.0 + w.j.x;
  let jzz = 1.0 + w.j.y;
  let det = jxx * jzz - w.j.z * w.j.z;
  let slope = vec2<f32>(w.s.x * jzz - w.s.y * w.j.z, w.s.y * jxx - w.s.x * w.j.z) / max(det, 0.15);
  return WaveSurface(slope, w.cov, det, w.h);
}
