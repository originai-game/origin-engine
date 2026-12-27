// The wave composer's side of the water's shaders (systems/water/waves/): a body's waves as its vertices move and as
// its pixels see them. They are two sources over one spectrum:
//
// - the sea's Gerstner waves (og_env::ocean, the very waves the tick floats bodies on), their phases at the frame's
//   origin now, each shoaled by the seabed under its rest point (og_env::ocean::Ocean::shoaling: tanh(k d), capped at
//   the breaking height) with the shore trains rolling in (growing, pitching forward and breaking) and their swash
//   running up the beach;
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
// (the seabed, from the module that includes this), after water_swash.wgsl, so the compute passes that need the waves
// include it too.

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
  // x: the waves' clock (s, folded as the body's), y: the frame's step (s), z: a river's deepest (m).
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
  // xy: the seabed's first sample (frame xz), where the trains' crests wander from (train_wander); zw unused.
  shore: vec4<f32>,
  // The clipmap: x its levels, y cells along a level's edge, z how far from the eye a sea drawn to the horizon
  // is drawn (m, inside the far plane: water_surface.wgsl `sea_in_reach`; 0 for any other body), w 1 when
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
  // Per cascade: x its middle wavenumber (rad/m), y its mean square slope (the foam drifts by it). First two rows' yzw on a river: a ripple's k
  // (rad/m) and how far its phase has run.
  bands: array<vec4<f32>, 4>,
  // The Gerstner waves, two rows each: (k x, k z, amplitude, phase at the frame's origin now), (lean x, lean z,
  // angular frequency, unused).
  waves: array<vec4<f32>, 96>,
  // What a seabed leaves of all those waves together, by its depth (waves/block.rs `shoal_rows`, shoal_sums).
  shoal: array<vec4<f32>, 64>,
};

// The surface's displacement at rest point `rest` (frame xz) now and a frame earlier.
struct WaveVertex {
  d: vec3<f32>,
  d_prev: vec3<f32>,
};

// The crest of the sea's waves about a point, as far as its pixel holds them: its height over the rest level, its slope
// and how that bends (xx, zz, xz; 1/m): a paraboloid.
struct Crest { height: f32, slope: vec2<f32>, bend: vec3<f32> };

// The pixel's mean slope (dh/dx, dh/dz over the frame's xz), the covariance of the slopes it does not hold
// (xx, zz, xz), the surface's Jacobian there, its height over the rest level, and the white water the shore trains'
// breaking throws there now (shore_surf; 0 off a seabed), and the crest of the sea's waves there (water_optics.wgsl).
struct WaveSurface {
  slope: vec2<f32>,
  cov: vec3<f32>,
  jacobian: f32,
  height: f32,
  surf: f32,
  crest: Crest,
};

// ---- The seabed ------------------------------------------------------------------------------------------------------

// What the seabed under a rest point does to the sea there (og_env::ocean::Ocean::shoaling): how deep it is (at least
// 0) and the bed's own depth under the rest level (m; negative on land), how far
// inside the seabed's grid (the rest fades to the open sea), the cap at the breaking height, the trains' amplitude,
// their sweep along their travel (lean cos θ + skew sin θ: the orbit's and the crest's forward pitch), direction and
// phase there, how hard they break there (0..1), their swash's run-up there (m; times swash_level) and the phase their
// crests wander ahead by there (og_env::shore::ShoreTrains::wander).
struct Shoal {
  depth: f32,
  bed: f32,
  inside: f32,
  cap: f32,
  amp: f32,
  lean: f32,
  skew: f32,
  inshore: vec2<f32>,
  phase: f32,
  breaking: f32,
  run_up: f32,
  wander: f32,
};

const OPEN_SEA: Shoal = Shoal(0.0, 1e4, 0.0, 1.0, 0.0, 0.0, 0.0, vec2<f32>(0.0), 0.0, 0.0, 0.0, 0.0);

// og_env::shore::BREAKING: the breaking height over the depth (McCowan 1894).
const SHORE_BREAKING: f32 = 0.78;

// The seabed under a point (og_env::shore::Shore::sample): its depth under the rest level (m), the distance to the
// waterline (m, negative on land) and that distance's gradient; `on` false without a seabed or off it; how far inside
// its grid (0 at its edge, 1 from 8 texels in: the rest fades to the open sea); the slope of the beach there and how
// far (m) the trains may sweep the water at most.
struct ShoreSample {
  depth: f32,
  distance: f32,
  gradient: vec2<f32>,
  on: bool,
  inside: f32,
  slope: f32,
  reach: f32,
};

