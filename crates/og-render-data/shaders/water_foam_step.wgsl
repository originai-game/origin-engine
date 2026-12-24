// A step of the foam field (foam/field.rs): every texel of every level, a fixed step of the tick's time on. The levels
// are squares of texels about the camera, addressed toroidally over the absolute world (a texel holds the one point of
// its window its index is congruent to), each texel:
//
// - r: how much foam lies there (0..1.5; the dense cover, its bubbles bursting with a time constant of 4.5 s),
// - g: its age (s) times its film, so a filtered read weighs each texel's age by the foam it holds,
// - b: the film it leaves (lace: the thin, long-lived sheet of a whitecap whose bubbles have burst, τ 10 s; Monahan and
//   Lu 1990's stage B, Dupuy and Bruneton 2012 keep the same two),
// - a: how far the windrows have drawn the surface in since the foam was laid (0..4).
//
// A step carries the field with the surface: on a river through the texels' faces, so what leaves one enters the next
// and none is made or lost (river_carried), elsewhere back along the surface's velocity (semi-Lagrangian): a river's or
// a fall's outflow (the sources' raster, water_foam_sources.wgsl), the wind's drift (3 % of its speed) and the waves' Stokes drift, and
// Langmuir circulation's windrows (Langmuir 1938; Thorpe 2004): cells some ten and thirty metres across the wind and
// several times longer along it, at random, drawing the surface in along their lines of convergence at about 1 % of
// the wind, so the foam they carry is compressed into streaks along the wind wherever their lines meander. What it
// carries decays and is joined by what the sources lay this step: the sea's whitecaps (its waves' Jacobian at the
// step's time, as water_waves.wgsl draws it, under the level of the texel's own resolution: water_foam.wgsl), the shore
// trains' surf where they break and their swash's front on the beach, the rivers' white water, the falls' impacts, the
// disturbance's foam and the rain's small spots. A texel the camera's window newly takes in starts from the coarser
// level's history. Prepended by the library, water_waves.wgsl and water_foam.wgsl.

struct FoamStep {
  // Per level: the camera's texel now (xy) and at the last step (zw), absolute (the world's xz over the texel; the
  // last far away after a restart, so nothing carries over).
  snap: array<vec4<i32>, 2>,
  // Per level: xy the frame xz of texel snap.xy's corner, z its texel (m), w the deviation of the Jacobian its texels
  // resolve.
  base: array<vec4<f32>, 2>,
  // Per level: the windrows' cells at its window's first texel, in their noise's lattice (folded over its period):
  // xy the finer cells' (along, across the wind), zw the coarser's.
  cells: array<vec4<f32>, 2>,
  // The cells: x the finer's spacing across the wind (m), y the coarser's, z how many times longer than wide they
  // are, w their noise's period (lattice cells).
  rows: vec4<f32>,
  // x: the step (s), y: the waves' field's weight (the field is the frame's: it fades for steps far back), z: the
  // rain (0..1), w: how fast the windrows draw the surface in (m/s).
  clock: vec4<f32>,
  // xy: the sea's surface drift (the wind's and the waves' Stokes drift, m/s, frame xz), zw: the inland waters' (the
  // wind's).
  drift: vec4<f32>,
  // xy: the wind's direction (unit, frame xz), z: 1 with a sea, w: 1 with its seabed.
  wind: vec4<f32>,
  // x: the cover's decay (1/s), y: the film's (1/s), z: how fast a source keeps piling foam up (1/s), w: unused.
  decay: vec4<f32>,
  // The seabed: xy texel (0, 0)'s centre (frame xz), z its texel (m), w unused.
  seabed: vec4<f32>,
  // xy: the seabed's texels along x and z, z: 1 with the disturbance, w: sea level (frame y).
  extent: vec4<f32>,
  // The disturbance's square: xy its centre (frame xz), z one over its side (1/m), w 1 for the sea's.
  stir: vec4<f32>,
  // x: the step's index (its low bits: the rain's draw), y: 1 with rivers,
  // z: carry river history (not warming up), w: consume the frame's contacts.
  index: vec4<u32>,
};

struct FoamStepUniform {
  waves: WavesBlock,
  foam: FoamBlock,
  step: FoamStep,
};

