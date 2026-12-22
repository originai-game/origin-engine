// The simulated wind field (wind_field.rs): a camera-centred 2D velocity
// field in two levels (fine near the camera, coarse beyond), advanced once
// per tick on the GPU by a stable-fluids step (Stam, *Stable Fluids*,
// SIGGRAPH 1999: semi-Lagrangian advection, forces, a Jacobi pressure
// solve and projection), forced towards og.Wind's mean in its travelling
// gusts (wind_common.wgsl wind_gust_share), stirred by curl-noise
// turbulence and pushed by WindMotors (Rockenbeck, *Blowing from the West:
// Simulating Wind in Ghost of Tsushima*, GDC 2021: motors in a field every
// tier reads). Each cell also carries what vegetation leans by: a damped
// spring driven by the velocity, so gusts arrive and settle rather than
// snapping. Visual only and never read back: a function of the ticks it
// stepped and their inputs, the same on every run.
//
// Prepended by wind_common.wgsl. One bind group for every entry point;
// each is dispatched over (n / 8, n / 8, 2): x, y the cell, z the level.

struct Sim {
  // Per level: xy its min corner in the world (absolute x, z), z its cell
  // (m); the cells its grid moved since the last step (read at c + shift)
  // in shift.xy, shift.z 1 to start it again from the wind's target.
  corner: array<vec4<f32>, 2>,
  shift: array<vec4<i32>, 2>,
  // og.Wind as WindField (its gusts and wave at this tick: `previous` false).
  wind: WindField,
  // x: the reference speed (m/s; og.Wind.speed, at least 1), y: the lean
  // per m/s (og.Wind.strength / the reference speed, or WIND_CALM_LEAN),
  // z: turbulence (0..1), w: the gust patches' size (m).
  drive: vec4<f32>,
  // Solve: x step (s), z motor count. Present: x interpolation fraction,
  // y 1 with a previously presented field. w: cells a side.
  step: vec4<f32>,
  // Three rows: absolute xz, radius and speed; direction and kind;
  // ground height relative to the motor, shell width and padding.
  motors: array<vec4<f32>, 48>,
};

@group(0) @binding(0) var<uniform> sim: Sim;
// The state: velocity (xy, m/s) and lean (zw); the lean's rate (xy) and
// its value as last drawn (zw). `_a` persists; `_b` holds a step's middle.
// The crowns' rows share the blades' velocity, so theirs hold in its place
// how far the air there was carried off the mean wind's path (m,
// `carried_air`).
@group(0) @binding(1) var<storage, read_write> vel_a: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> aux_a: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> vel_b: array<vec4<f32>>;
@group(0) @binding(4) var<storage, read_write> aux_b: array<vec4<f32>>;
// Pressure (kept as the next step's first guess), its other half, and the
// velocity's divergence.
@group(0) @binding(5) var<storage, read_write> pressure: array<f32>;
@group(0) @binding(6) var<storage, read_write> pressure_b: array<f32>;
@group(0) @binding(7) var<storage, read_write> divergence: array<f32>;
// Fine and coarse blade responses, then the same levels for crowns.
// Each texel carries the lean now (xy) and as last drawn (zw). Then the
// two levels of the carried air: its displacement (xy) and how much denser
// what it carries has become (z; volumetric.wgsl `air_density`).
@group(0) @binding(8) var lean_out: texture_storage_2d<rgba16float, write>;

// The time over which the velocity relaxes towards og.Wind's (s).
const WIND_RELAX: f32 = 0.6;
// The lean's spring: its natural frequency (Hz) and damping ratio.
const WIND_SPRING_HZ: f32 = 1.6;
const WIND_SPRING_DAMPING: f32 = 0.45;
// How long the air remembers a gust, an eddy or a motor that carried it off
// the mean wind's path before mixing makes it air like any other (s).
const AIR_MEMORY: f32 = 14.0;

fn n_side() -> i32 { return i32(sim.step.w); }

fn cell_index(c: vec2<i32>, level: i32) -> i32 {
  let n = n_side();
  return level * n * n + c.y * n + c.x;
}

fn inside_grid(c: vec2<i32>) -> bool {
  let n = n_side();
  return c.x >= 0 && c.y >= 0 && c.x < n && c.y < n;
}

fn clamp_cell(c: vec2<i32>) -> vec2<i32> {
  return clamp(c, vec2<i32>(0), vec2<i32>(n_side() - 1));
}

// The centre of cell `c` of `level` in the world (absolute x, z).
fn cell_world(c: vec2<f32>, level: i32) -> vec2<f32> {
  let k = sim.corner[level];
  return k.xy + (c + 0.5) * k.z;
}