const NO_SHORE: ShoreSample = ShoreSample(1e4, 1e4, vec2<f32>(0.0), false, 0.0, 0.0, 0.0);

// The gradient a seabed's texel holds as one number (water/shore.rs pack_gradient).
fn shore_gradient(z: f32) -> vec2<f32> {
  let y = floor(z / 4096.0);
  return vec2<f32>(z - 4096.0 * y, y) / 2047.0 - 1.0;
}

// The beach's slope and the trains' reach a seabed's texel holds as one number (water/shore.rs pack_beach).
fn shore_beach_of(w: f32) -> vec2<f32> {
  let y = floor(w / 4096.0);
  return vec2<f32>(w - 4096.0 * y, 16.0 * y) / 4095.0;
}

// The seabed at sample `g` of a grid of `size`, from the four texels round it (water/shore.rs shore_texture), `f` of the
// way from `a` to `b` along x and to `c` and `d` along z.
fn shore_between(g: vec2<f32>, size: vec2<f32>, a: vec4<f32>, b: vec4<f32>, c: vec4<f32>, d: vec4<f32>, f: vec2<f32>) -> ShoreSample {
  let v = mix(mix(a.xy, b.xy, f.x), mix(c.xy, d.xy, f.x), f.y);
  let beach = mix(mix(shore_beach_of(a.w), shore_beach_of(b.w), f.x), mix(shore_beach_of(c.w), shore_beach_of(d.w), f.x), f.y);
  let toward = mix(mix(shore_gradient(a.z), shore_gradient(b.z), f.x), mix(shore_gradient(c.z), shore_gradient(d.z), f.x), f.y);
  let edge = min(min(g.x, g.y), min(size.x - 1.0 - g.x, size.y - 1.0 - g.y));
  return ShoreSample(v.x, v.y, toward, true, smoothstep(0.0, 8.0, edge), beach.x, beach.y);
}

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

// The swash's run-up over the beach at `sp`, fading seaward over the inner surf zone: as deep as the beach is there,
// whatever rocks and hollows lie on it, so the water passes them at one level.
fn run_up(sp: ShoreSample, h0: f32) -> f32 {
  if (h0 <= 0.0) { return 0.0; }
  return swash_run_up(sp.slope, h0, water.waves.trains.x) * (1.0 - smoothstep(0.0, h0, sp.slope * sp.distance));
}

fn swash_at(p: vec2<f32>, phase: f32) -> f32 {
  let sp = shore_at(p);
  if (!sp.on) { return 0.0; }
  let wg = train_wander(p - water.waves.shore.xy);
  let coherence = smoothstep(0.5, 0.9, length(sp.gradient));
  return run_up(sp, 2.0 * water.waves.trains.z * wg.y * coherence * sp.inside) * swash_level(phase + wg.x);
}

// The variance of the sea's Gerstner waves over a seabed `depth` deep, `inside` its grid, and their steepness (each before
// the cap): the sums over the waves of (a f)^2 / 2 and of k lean f, f what the seabed leaves of a wave (shoal_keep).
fn shoal_sums(depth: f32, inside: f32) -> vec2<f32> {
  let i = min(u32(log2(1.0 + 4.0 * depth) * (63.0 / 11.0)), 62u);
  let a = water.waves.shoal[i];
  let b = water.waves.shoal[i + 1u];
  let s = mix(a, b, saturate((depth - a.w) / max(b.w - a.w, 1e-3)));
  let open = water.waves.shoal[63];
  let past = 1.0 - inside;
  return vec2<f32>(past * past * open.x + 2.0 * past * inside * s.x + inside * inside * s.y * s.y,
    past * open.z + inside * s.z);
}