@group(0) @binding(0) var<uniform> water: FoamStepUniform;
// The sea's wave field (waves/mod.rs), as its surface reads it.
@group(0) @binding(1) var water_waves: texture_2d_array<f32>;
@group(0) @binding(2) var water_repeat: sampler;
// The sea's seabed: depth, signed distance to the waterline, the distance's gradient (og_env::shore).
@group(0) @binding(3) var seabed: texture_2d<f32>;
// The field as the last step left it (its micro-structure's layers unread).
@group(0) @binding(4) var water_foam: texture_2d_array<f32>;
// The sources' raster: each level's window, one above the next (water_foam_sources.wgsl).
@group(0) @binding(5) var foam_sources: texture_2d<f32>;
// The disturbance (disturbance.rs): its foam in w.
@group(0) @binding(6) var foam_stir: texture_2d<f32>;
@group(0) @binding(7) var foam_clamp: sampler;
@group(0) @binding(8) var foam_out: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(9) var foam_bounds: texture_2d<f32>;
@group(0) @binding(10) var foam_contacts: texture_2d<f32>;

// The share of the convergence speed the coarser cells draw with (the finer's is whole).
const FOAM_CELL_COARSE: f32 = 0.6;
// The rain's spots: how many a square metre a second at full rain, and the area each whitens (m²).
const FOAM_RAIN_SPOTS: f32 = 4.0;
const FOAM_RAIN_SPOT: f32 = 0.01;
// The most foam piles up, the film, the windrows' gathering, and the oldest age kept (s).
const FOAM_COVER_MAX: f32 = 1.5;
const FOAM_LACE_MAX: f32 = 1.2;
const FOAM_DRAWN_MAX: f32 = 4.0;
const FOAM_AGE_MAX: f32 = 60.0;

// The seabed under frame point p, bilinear (og_env::shore::Shore::sample, as the surface's own shore_at).
struct ShoreSample {
  depth: f32,
  distance: f32,
  gradient: vec2<f32>,
  on: bool,
  // How far inside the seabed's grid (0 at its edge, 1 from 8 texels in: the rest fades to the open sea).
  inside: f32,
};

fn shore_at(p: vec2<f32>) -> ShoreSample {
  let off = ShoreSample(1e4, 1e4, vec2<f32>(0.0), false, 0.0);
  if (water.step.wind.w < 0.5) { return off; }
  let g = (p - water.step.seabed.xy) / water.step.seabed.z;
  if (any(g < vec2<f32>(0.0)) || any(g > water.step.extent.xy - 1.0)) { return off; }
  let size = vec2<i32>(water.step.extent.xy);
  let i = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(i), vec2<f32>(0.0), vec2<f32>(1.0));
  let a = textureLoad(seabed, i, 0);
  let b = textureLoad(seabed, i + vec2<i32>(1, 0), 0);
  let c = textureLoad(seabed, i + vec2<i32>(0, 1), 0);
  let d = textureLoad(seabed, i + vec2<i32>(1, 1), 0);
  let v = mix(mix(a, b, f.x), mix(c, d, f.x), f.y);
  let edge = min(min(g.x, g.y), min(f32(size.x - 1) - g.x, f32(size.y - 1) - g.y));
  return ShoreSample(v.x, v.y, v.zw, true, smoothstep(0.0, 8.0, edge));
}

fn foam_wrap(i: i32, lo: i32, size: i32) -> i32 {
  return lo + (((i - lo) % size) + size) % size;
}