// Projection removes a longitudinal wave as divergence. Transport the
// mean air here and apply the travelling load to the spring afterwards.
fn target_velocity() -> vec2f {
  return sim.wind.dir.xy * sim.drive.x;
}

// What a cell leans by in a velocity `u`.
fn lean_of(u: vec2f, c: vec2i, level: i32) -> vec2f {
  var l = u * sim.drive.y;
  // A coarse cell spans more than a wavelength. Resolve its load at the
  // root instead (wind_lean.wgsl), or the band can travel backwards.
  if (level == 0) {
    let wind = WindField(sim.wind.dir, sim.wind.travel, sim.wind.time, sim.wind.grid, sim.wind.grid_outer);
    l = wind_loaded(wind, l, cell_world(vec2f(c), level));
  }
  let m = length(l);
  return select(l, l * (WIND_MAX_LEAN / m), m > WIND_MAX_LEAN);
}

// The previous step's velocity of `level` at cell coordinates `q` (cell
// units, the previous grid's), bilinear; the wind's target off the grid.
fn sample_velocity(q: vec2<f32>, level: i32) -> vec2<f32> {
  let n = f32(n_side());
  if (q.x < -0.5 || q.y < -0.5 || q.x > n - 0.5 || q.y > n - 0.5) {
    return target_velocity();
  }
  let c = clamp(q, vec2<f32>(0.0), vec2<f32>(n - 1.001));
  let i = vec2<i32>(floor(c));
  let f = c - floor(c);
  let a = vel_a[cell_index(i, level)].xy;
  let b = vel_a[cell_index(i + vec2<i32>(1, 0), level)].xy;
  let d = vel_a[cell_index(i + vec2<i32>(0, 1), level)].xy;
  let e = vel_a[cell_index(i + vec2<i32>(1, 1), level)].xy;
  return mix(mix(a, b, f.x), mix(d, e, f.x), f.y);
}

// How far the air at cell coordinates `q` was carried off the mean wind's
// path, as sample_velocity; the nearest edge's off the grid.
fn sample_carried(q: vec2<f32>, level: i32) -> vec2<f32> {
  let c = clamp(q, vec2<f32>(0.0), vec2<f32>(f32(n_side()) - 1.001));
  let i = vec2<i32>(floor(c));
  let f = c - floor(c);
  let a = vel_a[cell_index(i, level + 2)].xy;
  let b = vel_a[cell_index(i + vec2<i32>(1, 0), level + 2)].xy;
  let d = vel_a[cell_index(i + vec2<i32>(0, 1), level + 2)].xy;
  let e = vel_a[cell_index(i + vec2<i32>(1, 1), level + 2)].xy;
  return mix(mix(a, b, f.x), mix(d, e, f.x), f.y);
}

// Transport as a map back to where the air came from (a characteristic
// map, as Tessendorf and Pelfrey's, 2011): what the air holds is a function
// of its place less the mean wind's drift less this displacement, so its
// finest wisps are carried whole however long they travel. A scalar stepped
// through the cells would smear 20 m patches flat in seconds.
fn carried_air(back: vec2<f32>, u: vec2<f32>, level: i32) -> vec2<f32> {
  let dt = sim.step.x;
  return (sample_carried(back, level) + (u - target_velocity()) * dt) * exp(-dt / AIR_MEMORY);
}

// Turbulence: the curl of a scalar noise drifting downwind, so it adds no
// divergence (Bridson, Hourihan, Nordenstam, *Curl-noise for procedural
// fluid flow*, SIGGRAPH 2007), in m/s at the reference speed.
fn curl_noise(at: vec2<f32>) -> vec2<f32> {
  let gust_cell = max(sim.drive.w, 1.0);
  let size = gust_cell * 0.5;
  // travel.zw advances in units of `gust_cell`, so * 2.0 advances at
  // exact wind.speed regardless of gust_size.
  let p = at / size - sim.wind.travel.zw * 2.0 + vec2<f32>(91.0, 17.0);
  let e = 0.25;
  let nx = wind_noise(p + vec2<f32>(e, 0.0)) - wind_noise(p - vec2<f32>(e, 0.0));
  let ny = wind_noise(p + vec2<f32>(0.0, e)) - wind_noise(p - vec2<f32>(0.0, e));
  return vec2<f32>(ny, -nx) / (2.0 * e);
}

// Horizontal velocity on the local ground plane below each motor.
fn motor_velocity(at: vec2<f32>) -> vec2<f32> {
  var u = vec2<f32>(0.0);
  let count = u32(sim.step.z);
  for (var i = 0u; i < count; i++) {
    let a = sim.motors[3u * i];
    let b = sim.motors[3u * i + 1u];
    let c = sim.motors[3u * i + 2u];
    let d = at - a.xy;
    u += motor_push(vec3f(d.x, c.x, d.y), vec3f(0, 1, 0), b.xyz, b.w, a.z, a.w, c.y).xz;
  }
  return u;
}