fn shoaling(p: vec2<f32>) -> Shoal {
  let sp = shore_at(p);
  if (!sp.on) { return OPEN_SEA; }
  var o = OPEN_SEA;
  o.depth = max(sp.depth, 0.0);
  o.bed = sp.depth;
  o.inside = sp.inside;
  let glen = length(sp.gradient);
  let coherence = smoothstep(0.5, 0.9, glen);
  let sums = shoal_sums(o.depth, o.inside);
  let t = water.waves.trains;
  let half = PI / max(t.x, 1e-6);
  let wg = train_wander(p - water.waves.shore.xy);
  o.wander = wg.x;
  // Risen in the shallows, grown by Green's law (ShoreTrains::rise, growth), swelling in their groups.
  let start = 0.5 * half;
  let growth = sqrt(sqrt(start / clamp(o.depth, start / 39.0625, start)));
  let a_s = t.z * (1.0 - smoothstep(0.5 * half, half, o.depth)) * growth * wg.y * coherence * o.inside;
  let height = sqrt(16.0 * sums.x + 4.0 * a_s * a_s);
  let limit = SHORE_BREAKING * o.depth;
  if (height > limit) { o.cap = 1.0 + (limit / height - 1.0) * o.inside; }
  let steep = sums.y * o.cap;
  o.amp = a_s * o.cap;
  o.phase = t.w + o.wander - t.x * sp.distance;
  if (o.amp > 0.0) {
    // The sweep: the shallow water's orbit, pitched forward, stretched towards the steepness the open sea leaves as
    // the trains near breaking (ShoreTrains::steepness, pitch, standing), its speed within 1.5 √(g d), and the whole within the
    // shore's reach.
    let q = min(0.9 * (1.0 - smoothstep(0.1 * half, half, o.depth)), max(0.95 - steep, 0.0));
    let orbit = o.amp / max(wave_tanh(t.x * o.depth), 0.05);
    let pitch = 1.2 * (1.0 - smoothstep(0.1 * half, 0.5 * half, o.depth));
    let own = orbit * sqrt(1.0 + pitch * pitch);
    let standing = 1.0 - smoothstep(0.05 * half, 0.3 * half, o.depth);
    let fastest = 1.5 * sqrt(WAVE_G * max(o.depth, 1e-4)) / max(t.y, 1e-6);
    let scale = min(min(min(own + (q / t.x - own) * standing, q / t.x), fastest), sp.reach) / max(own, 1e-6);
    o.lean = orbit * scale;
    o.skew = orbit * pitch * scale;
    o.inshore = select(vec2<f32>(0.0), -sp.gradient / glen, glen > 1e-6);
    o.breaking = smoothstep(0.9, 1.0, height / max(limit, 1e-6)) * o.inside;
  }
  o.run_up = run_up(sp, 2.0 * t.z * wg.y * coherence * o.inside);
  return o;
}

// The cover a breaking crest's roller lays at its whitest: like all white water, its bubbles rise and burst as fast as
// they come, so the water shows between its clumps.
const SHORE_SURF_COVER: f32 = 0.6;

// How much white water the trains' breaking throws at a point of the seabed `sh` now (0..SHORE_SURF_COVER): a line
// along each breaking crest, from just behind its top down its pitched front face (the spilling roller), rolling
// inshore with it.
fn shore_surf(sh: Shoal) -> f32 {
  if (sh.breaking <= 0.0 || sh.depth <= 0.0) { return 0.0; }
  // The phase past the crest (π/2), wrapped to (-π, π]: the front face is ahead of it.
  let x = sh.phase - 0.5 * PI - 2.0 * PI * floor((sh.phase - 0.5 * PI + PI) / (2.0 * PI));
  return SHORE_SURF_COVER * sh.breaking * smoothstep(-0.25, 0.05, x) * (1.0 - smoothstep(0.3, 0.8, x));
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
    let tp = sh.phase + t.y * dt;
    let sweep = sh.inshore * (sh.lean * cos(sh.phase) + sh.skew * sin(sh.phase));
    let sweep_p = sh.inshore * (sh.lean * cos(tp) + sh.skew * sin(tp));
    d += vec3<f32>(sweep.x, sh.amp * sin(sh.phase), sweep.y) * keep;
    dp += vec3<f32>(sweep_p.x, sh.amp * sin(tp), sweep_p.y) * keep;
  }
  let f = field_displacement(rest, cell, sh);
  // Run-up stays on the beach as particles recede (Ocean::surface_near).
  if (t.z > 0.0) {
    d.y += swash_at(rest + d.xz + f.xz, t.w);
    dp.y += swash_at(rest + dp.xz + f.xz, t.w + t.y * dt);
  }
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
// xz), the height and how the slope bends (xx, zz, xz; the sea's Gerstner waves and trains alone).
struct WaveSum {
  s: vec2<f32>,
  cov: vec3<f32>,
  j: vec3<f32>,
  h: f32,
  bend: vec3<f32>,
};