// The windrows at the texel `local` texels from level `level`'s window's corner (its texel `ts` m): the surface's
// velocity (m/s, frame xz) and its divergence (1/s). Each family of cells is a potential (gradient noise, its lattice
// stretched along the wind) the surface runs down, across the wind at the convergence speed: its rows are where the
// potential is least, long along the wind and meandering, never ruled.
fn foam_cells(level: u32, local: vec2<i32>, ts: f32) -> vec3<f32> {
  let speed = water.step.clock.w;
  if (speed <= 0.0) { return vec3<f32>(0.0); }
  let d = water.step.wind.xy;
  let e = vec2<f32>(-d.y, d.x);
  let x = (vec2<f32>(local) + 0.5) * ts;
  let rows = water.step.rows;
  let period = vec2<i32>(i32(rows.w));
  let h = 0.05;
  var out = vec3<f32>(0.0);
  for (var o = 0u; o < 2u; o++) {
    let lc = select(rows.x, rows.y, o == 1u);
    let la = lc * rows.z;
    let corner = select(water.step.cells[level].xy, water.step.cells[level].zw, o == 1u);
    let q = corner + vec2<f32>(dot(x, d) / la, dot(x, e) / lc);
    let seed = 71u + o;
    let c = grad_noise2_periodic(q, period, seed);
    let ap = grad_noise2_periodic(q + vec2<f32>(h, 0.0), period, seed);
    let am = grad_noise2_periodic(q - vec2<f32>(h, 0.0), period, seed);
    let cp = grad_noise2_periodic(q + vec2<f32>(0.0, h), period, seed);
    let cm = grad_noise2_periodic(q - vec2<f32>(0.0, h), period, seed);
    let ga = (ap - am) / (2.0 * h);
    let gc = (cp - cm) / (2.0 * h);
    let laa = (ap - 2.0 * c + am) / (h * h);
    let lcc = (cp - 2.0 * c + cm) / (h * h);
    let s = speed * select(1.0, FOAM_CELL_COARSE, o == 1u);
    out += vec3<f32>(-s * (ga * (lc / la) * d + gc * e), -s * (laa * lc / (la * la) + lcc / lc));
  }
  return out;
}

// The shore trains' foam at a point of the seabed `sh` (`world` its absolute xz): the white water of their breaking
// crests (shore_surf), uneven along each crest (the roller breaks harder in places), so the foam they leave behind as
// they roll on to the beach lies in patches and streaks; and, where their swash runs over the beach, a thin line along
// its front (the water there a few centimetres deep) with the churned film of the uprush behind it.
fn foam_shore(sh: Shoal, world: vec2<f32>) -> f32 {
  let t = water.waves.trains;
  if (sh.inside <= 0.0 || t.z <= 0.0) { return 0.0; }
  let uneven = grad_noise2(world * 0.15, 41u) * 0.7 + grad_noise2(world * 0.6, 43u) * 0.3;
  let surf = shore_surf(sh) * smoothstep(-0.35, 0.35, uneven);
  var swash = 0.0;
  if (sh.run_up > 0.0) {
    let phase = t.w + sh.wander;
    let film = sh.run_up * swash_level(phase) - sh.bed;
    // The uprush: the third of a period after the bore arrives (swash_level's).
    let uprush = select(0.0, 1.0, fract((0.5 * PI - phase) / (2.0 * PI)) < 0.35);
    let front = smoothstep(0.0, 0.01, film) * (1.0 - smoothstep(0.02, 0.06, film));
    let churn = 0.25 * uprush * smoothstep(0.0, 0.02, film) * (1.0 - smoothstep(0.08, 0.25, film));
    swash = max(0.7 * front, churn);
  }
  return clamp(max(surf, swash) * sh.inside, 0.0, 1.0);
}

// The field as the last step left it at the absolute texel `g` of level 0 carried back `delta` texels, read from level 1
// (a texel the window newly takes in; nothing where level 1 does not hold it either).
fn foam_coarse(g: vec2<i32>, delta: vec2<f32>, size: i32) -> vec4<f32> {
  let r = i32(round(water.step.base[1].z / water.step.base[0].z));
  let plo = water.step.snap[1].zw - vec2<i32>(size / 2);
  let rel = (vec2<f32>(g - plo * r) + 0.5 - delta) / f32(r);
  if (any(rel < vec2<f32>(0.5)) || any(rel > vec2<f32>(f32(size) - 0.5))) { return vec4<f32>(0.0); }
  let at = vec2<f32>(((plo % size) + size) % size) + rel;
  return textureSampleLevel(water_foam, water_repeat, at / f32(size), 1u, 0.0);
}