// Advection and forces: the previous step's velocity carried along itself
// (from where the grid's scroll put it), relaxed towards og.Wind's, pushed
// by the motors and stirred; the lean, its rate and the warm-start
// pressure carried by the scroll alone.
@compute @workgroup_size(8, 8, 1)
fn advect(@builtin(global_invocation_id) id: vec3<u32>) {
  let c = vec2<i32>(id.xy);
  let level = i32(id.z);
  if (!inside_grid(c) || level > 1) { return; }
  let i = cell_index(c, level);
  let at = cell_world(vec2<f32>(c), level);
  let sh = sim.shift[level];
  let src = c + sh.xy;
  let dt = sim.step.x;
  let cell = sim.corner[level].z;
  if (sh.z != 0 || !inside_grid(src)) {
    let u = target_velocity();
    let l = lean_of(u, c, level);
    vel_b[i] = vec4<f32>(u, l);
    aux_b[i] = vec4<f32>(0.0);
    // Air scrolled into the grid continues the air beside it.
    let carried = select(sample_carried(vec2f(src), level), vec2f(0.0), sh.z != 0);
    vel_b[cell_index(c, level + 2)] = vec4f(carried, l);
    aux_b[cell_index(c, level + 2)] = vec4f(0.0);
    pressure_b[i] = 0.0;
    return;
  }
  let j = cell_index(src, level);
  let here = vel_a[j];
  let back = vec2<f32>(src) - here.xy * dt / cell;
  var u = sample_velocity(back, level);
  let goal = target_velocity() + motor_velocity(at);
  u += (goal - u) * (1.0 - exp(-dt / WIND_RELAX));
  u += curl_noise(at) * sim.drive.z * sim.drive.x * dt / WIND_RELAX;
  vel_b[i] = vec4<f32>(u, here.zw);
  aux_b[i] = aux_a[j];
  let crown = cell_index(src, level + 2);
  vel_b[cell_index(c, level + 2)] = vec4f(carried_air(back, u, level), vel_a[crown].zw);
  aux_b[cell_index(c, level + 2)] = aux_a[cell_index(src, level + 2)];
  pressure_b[i] = pressure[j];
}

// The velocity at cell `c` less the motors' push there: what the
// projection keeps free of divergence.
fn unforced(c: vec2<i32>, level: i32) -> vec2<f32> {
  let k = clamp_cell(c);
  return vel_b[cell_index(k, level)].xy - motor_velocity(cell_world(vec2<f32>(k), level));
}

// The velocity's divergence (per cell), the solid edges mirrored, less
// the motors' own. The field is a slice of the air near the ground: a
// motor's outflow (an omni blast spreading from its centre, a gust
// fading at a directional's edge) is fed from and lost to the air above,
// a source the projection must keep (Stam, *Stable Fluids*, 1999, §3's
// sources; Ghost of Tsushima's motors push the air outward). Projected
// whole, an omni motor's push cancelled itself and moved nothing.
@compute @workgroup_size(8, 8, 1)
fn divergence_pass(@builtin(global_invocation_id) id: vec3<u32>) {
  let c = vec2<i32>(id.xy);
  let level = i32(id.z);
  if (!inside_grid(c) || level > 1) { return; }
  let l = unforced(c - vec2<i32>(1, 0), level).x;
  let r = unforced(c + vec2<i32>(1, 0), level).x;
  let b = unforced(c - vec2<i32>(0, 1), level).y;
  let t = unforced(c + vec2<i32>(0, 1), level).y;
  let i = cell_index(c, level);
  divergence[i] = 0.5 * (r - l + t - b);
  pressure[i] = select(pressure_b[i], 0.0, sim.shift[level].z != 0);
}

fn jacobi(c: vec2<i32>, level: i32, from_b: bool) -> f32 {
  let ls = cell_index(clamp_cell(c - vec2<i32>(1, 0)), level);
  let rs = cell_index(clamp_cell(c + vec2<i32>(1, 0)), level);
  let bs = cell_index(clamp_cell(c - vec2<i32>(0, 1)), level);
  let ts = cell_index(clamp_cell(c + vec2<i32>(0, 1)), level);
  var sum = 0.0;
  if (from_b) {
    sum = pressure_b[ls] + pressure_b[rs] + pressure_b[bs] + pressure_b[ts];
  } else {
    sum = pressure[ls] + pressure[rs] + pressure[bs] + pressure[ts];
  }
  return (sum - divergence[cell_index(c, level)]) * 0.25;
}