// The sea's Gerstner waves and the trains at rest point p, each faded by what the pixel (gx, gy) holds of it, its
// faded variance moved into the covariance.
fn gerstner_surface(p: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, sh: Shoal) -> WaveSum {
  var o = WaveSum(vec2<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), 0.0, vec3<f32>(0.0));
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
      o.bend -= vec3<f32>(a.x * a.x, a.y * a.y, a.x * a.y) * (a.z * sn);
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
    let cs = cos(sh.phase) * keep;
    o.s += kv * (sh.amp * cs);
    // The sweep's divergence along the travel: d/dx of lean cos θ + skew sin θ.
    o.j += vec3<f32>(sh.inshore.x * kv.x, sh.inshore.y * kv.y, sh.inshore.x * kv.y) * (sh.skew * cs - sh.lean * sn);
    o.h += sh.amp * sn;
    o.bend -= vec3<f32>(kv.x * kv.x, kv.y * kv.y, kv.x * kv.y) * (sh.amp * sn);
    let ka = k * sh.amp;
    o.cov += along(sh.inshore, ka * ka * 0.5 * (1.0 - keep * keep));
  }
  // A film lying on the beach is not a crest for transmission lighting.
  return o;
}

// The field's cascades at point q of their (stretched) plane, read over the pixel's footprint (qx, qy) with their
// moments; times `w` (their weight: a flow map's phase, the body's exposure).
fn field_surface(q: vec2<f32>, qx: vec2<f32>, qy: vec2<f32>, w: f32, sh: Shoal) -> WaveSum {
  var o = WaveSum(vec2<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), 0.0, vec3<f32>(0.0));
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
  return WaveSum(a.s + b.s, a.cov + b.cov, a.j + b.j, a.h + b.h, a.bend + b.bend);
}

// How far apart the packets of a current's two ripple bands stand (m), some two crests of each, and
// how many there are to the render origin's 8192 m grid (og-runtime's RENDER_GRID): numbered over it,
// a packet is the same one when the origin moves.
const RIPPLE_PACKET = vec2f(0.25, 0.125);
const RIPPLE_PACKETS = vec2i(32768, 65536);