// A sea texel would trace back with sea drift alone, stranding foam at a river's last row.
// Carry only the outward part of the same-level current through the mouth, easing into the sea over a metre.
fn outlet(at: vec2<i32>, local: vec2<i32>, size: i32, ts: f32) -> vec2<f32> {
  let axes = array<vec2<i32>, 4>(vec2<i32>(1, 0), vec2<i32>(-1, 0), vec2<i32>(0, 1), vec2<i32>(0, -1));
  var current = vec2<f32>(0.0);
  for (var i = 0; i < 4; i++) {
    let axis = axes[i];
    for (var k = 1; f32(k) * ts <= 1.0; k++) {
      let offset = axis * k;
      if (any(local - offset < vec2<i32>(0)) || any(local - offset >= vec2<i32>(size))) { break; }
      let src = textureLoad(foam_sources, at - offset, 0);
      if (src.a == 0.0) { continue; }
      let bounds = textureLoad(foam_bounds, at - offset, 0).xy;
      let gap = bounds - vec2<f32>(water.step.extent.w, -water.step.extent.w);
      if (max(gap.x, gap.y) <= FOAM_JOIN) {
        let dir = vec2<f32>(axis);
        current += dir * max(dot(src.rg, dir), 0.0) * (1.0 - f32(k) * ts / (1.0 + ts));
      }
      break;
    }
  }
  return current;
}

// Layer head.x, addressed like foam level zero: excess depth (m), excess
// velocity (m/s, xz), wet mask. The river map already supplies the steady
// solution. Only transport deviations, so even a varying map stays at rest
// in the absence of contacts. Never wrap an edge of either camera window.
fn river_previous(local: vec2i, size: i32) -> vec4f {
  let snap = water.step.snap[0];
  let old = local + (snap.xy - snap.zw);
  if (any(old < vec2i(0)) || any(old >= vec2i(size))) { return vec4f(0); }
  let g = local + snap.xy - vec2i(size / 2);
  return textureLoad(water_foam, ((g % size) + size) % size, u32(water.foam.head.x), 0);
}

// Linear shallow water about depth H and current U, in (eta, q=H*du):
// eta_t = -div(U eta + q), q_t = -div(U q) - g H grad(eta).
// Local Lax-Friedrichs flux on wet faces. Limit the characteristic speeds
// together (not the underlying map or foam velocity) to a 2-D CFL <= 0.9.
fn river_step(local: vec2i, size: i32, src: vec4f, height: f32, hit: vec4f) -> vec4f {
  let h = src.a - 1.0;
  let dt = water.step.clock.x;
  let ratio = dt / water.step.base[0].z;
  let gh = 9.81 * h;
  var state = vec3f(0);
  if (water.step.index.z != 0u) {
    let prev = river_previous(local, size);
    let a = vec3f(prev.x, prev.yz * h);
    state = a;
    let axes = array<vec2i, 4>(vec2i(1,0), vec2i(-1,0), vec2i(0,1), vec2i(0,-1));
    for (var i = 0; i < 4; i++) {
      let j = local + axes[i];
      let n = vec2f(axes[i]);
      // Reflect normal discharge at a dry bank or a different reach.
      var b = vec3f(a.x, a.yz - 2.0 * dot(a.yz, n) * n);
      var u = 0.0;
      var wave = sqrt(gh);
      if (all(j >= vec2i(0)) && all(j < vec2i(size))) {
        let other = textureLoad(foam_sources, j, 0);
        let bounds = textureLoad(foam_bounds, j, 0).xy;
        let next = river_previous(j, size);
        if (other.a > 1.02 && prev.w > 0.0 && next.w > 0.0 &&
            bounds.x + bounds.y <= FOAM_JOIN && abs(bounds.x - height) <= FOAM_JOIN) {
          let depth = other.a - 1.0;
          b = vec3f(next.x, next.yz * depth);
          u = 0.5 * dot(src.rg + other.rg, n);
          wave = sqrt(9.81 * max(h, depth));
        }
      }
      let speed = abs(u) + wave;
      let scale = min(ratio, 0.45 / speed);
      let sum = a + b;
      let jump = b - a;
      let pressure = vec3f(dot(sum.yz, n), gh * jump.x * n);
      state -= 0.5 * scale * (u * sum + pressure - speed * jump);
    }
    // Relax excess volume back into the prescribed through-flow; dissipate currents by drag.
    state *= exp(-dt * vec3f(1.5, 2.0, 2.0));
  }
  // Mix the impulse with the receiving column. Subtract the momentum
  // already carried by that much water moving at the map's velocity.
  let column = max(h + state.x, 0.5 * h);
  let du = (state.yz * (column / h) + hit.yz - hit.x * src.rg) / (column + hit.x);
  let eta = clamp(state.x + hit.x, -0.5 * h, min(0.5 * h, 0.5));
  return vec4f(eta, du * min(1.0, 3.0 / max(length(du), 1e-5)), 1.0);
}