// One Jacobi iteration of the pressure, `pressure` into `pressure_b`.
@compute @workgroup_size(8, 8, 1)
fn jacobi_a(@builtin(global_invocation_id) id: vec3<u32>) {
  let c = vec2<i32>(id.xy);
  let level = i32(id.z);
  if (!inside_grid(c) || level > 1) { return; }
  pressure_b[cell_index(c, level)] = jacobi(c, level, false);
}

// And back.
@compute @workgroup_size(8, 8, 1)
fn jacobi_b(@builtin(global_invocation_id) id: vec3<u32>) {
  let c = vec2<i32>(id.xy);
  let level = i32(id.z);
  if (!inside_grid(c) || level > 1) { return; }
  pressure[cell_index(c, level)] = jacobi(c, level, true);
}

// Projection (the pressure's gradient taken out, leaving swirls rather
// than sources), then the lean's spring stepped towards what the velocity
// leans it by; the state back into `_a` and the lean into `lean_out`.
@compute @workgroup_size(8, 8, 1)
fn project(@builtin(global_invocation_id) id: vec3<u32>) {
  let c = vec2<i32>(id.xy);
  let level = i32(id.z);
  if (!inside_grid(c) || level > 1) { return; }
  let i = cell_index(c, level);
  let pl = pressure[cell_index(clamp_cell(c - vec2<i32>(1, 0)), level)];
  let pr = pressure[cell_index(clamp_cell(c + vec2<i32>(1, 0)), level)];
  let pb = pressure[cell_index(clamp_cell(c - vec2<i32>(0, 1)), level)];
  let pt = pressure[cell_index(clamp_cell(c + vec2<i32>(0, 1)), level)];
  let v = vel_b[i];
  let u = v.xy - 0.5 * vec2<f32>(pr - pl, pt - pb);
  let goal = lean_of(u, c, level);
  spring_step(i, u, goal, WIND_SPRING_HZ, WIND_SPRING_DAMPING);
  // A heavy crown filters blade-scale ripples and keeps its momentum
  // through a reversal. Only the fine grid resolves those ripples.
  let crown = cell_index(c, level + 2);
  spring_step(crown, vel_b[crown].xy, goal, 0.62, 0.64);
}

// `held`: what the row keeps beside its lean.
fn spring_step(i: i32, held: vec2f, goal: vec2f, hz: f32, damping: f32) {
  var lean = vel_b[i].zw;
  let omega = 2.0 * PI * hz;
  // Semi-implicit Euler in sub-steps of at most 1/60 s, stable for the
  // spring's frequency.
  let steps = max(ceil(sim.step.x * 60.0), 1.0);
  let h = sim.step.x / steps;
  var rate = aux_b[i].xy;
  for (var k = 0.0; k < steps; k += 1.0) {
    rate += (omega * omega * (goal - lean) - 2.0 * damping * omega * rate) * h;
    lean += rate * h;
  }
  let m = length(lean);
  if (m > WIND_MAX_LEAN) { lean *= WIND_MAX_LEAN / m; }
  vel_a[i] = vec4<f32>(held, lean);
  aux_a[i] = vec4<f32>(rate, aux_a[i].zw);
}

// Only this pass owns the shown lean. Leave it indexed by the old grid:
// previous vertices sample zw with that grid, even across a scroll.
@compute @workgroup_size(8, 8, 1)
fn present(@builtin(global_invocation_id) id: vec3<u32>) {
  let c = vec2<i32>(id.xy);
  let level = i32(id.z);
  show_lean(c, level);
  show_lean(c, level + 2);
  show_air(c, level);
}

// What converging air carries grows denser: the volume a parcel had over
// the one it has, the map's Jacobian.
fn show_air(c: vec2i, level: i32) {
  let d = vec2i(1, 0);
  let span = 2.0 * sim.corner[level].z;
  let x = (air_at(c + d.xy, level) - air_at(c - d.xy, level)) / span;
  let z = (air_at(c + d.yx, level) - air_at(c - d.yx, level)) / span;
  let denser = (1.0 - x.x) * (1.0 - z.y) - x.y * z.x;
  let row = (level + 4) * n_side() + c.y;
  textureStore(lean_out, vec2i(c.x, row), vec4f(air_at(c, level), clamp(denser, 0.05, 4.0), 0.0));
}

fn air_at(c: vec2i, level: i32) -> vec2f {
  return vel_a[cell_index(clamp_cell(c), level + 2)].xy;
}

fn show_lean(c: vec2i, level: i32) {
  let i = cell_index(c, level);
  let shown = mix(vel_b[i].zw, vel_a[i].zw, sim.step.x);
  let previous = select(shown, aux_a[i].zw, sim.step.y > 0.0);
  aux_a[i] = vec4<f32>(aux_a[i].xy, shown);
  textureStore(lean_out, vec2<i32>(c.x, level * n_side() + c.y), vec4<f32>(shown, previous));
}