// The field carried along a river's `flow` (m/s, frame xz) at p: two phases of the flow map a half period apart, each
// the field moved downstream by the flow over its age, crossfaded so each
// resets at its weight's zero (Vlachos 2010); the slope variance the crossfade averages away is kept as roughness.
// Then a rapid's own surface (a Froude number over 0.6): the standing waves a current holds in place, a crest every
// 2π v² / g along it, and the boils that well up and drift with it.
fn river_surface(p: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, river: vec4<f32>, df: mat2x2<f32>, amp: f32) -> WaveSum {
  let flow = river.xy;
  let speed = length(flow);
  let u = flow / speed;
  let v = vec2<f32>(-u.y, u.x);
  let squeeze = 1.0 / (1.0 + 0.5 * speed);
  // Flatten slopes along the current locally. Rotating world positions by a varying
  // basis instead makes even a gentle bend shear in proportion to distance from zero.
  let toq = mat2x2<f32>(u * squeeze, v) * transpose(mat2x2<f32>(u, v));
  let phase = fract(water.waves.clock.x / FLOW_PERIOD);
  let phases = vec2<f32>(phase, fract(phase + 0.5));
  let blend = smoothstep(0.0, 1.0, abs(2.0 * phase - 1.0));
  let weights = vec2<f32>(1.0 - blend, blend);
  let rapid = max(smoothstep(0.6, 1.0, speed / sqrt(WAVE_G * max(river.w, 0.05))), river.z);
  var o = WaveSum(vec2<f32>(0.0), vec3<f32>(0.0), vec3<f32>(0.0), 0.0, vec3<f32>(0.0));
  var boil = vec2<f32>(0.0);
  for (var i = 0u; i < 2u; i++) {
    let age = (phases[i] - 0.5) * FLOW_PERIOD;
    let q = p - flow * age;
    let qx = gx - df[0] * age;
    let qy = gy - df[1] * age;
    var a = field_surface(q, qx, qy, amp, OPEN_SEA);
    // Short current ripples survive a wind lull. Two oblique bands (23 and
    // 9 cm); as a pixel spans their crests transfer their power to LEAN.
    let strength = smoothstep(0.0, 2.5, speed);
    let steep = strength * vec2f(0.036, 0.021);
    let keep = vec2f(pixel_keep(water.waves.bands[0].yz, qx, qy), pixel_keep(water.waves.bands[1].yz, qx, qy));
    if (max(keep.x, keep.y) > 1e-3) {
      // In packets some two crests long, each with its own phase and up to 55 degrees off the
      // band's bearing: more crests in a row comb the water with parallel lines.
      for (var j = 0u; j < 2u; j++) {
        let cell = floor(q / RIPPLE_PACKET[j]);
        let f = smoothstep(vec2f(0), vec2f(1), q / RIPPLE_PACKET[j] - cell);
        let band = water.waves.bands[j].yz;
        var ripple = vec2f(0.0);
        var power = 0.0;
        for (var c = 0u; c < 4u; c++) {
          let corner = vec2f(f32(c & 1u), f32(c >> 1u));
          let at = vec3i(vec2i(cell + corner) & vec2i(RIPPLE_PACKETS[j] - 1), 29 + i32(j));
          let weight = mix(1.0 - f, f, corner);
          let share = weight.x * weight.y;
          let turn = 1.9 * (lattice3(at, 1u) - 0.5);
          let k = vec2f(band.x * cos(turn) - band.y * sin(turn), band.x * sin(turn) + band.y * cos(turn));
          let from_anchor = q - (cell + corner) * RIPPLE_PACKET[j];
          ripple += normalize(k) * (share * cos(dot(k, from_anchor) + TAU * lattice3(at, 0u) + water.waves.bands[j].w));
          power += share * share;
        }
        a.s += ripple * (steep[j] * keep[j] * inverseSqrt(power));
      }
    }
    for (var j = 0u; j < 2u; j++) {
      a.cov += along(normalize(water.waves.bands[j].yz), 0.5 * steep[j] * steep[j] * (1.0 - keep[j] * keep[j]));
    }
    let w = weights[i];
    // Mix second moments, not roughness: coincident phases lose no energy.
    o = wave_add(o, WaveSum(a.s * w, (a.cov + along(a.s, 1.0)) * w, a.j * w, a.h * w, a.bend * w));
    if (rapid > 0.0) {
      let resolved = 1.0 - smoothstep(0.2, 0.8, 6.0 * max(length(qx), length(qy)));
      boil += (grad_noise2_deriv(q * 0.5, 23u).yz + 1.5 * resolved * grad_noise2_deriv(q * 6.0, 27u).yz) * w;
    }
  }
  o.cov -= along(o.s, 1.0);
  // Back to the frame: the slopes and their covariance by the map's transpose (itself).
  o.s = toq * o.s;
  let cm = mat2x2<f32>(o.cov.x, o.cov.z, o.cov.z, o.cov.y);
  let cf = toq * cm * toq;
  o.cov = vec3<f32>(max(cf[0][0], 0.0), max(cf[1][1], 0.0), cf[0][1]);
  if (rapid > 0.0) {
    // Local wave packets: varying the wave vector against the absolute
    // position turns a small change of current into stripes far from zero.
    // Blend independent phases at fixed metre anchors at constant power.
    let ks = WAVE_G / max(speed * speed, 1e-4);
    let cell = floor(p);
    let f = smoothstep(vec2f(0), vec2f(1), p - cell);
    var standing = 0.0;
    var power = 0.0;
    for (var j = 0u; j < 4u; j++) {
      let corner = vec2f(f32(j & 1u), f32(j >> 1u));
      let anchor = cell + corner;
      let weight = mix(1.0 - f, f, corner);
      let w = weight.x * weight.y;
      let angle = TAU * lattice3(vec3i(vec2i(anchor), 19), 0u);
      standing += w * cos(ks * dot(p - anchor, u) + angle);
      power += w * w;
    }
    let crest = 0.5 + 0.5 * grad_noise2(p * 0.4, 17u);
    let keep = pixel_keep(u * ks, gx, gy);
    let steep = 0.12 * rapid * crest;
    o.s += u * (steep * standing * inverseSqrt(power) * keep);
    o.cov += along(u, steep * steep * 0.5 * (1.0 - keep * keep));
    o.s += boil * (0.5 * 0.15 * rapid);
    o.cov += vec3<f32>(0.01, 0.01, 0.0) * rapid;
  }
  return o;
}

// The pixel's waves at rest point `rest` (frame xz): `gx`, `gy` how far the rest point moves a pixel across and down
// the screen, `flow` a river's current (m/s, frame xz; 0 elsewhere), `amp` how far the inland field is raised there
// (a sea's is 1). The slope is the displaced surface's (each axis's over its stretch: the inverse Jacobian), its
// covariance what the pixel does not hold, with the Cox–Munk tail no wave draws, along the wind.
fn wave_surface(rest: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, river: vec4<f32>, df: mat2x2<f32>, amp: f32) -> WaveSurface {
  let sh = shoaling(rest);
  var w = gerstner_surface(rest, gx, gy, sh);
  let crest = Crest(w.h, w.s, w.bend);
  if (dot(river.xy, river.xy) > 1e-6) {
    w = wave_add(w, river_surface(rest, gx, gy, river, df, amp));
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
  return WaveSurface(slope, w.cov, det, w.h, shore_surf(sh), crest);
}