// The texel `local` of level `level`'s window as the last step left it: nothing outside the window or where stacked
// waters share no history.
fn foam_previous(local: vec2i, level: u32, size: i32) -> vec4f {
  let snap = water.step.snap[level];
  let old = local + (snap.xy - snap.zw);
  if (any(old < vec2i(0)) || any(old >= vec2i(size))) { return vec4f(0); }
  let g = local + snap.xy - vec2i(size / 2);
  let v = textureLoad(water_foam, ((g % size) + size) % size, level, 0);
  return select(v, vec4f(0), v.a < 0.0);
}

// What crosses a face in a step, in texels, where the surface crosses `c` of one: of the texels in a row along it, `b`
// before the face and `c1` past it. Roe's (1985) Superbee keeps a patch's edge as steep as it was laid.
fn foam_crossing(a: vec4f, b: vec4f, c1: vec4f, d: vec4f, c: f32) -> vec4f {
  let rise = c1 - b;
  let up = select(d - c1, b - a, c > 0.0);
  let r = up / select(vec4f(1e-9), rise, abs(rise) > vec4f(1e-9));
  let limit = max(vec4f(0), max(min(2.0 * r, vec4f(1)), min(r, vec4f(2))));
  return c * select(c1, b, c > 0.0) + 0.5 * abs(c) * (1.0 - abs(c)) * limit * rise;
}

// The most of a texel the river's surface crosses in a step for its foam to go through the texels' faces.
const FOAM_COURANT: f32 = 0.5;

struct Carried {
  v: vec4f,
  // Whether it could be: not where the current outruns the texels.
  on: bool,
};

// The river's foam at `local` carried a step through the four faces of its texel: `flow` its own current, `height` its
// surface. A dry bank lets none through; over a lip it leaves and none comes back.
fn river_carried(local: vec2i, level: u32, size: i32, flow: vec2f, height: f32) -> Carried {
  let ratio = water.step.clock.x / water.step.base[level].z;
  let drift = water.step.drift.zw;
  let here = foam_previous(local, level, size);
  var o = Carried(here, true);
  let axes = array<vec2i, 4>(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1));
  for (var i = 0; i < 4; i++) {
    let n = vec2f(axes[i]);
    let j = local + axes[i];
    if (any(j < vec2i(0)) || any(j >= vec2i(size))) { o.on = false; return o; }
    let at = vec2i(j.x, j.y + i32(level) * size);
    let src = textureLoad(foam_sources, at, 0);
    // (Rivers and the sea overlap at a mouth: the sea is no bank.)
    if (src.a <= 0.0 && water.step.wind.z < 0.5) { continue; }
    var other = src.rg;
    if (level == 0u && water.step.index.z != 0u) { other += river_previous(j, size).yz; }
    let level_with = abs(textureLoad(foam_bounds, at, 0).x - height) <= FOAM_JOIN;
    var c = dot(select(flow, 0.5 * (flow + other), src.a > 0.0) + drift, n) * ratio;
    if (!level_with || src.a <= 0.0) { c = max(c, 0.0); }
    if (abs(c) > FOAM_COURANT) { o.on = false; return o; }
    let next = foam_previous(j, level, size);
    o.v -= foam_crossing(foam_previous(local - axes[i], level, size), here, next, foam_previous(j + axes[i], level, size), c);
  }
  o.v = max(o.v, vec4f(0));
  return o;
}

// White water lays its foam in patches this far apart (m), each laid for about this long (steps) as it moves off with
// the water, up to this share more and less than the mean of them.
const FOAM_PATCH: f32 = 1.3;
const FOAM_PATCH_STEPS: u32 = 40u;
const FOAM_PATCH_SHARE: f32 = 0.9;
// How fast the foam under white water takes the patches' shape (1/s).
const FOAM_PATCH_RATE: f32 = 6.0;

// How much of its mean the white water at absolute texel `g` lays now (1 on average): two patterns half a life apart,
// each moving with the current from half its life behind to half ahead. Texels too coarse to hold a patch lay the mean.
fn foam_patch(g: vec2i, ts: f32, flow: vec2f) -> f32 {
  let held = 1.0 - smoothstep(0.25 * FOAM_PATCH, 0.5 * FOAM_PATCH, ts);
  if (held <= 0.0) { return 1.0; }
  let x = (vec2f(g) + 0.5) * ts;
  var sum = 0.0;
  var power = 0.0;
  for (var i = 0u; i < 2u; i++) {
    let k = water.step.index.x + i * (FOAM_PATCH_STEPS / 2u);
    let life = f32(k % FOAM_PATCH_STEPS) / f32(FOAM_PATCH_STEPS);
    let share = 1.0 - abs(2.0 * life - 1.0);
    let moved = flow * ((life - 0.5) * f32(FOAM_PATCH_STEPS) / 30.0);
    sum += share * grad_noise2((x - moved) / FOAM_PATCH, 101u + pcg(2u * (k / FOAM_PATCH_STEPS) + i) % 65536u);
    power += share * share;
  }
  let high = smoothstep(-0.2, 0.2, sum / sqrt(power));
  return 1.0 + held * FOAM_PATCH_SHARE * (2.0 * high - 1.0);
}

// The current at node `n` of the micro-structure's lattice (a node a metre of the absolute world): the finest level's
// there, or a coarser's past it. On a bank it is the water's beside it, so the foam along the edge moves as one.
fn foam_node_current(n: vec2i, size: i32) -> vec2f {
  for (var l = 0u; l < u32(water.foam.head.x); l++) {
    let ts = water.step.base[l].z;
    let at = vec2i(floor(vec2f(n) / ts)) - water.step.snap[l].xy + size / 2;
    let beside = max(i32(round(1.0 / ts)), 1);
    if (any(at < vec2i(beside)) || any(at >= vec2i(size - beside))) { continue; }
    let row = vec2i(0, i32(l) * size);
    let src = textureLoad(foam_sources, at + row, 0);
    if (src.a > 0.0) { return src.rg; }
    var sum = vec3f(0);
    let axes = array<vec2i, 4>(vec2i(1, 0), vec2i(-1, 0), vec2i(0, 1), vec2i(0, -1));
    for (var i = 0; i < 4; i++) {
      let bank = textureLoad(foam_sources, at + axes[i] * beside + row, 0);
      if (bank.a > 0.0) { sum += vec3f(bank.rg, 1.0); }
    }
    return sum.xy / max(sum.z, 1.0);
  }
  return vec2f(0);
}

// How far the water has carried the micro-structure about the lattice's node at texel `id`: in each of its two tiles,
// and folded into them (layer head.x + 1, addressed like the levels). A node the window newly takes in starts at none.
fn foam_carry(id: vec2i, size: i32) -> vec4f {
  let per = water.step.base[0].z;
  let now = vec2i(floor(vec2f(water.step.snap[0].xy) * per)) - size / 2;
  let was = vec2i(floor(vec2f(water.step.snap[0].zw) * per)) - size / 2;
  let n = vec2i(foam_wrap(id.x, now.x, size), foam_wrap(id.y, now.y, size));
  var run = vec4f(0);
  if (all(n >= was) && all(n < was + size)) { run = textureLoad(water_foam, id, u32(water.foam.head.x) + 1u, 0); }
  run += foam_node_current(n, size).xyxy * water.step.clock.x / water.foam.tiles.xxyy;
  return run - round(run);
}

@compute @workgroup_size(8, 8, 1)
fn advance(@builtin(global_invocation_id) id: vec3<u32>) {
  let size = i32(water.foam.head.z);
  if (i32(id.x) >= size || i32(id.y) >= size) { return; }
  let level = id.z;
  if (level == 0u) { textureStore(foam_out, id.xy, u32(water.foam.head.x) + 1u, foam_carry(vec2i(id.xy), size)); }
  let sn = water.step.snap[level];
  let lo = sn.xy - vec2<i32>(size / 2);
  let g = vec2<i32>(foam_wrap(i32(id.x), lo.x, size), foam_wrap(i32(id.y), lo.y, size));
  let local = g - lo;
  let ts = water.step.base[level].z;
  let p = water.step.base[level].xy + (vec2<f32>(g - sn.xy) + 0.5) * ts;
  let dt = water.step.clock.x;

  // The sources' raster: rg current, b white water, a 1 + river depth on a body.
  let at = vec2<i32>(local.x, local.y + i32(level) * size);
  let src = textureLoad(foam_sources, at, 0);
  let body = clamp(src.a, 0.0, 1.0);
  let open = 1.0 - body;

  // Equal-level confluences share history. Include the sea only inside its wet footprint.
  var bounds = textureLoad(foam_bounds, at, 0).xy;
  var allow_stir = true;
  var flow = src.rg * body;
  let inland = bounds.x + bounds.y >= 0.0;
  let mouth = !inland && water.step.index.y != 0u && level == 0u;
  if ((inland || mouth) && water.step.wind.z > 0.5) {
    let ax = water.waves.rect_axis.xy;
    let q = p - water.waves.rect.xy;
    let local_sea = vec2<f32>(dot(q, ax), dot(q, vec2<f32>(-ax.y, ax.x)));
    let inside = water.waves.rect_axis.z < 0.5 || all(abs(local_sea) <= water.waves.rect.zw);
    if (inside && mouth) { flow = outlet(at, local, size, ts); }
    if (inside && (inland || any(flow != vec2<f32>(0.0))) && shore_at(p).depth > 0.0) {
      bounds = max(bounds, vec2<f32>(water.step.extent.w, -water.step.extent.w));
    } else {
      // A sea's disturbance square extends beyond its shoreline into other bodies.
      allow_stir = open > 0.0 || water.step.stir.w < 0.5;
      if (mouth) { flow = vec2<f32>(0.0); }
    }
  }
  var impact_white = 0.0;
  if (level == 0u && any(water.step.index.zw != vec2u(0))) {
    var pushed = vec4f(0);
    if (body > 0.0 && bounds.x + bounds.y <= FOAM_JOIN) {
      var hit = vec4f(0);
      if (water.step.index.w != 0u) {
        hit = textureLoad(foam_contacts, local, 0);
        // Kinetic energy in the receiver's frame per density and area,
        // scaled by the energy to lift a 10 cm column through 10 cm.
        let energy = hit.w - dot(hit.yz, flow) + 0.5 * hit.x * dot(flow, flow);
        impact_white = 1.0 - exp(-max(energy, 0.0) / (9.81 * 0.1 * 0.1));
      }
      if (src.a > 1.02) {
        pushed = river_step(local, size, src, bounds.x, hit);
        flow += pushed.yz;
      }
    }
    textureStore(foam_out, id.xy, u32(water.foam.head.x), pushed);
  }
  // Beyond the vertical tolerance for a join, no source can safely use this 2D history.
  // A negative windrow marks the texel for the surface's own instantaneous sources (foam_field).
  if (bounds.x + bounds.y > FOAM_JOIN) {
    textureStore(foam_out, id.xy, level, vec4<f32>(0.0, 0.0, 0.0, -1.0));
    return;
  }

  // The surface's velocity and the windrows' (a current carries its own foam: the rows fade on it, and a river is too
  // narrow for the wind to raise any).
  let river = src.a > 1.0;
  var rows = vec3<f32>(0.0);
  if (!river) { rows = foam_cells(level, local, ts) * (1.0 - smoothstep(0.2, 0.8, length(flow))); }
  let v = mix(water.step.drift.xy, water.step.drift.zw, body) + flow + rows.xy;
  let delta = v * dt / ts;
  let plo = sn.zw - vec2<i32>(size / 2);
  let back = vec2<f32>(local + lo - plo) + 0.5 - delta;
  var last = vec4<f32>(0.0);
  var carried = Carried(last, false);
  if (river) { carried = river_carried(local, level, size, flow, bounds.x); }
  if (carried.on) {
    last = carried.v;
  } else if (all(back >= vec2<f32>(0.5)) && all(back <= vec2<f32>(f32(size) - 0.5))) {
    last = textureSampleLevel(water_foam, water_repeat, (vec2<f32>(id.xy) + 0.5 - delta) / f32(size), level, 0.0);
  } else if (level == 0u && water.foam.head.x > 1.5) {
    last = foam_coarse(g, delta, size);
  }

  // What the sources lay this step.
  var inject = max(src.b, impact_white) * FOAM_WHITE_COVER;
  if (open > 0.0) {
    var zone = 0.0;
    if (water.step.wind.w > 0.5) {
      let sh = shoaling(p);
      inject = max(inject, foam_shore(sh, (vec2<f32>(g) + 0.5) * ts) * open);
      zone = sh.breaking;
    }
    if (water.step.wind.z > 0.5) {
      // The whitecaps, the seabed's surf zone left to the surf (the shoaled crests all bunch there).
      let ws = wave_surface(p, vec2<f32>(ts, 0.0), vec2<f32>(0.0, ts), vec4<f32>(0.0), mat2x2<f32>(), water.step.clock.y);
      let caps = foam_crest(ws.jacobian, water.step.base[level].w, foam_whitecaps(water.waves.stats.z) * FOAM_LAID_SHARE);
      inject = max(inject, caps * open * (1.0 - 0.75 * zone));
    }
  }
  if (allow_stir && water.step.extent.z > 0.5) {
    let uv = (p - water.step.stir.xy) * water.step.stir.z + 0.5;
    if (all(uv > vec2<f32>(0.0)) && all(uv < vec2<f32>(1.0))) {
      let edge = min(min(uv.x, 1.0 - uv.x), min(uv.y, 1.0 - uv.y));
      inject = max(inject, textureSampleLevel(foam_stir, foam_clamp, uv, 0.0).w * FOAM_WHITE_COVER * smoothstep(0.0, 0.1, edge));
    }
  }
  let rain = water.step.clock.z;
  if (rain > 0.0) {
    let area = ts * ts;
    let h = pcg((bitcast<u32>(g.x) * 73856093u) ^ (bitcast<u32>(g.y) * 19349663u) ^ (water.step.index.x * 83492791u) ^ (level * 0x9e3779b9u));
    if (hash_to_unit(h) < rain * FOAM_RAIN_SPOTS * area * dt) {
      inject = max(inject, 0.6 * min(FOAM_RAIN_SPOT / area, 1.0));
    }
  }
  inject = clamp(inject, 0.0, 1.0);

  // Carried, compressed where the windrows draw the surface in, decayed, and joined by what is laid now.
  let squeeze = clamp(exp(-rows.z * dt), 0.5, 1.5);
  let last_age = select(0.0, last.g / last.b, last.b > 1e-4);
  // A continuous source fills exposed water, not another full layer on
  // every step. Integrate dc/dt = rate*(1-c) - decay*c exactly. The
  // instantaneous white patch is a lower bound; convergence can still
  // pile already formed bubbles above one layer.
  let rate = inject * water.step.decay.z;
  let loss = rate + water.step.decay.x;
  let retained = last.r * squeeze * exp(-dt * loss);
  let laid = (rate / loss) * (1.0 - exp(-dt * loss));
  var cover = min(max(retained + laid, inject), FOAM_COVER_MAX);
  if (river && src.b > 0.0 && inject <= src.b * FOAM_WHITE_COVER) {
    // White water breaks the foam under it up as fast as it lays more: patches with water between them, as much foam
    // as an even sheet of it would be.
    let level_off = rate / loss * foam_patch(g, ts, flow);
    let kept = last.r * squeeze * exp(-dt * water.step.decay.x);
    cover = clamp(mix(kept, level_off, 1.0 - exp(-dt * FOAM_PATCH_RATE * inject)), 0.0, FOAM_COVER_MAX);
  }
  // Only the fraction actually replaced is young. Treating the entire
  // source as fresh each step kept even a weak sustained flow at age zero.
  let fresh = clamp((cover - retained) / max(cover, 1e-6), 0.0, 1.0);
  let age = mix(min(last_age + dt, FOAM_AGE_MAX), 0.0, fresh);
  let lace = min(max(last.b * exp(-dt * water.step.decay.y) * squeeze, cover), FOAM_LACE_MAX);
  let drawn = clamp((last.a * exp(-dt * water.step.decay.y) - rows.z * dt) * (1.0 - fresh), 0.0, FOAM_DRAWN_MAX);
  textureStore(foam_out, id.xy, level, vec4<f32>(cover, age * lace, lace, drawn));
}
