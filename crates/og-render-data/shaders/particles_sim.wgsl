// Batched pooled particle simulation (compute): all active GPU systems share
// one Mega-Pool (`particles_pool`, `trails_pool`, `points_pool`) and simulate
// in merged wave dispatches (`sim_tiles`) — one dispatch per wave across every
// system in the scene. Sub-emitters (`Birth`, `Death`, `Collision`, `Life`)
// run a deterministic count -> scan -> emit sequence in `sub_counters` scratch
// so slot placement and RNG match the CPU path regardless of GPU scheduling.
// Prepended by noise.wgsl, particle_common.wgsl, scene_colliders.wgsl and wind_motor.wgsl.

struct SimDispatch {
  tile_offset: u32,
  tile_count: u32,
  dispatch_x: u32,
  _pad1: u32,
};

struct EmitterSim {
  transform: mat4x4<f32>,        // end-of-tick local -> world (or shift translation)
  prev_transform: mat4x4<f32>,   // start-of-tick local -> world (for sub-tick spawn lerp)
  shape: vec4<f32>,              // x: kind (0..5), y: a, z: b, w: 1 when prev_transform active
  shape2: vec4<f32>,             // xyz: box half extents, w: spread (rad)
  ranges0: vec4<f32>,            // lifetime min, max, speed min, max
  ranges1: vec4<f32>,            // size min, max, rotation min, max (rad)
  ranges2: vec4<f32>,            // angular velocity min, max (rad/s), space (0 world, 1 local), dt
  forces: vec4<f32>,             // gravity xyz, drag
  noise: vec4<f32>,              // strength, frequency, scroll, time (s)
  collision: vec4<f32>,          // x: depth on, y: bounce, z: friction, w: colliders on
  noise_origin: array<vec4<f32>, 2>,
  speed_t: array<vec4<f32>, 2>,
  speed_v: array<vec4<f32>, 2>,
  attract: array<vec4<f32>, 4>,
  attract_r: vec4<f32>,
  attract_swirl: vec4<f32>,      // tangential orbital acceleration per attractor
  attract_axis: vec4<f32>,       // xyz: unit up axis for swirl
  field: vec4<f32>,              // x: 0 none, 1 curl, 2 grid; y strength; z freq/size; w scroll/cells
  field_origin: array<vec4<f32>, 2>,
  motion: vec4<f32>,             // xyz: emitter velocity, w: inherit_velocity
  air: vec4<f32>,                // xyz: world wind, w: force_fields share
  wind: vec4<f32>,               // xyz: vortex axis, w: wind share
  counts: vec4<f32>,             // x: speed keys, y: attractors, z: emission share, w: die on hit
  trail: vec4<f32>,              // x: lifetime, y: width share, z: interval, w: first sample index (-1 none)
  spawn: vec4<u32>,              // x: first (low 32), y: count, z: first % max, w: bursts
  distance_count: u32,
  distance_first: f32,
  distance_stride: f32,
  air_base: u32,               // its gusts and motors in force_fields, 0 for neither
  info: vec4<u32>,               // x: max particles, y: seed, z: collider list, w: points_base (vec4 offset)
  pool: vec4<u32>,               // x: particle_base, y: trail_base, z: grid_base, w: trail sample count (or clear counter idx)
  sub_info: vec4<u32>,           // x: sub_base (in sim_tiles), y: sub_count, z: scratch_tile_base, w: scratch_slot_base
};

// Group 0: frame bindings (2 storage buffers: colliders, force_fields).
@group(0) @binding(0) var<uniform> dispatch: SimDispatch;
@group(0) @binding(1) var<uniform> view: ParticleView;
@group(0) @binding(2) var scene_depth: texture_2d<f32>;
@group(0) @binding(3) var scene_gbuffer: texture_2d<f32>;
@group(0) @binding(4) var<storage, read> colliders: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read> force_fields: array<vec4<f32>>;

// Group 1: pooled simulation buffers (6 storage buffers; total = 8, WebGPU Compat limit).
@group(1) @binding(0) var<storage, read> sim_entries: array<EmitterSim>;
// Holds SimTile entries (entry_idx, slot_offset, tile_local_idx, 0) and SubScan jobs,
// followed by packed 4-vec4 SubEmitDesc records.
@group(1) @binding(1) var<storage, read> sim_tiles: array<vec4<u32>>;
@group(1) @binding(2) var<storage, read> points_pool: array<vec4<f32>>;
@group(1) @binding(3) var<storage, read_write> particles_pool: array<Particle>;
@group(1) @binding(4) var<storage, read_write> trails_pool: array<vec4<f32>>;
@group(1) @binding(5) var<storage, read_write> sub_counters: array<atomic<u32>>;

const TRAIL_POINTS: u32 = 8u;
const IMPACT_SPEED: f32 = 0.5;

var<workgroup> wg_prefix: array<u32, 64>;

fn sim_prefix(val: u32, l: u32) -> u32 {
  wg_prefix[l] = val;
  workgroupBarrier();
  for (var stride = 1u; stride < 64u; stride = stride << 1u) {
    var add = 0u;
    if (l >= stride) { add = wg_prefix[l - stride]; }
    workgroupBarrier();
    wg_prefix[l] += add;
    workgroupBarrier();
  }
  return wg_prefix[l];
}

fn rand(seed: u32, n: u32, stream: u32) -> f32 {
  return hash_unit(seed ^ pcg(n + stream * 0x9e3779b9u));
}

fn cone_dir(axis: vec3<f32>, angle: f32, r0: f32, r1: f32) -> vec3<f32> {
  let cos_max = cos(min(angle, PI));
  let cos_t = 1.0 - r0 * (1.0 - cos_max);
  let sin_t = sqrt(max(1.0 - cos_t * cos_t, 0.0));
  let phi = r1 * 2.0 * PI;
  var helper = vec3<f32>(0.0, 1.0, 0.0);
  if (abs(axis.y) >= 0.999) { helper = vec3<f32>(1.0, 0.0, 0.0); }
  let t = normalize(cross(helper, axis));
  let b = cross(axis, t);
  let d = t * (cos(phi) * sin_t) + b * (sin(phi) * sin_t) + axis * cos_t;
  let l = length(d);
  if (l < 1e-20) { return axis; }
  return d / l;
}

struct Sample { pos: vec3<f32>, dir: vec3<f32> };

fn shape_sample(ei: u32, r: vec4<f32>) -> Sample {
  var s: Sample;
  s.pos = vec3<f32>(0.0);
  s.dir = vec3<f32>(0.0, 1.0, 0.0);
  let sh = sim_entries[ei].shape;
  let kind = u32(sh.x);
  if (kind == 1u) {
    let d = cone_dir(vec3<f32>(0.0, 1.0, 0.0), PI, r.x, r.y);
    var k = 1.0;
    if (sh.z < 0.5) { k = pow(r.z, 1.0 / 3.0); }
    s.pos = d * sh.y * k;
    s.dir = d;
  } else if (kind == 2u) {
    s.dir = cone_dir(vec3<f32>(0.0, 1.0, 0.0), sh.y, r.x, r.y);
    let a = r.z * 2.0 * PI;
    let rr = sqrt(r.w) * sh.z;
    s.pos = vec3<f32>(cos(a) * rr, 0.0, sin(a) * rr);
  } else if (kind == 3u) {
    s.pos = (vec3<f32>(r.x, r.y, r.z) * 2.0 - vec3<f32>(1.0)) * sim_entries[ei].shape2.xyz;
  } else if (kind == 4u || kind == 5u) {
    let count = u32(sh.y);
    if (count > 0u) {
      let base = sim_entries[ei].info.w;
      let i = min(u32(r.x * f32(count)), count - 1u);
      s.pos = points_pool[base + i * 2u].xyz;
      s.dir = points_pool[base + i * 2u + 1u].xyz;
    }
  }
  return s;
}

fn spawn(ei: u32, n: u32, k: u32) -> Particle {
  let seed = sim_entries[ei].info.y;
  let r0 = sim_entries[ei].ranges0;
  let r1 = sim_entries[ei].ranges1;
  let r2 = sim_entries[ei].ranges2;
  let life = max(mix(r0.x, r0.y, rand(seed, n, 0u)), 1e-3);
  let speed = mix(r0.z, r0.w, rand(seed, n, 1u));
  let size = mix(r1.x, r1.y, rand(seed, n, 2u));
  let rot = mix(r1.z, r1.w, rand(seed, n, 3u));
  let spin = mix(r2.x, r2.y, rand(seed, n, 4u));
  let s = shape_sample(ei, vec4<f32>(rand(seed, n, 6u), rand(seed, n, 7u), rand(seed, n, 8u), rand(seed, n, 11u)));
  var dir = s.dir;
  let spread = sim_entries[ei].shape2.w;
  if (spread > 0.0) { dir = cone_dir(dir, spread, rand(seed, n, 9u), rand(seed, n, 10u)); }
  let dt = r2.w;
  let bursts = sim_entries[ei].spawn.w;
  var age = 0.0;
  var frac = 1.0;
  let timed_end = sim_entries[ei].spawn.y - sim_entries[ei].distance_count;
  if (k >= timed_end && k >= bursts) {
    frac = min(1.0, sim_entries[ei].distance_first + f32(k - timed_end) * sim_entries[ei].distance_stride);
    age = (1.0 - frac) * dt;
  } else if (k >= bursts) {
    let c = f32(timed_end - bursts);
    let u = (f32(k - bursts) + 0.5) / c;
    age = u * dt;
    frac = 1.0 - u;
  }
  var pos = s.pos;
  var vel = dir * speed;
  if (r2.z < 0.5) {
    // Sub-tick emitter motion interpolation when continuous spawns occur while moving.
    let m = sim_entries[ei].transform;
    if (sim_entries[ei].shape.w > 0.5 && k >= bursts) {
      let pm = sim_entries[ei].prev_transform;
      let p0 = (pm * vec4<f32>(pos, 1.0)).xyz;
      let p1 = (m * vec4<f32>(pos, 1.0)).xyz;
      let v0 = (pm * vec4<f32>(vel, 0.0)).xyz;
      let v1 = (m * vec4<f32>(vel, 0.0)).xyz;
      pos = mix(p0, p1, frac);
      vel = mix(v0, v1, frac) + sim_entries[ei].motion.xyz * sim_entries[ei].motion.w;
    } else {
      pos = (m * vec4<f32>(pos, 1.0)).xyz;
      vel = (m * vec4<f32>(vel, 0.0)).xyz + sim_entries[ei].motion.xyz * sim_entries[ei].motion.w;
    }
  }
  pos += vel * age;
  // What the emission leaves out takes its slot unborn (cpu.rs `spawn`).
  if (rand(seed, n, 15u) >= sim_entries[ei].counts.z) { age = life; }
  var p: Particle;
  p.pos_age = vec4<f32>(pos, age);
  p.vel_life = vec4<f32>(vel, life);
  p.misc = vec4<f32>(size, rot, spin, rand(seed, n, 5u));
  return p;
}

// One of the curl's derivatives: d psi_k / d axis, central differences.
fn curl_d(q: vec3<f32>, whole: vec3<i32>, seed: u32, k: u32, axis: vec3<f32>) -> f32 {
  let h = 0.05;
  let s = seed ^ (0x4444u + k * 0x1111u);
  return (value_noise3_at(q + axis * h, whole, s) - value_noise3_at(q - axis * h, whole, s)) / (2.0 * h);
}

// Curl noise (curl_noise in particles.rs).
fn curl_noise(q: vec3<f32>, whole: vec3<i32>, seed: u32) -> vec3<f32> {
  let x = vec3<f32>(1.0, 0.0, 0.0);
  let y = vec3<f32>(0.0, 1.0, 0.0);
  let z = vec3<f32>(0.0, 0.0, 1.0);
  return vec3<f32>(
    curl_d(q, whole, seed, 2u, y) - curl_d(q, whole, seed, 1u, z),
    curl_d(q, whole, seed, 0u, z) - curl_d(q, whole, seed, 2u, x),
    curl_d(q, whole, seed, 1u, x) - curl_d(q, whole, seed, 0u, y)) * 0.25;
}

fn grid_at(n: i32, base: u32, c: vec3<i32>) -> vec3<f32> {
  let w = ((c % n) + vec3<i32>(n)) % n;
  return points_pool[base + u32((w.z * n + w.y) * n + w.x)].xyz;
}

// A grid field's vector at `g` (cells, tiling), trilinear (grid_sample).
fn grid_sample(ei: u32, g: vec3<f32>) -> vec3<f32> {
  let n = max(i32(sim_entries[ei].field.w), 1);
  let base = sim_entries[ei].pool.z;
  let fl = floor(g);
  let f = g - fl;
  let i = vec3<i32>(fl);
  let x00 = mix(grid_at(n, base, i), grid_at(n, base, i + vec3<i32>(1, 0, 0)), f.x);
  let x10 = mix(grid_at(n, base, i + vec3<i32>(0, 1, 0)), grid_at(n, base, i + vec3<i32>(1, 1, 0)), f.x);
  let x01 = mix(grid_at(n, base, i + vec3<i32>(0, 0, 1)), grid_at(n, base, i + vec3<i32>(1, 0, 1)), f.x);
  let x11 = mix(grid_at(n, base, i + vec3<i32>(0, 1, 1)), grid_at(n, base, i + vec3<i32>(1, 1, 1)), f.x);
  return mix(mix(x00, x10, f.y), mix(x01, x11, f.y), f.z);
}

// The attractors' pull/swirl and the field at `pos` (forces in particles.rs).
fn forces(ei: u32, pos: vec3<f32>) -> vec3<f32> {
  var a = vec3<f32>(0.0);
  let n_att = u32(sim_entries[ei].counts.y);
  let axis = sim_entries[ei].attract_axis.xyz;
  for (var i = 0u; i < n_att; i++) {
    let at = sim_entries[ei].attract[i];
    let d = at.xyz - pos;
    let dist = length(d);
    if (dist < 1e-4) { continue; }
    let r = sim_entries[ei].attract_r[i];
    let falloff = select(1.0 / (1.0 + dist * dist), max(1.0 - dist / r, 0.0), r > 0.0);
    if (at.w != 0.0) {
      a += d * (at.w * falloff / dist);
    }
    let swirl = sim_entries[ei].attract_swirl[i];
    if (swirl != 0.0) {
      let tangent = cross(axis, d);
      let tlen = length(tangent);
      if (tlen > 1e-4) {
        a += tangent * (swirl * falloff / tlen);
      }
    }
  }
  let fld = sim_entries[ei].field;
  let kind = u32(fld.x);
  if (kind == 1u) {
    let q = pos * fld.z + sim_entries[ei].field_origin[1].xyz + vec3<f32>(sim_entries[ei].noise.w * fld.w);
    a += curl_noise(q, vec3<i32>(sim_entries[ei].field_origin[0].xyz), sim_entries[ei].info.y) * fld.y;
  } else if (kind == 2u) {
    let g = pos / fld.z * fld.w + sim_entries[ei].field_origin[1].xyz;
    a += grid_sample(ei, g) * fld.y;
  }
  return a;
}

// `v` turned by the unit quaternion `q`.
fn quat_turn(q: vec4<f32>, v: vec3<f32>) -> vec3<f32> {
  return v + 2.0 * cross(q.xyz, cross(q.xyz, v) + q.w * v);
}

fn unit_or_zero(v: vec3<f32>) -> vec3<f32> {
  let l = length(v);
  return select(vec3<f32>(0.0), v / l, l > 0.0);
}

// The og.ForceFields' acceleration at `p` (og-env's `Forces::at`).
fn force_field_at(p: vec3<f32>) -> vec3<f32> {
  var a = vec3<f32>(0.0);
  let n = u32(force_fields[0].x);
  for (var i = 0u; i < n; i++) {
    let b = 1u + i * 6u;
    let at = force_fields[b].xyz;
    let kind = u32(force_fields[b].w + 0.5);
    let q = force_fields[b + 1u];
    let scale = abs(force_fields[b + 2u].xyz);
    let strength = force_fields[b + 2u].w;
    let dir = force_fields[b + 3u].xyz;
    var weight = 1.0;
    if (force_fields[b + 3u].w > 0.5) {
      let size = force_fields[b + 4u].xyz;
      let radius = force_fields[b + 4u].w;
      let fade = force_fields[b + 5u].x;
      var outside: f32;
      if (radius > 0.0) {
        outside = max(length(p - at) - radius * max(scale.x, max(scale.y, scale.z)), 0.0);
      } else {
        let local = quat_turn(vec4<f32>(-q.xyz, q.w), p - at);
        outside = length(max(abs(local) - abs(size) * scale * 0.5, vec3<f32>(0.0)));
      }
      if (outside > 0.0) {
        weight = select(0.0, max(1.0 - outside / fade, 0.0), fade > 0.0);
      }
    }
    if (weight <= 0.0) { continue; }
    let off = p - at;
    var d = dir;
    if (kind == 1u) {
      d = unit_or_zero(off);
    } else if (kind == 2u) {
      d = cross(dir, unit_or_zero(off - dir * dot(dir, off)));
    }
    a += d * (strength * weight);
  }
  return a;
}

struct StepOut {
  p: Particle,
  impact: bool,
};

// The face of box record `r` a step from `start` came in through: the axis
// it was most outside on, by distance (`hit` in particles/cpu.rs).
fn box_entry_normal(r: u32, start: vec3<f32>) -> vec3<f32> {
  let c = collider_record(r, 1u).xyz;
  let ax = collider_record(r, 2u);
  let ay = collider_record(r, 3u);
  let az = collider_record(r, 4u);
  let d = start - c;
  let q = vec3<f32>(dot(d, ax.xyz), dot(d, ay.xyz), dot(d, az.xyz));
  let out = abs(q) - vec3<f32>(ax.w, ay.w, az.w);
  if (out.x >= out.y && out.x >= out.z) { return ax.xyz * select(-1.0, 1.0, q.x >= 0.0); }
  if (out.y >= out.z) { return ay.xyz * select(-1.0, 1.0, q.y >= 0.0); }
  return az.xyz * select(-1.0, 1.0, q.z >= 0.0);
}

// `SUNK` in particles/cpu.rs.
const SUNK: f32 = 2.0 * MESH_SHELL;

// How far off a face (m) it has to be clear of other solids to lead out.
const CLEAR: f32 = 1e-3;

fn clear_of_colliders(p: vec3<f32>, list: u32) -> bool {
  let l = collider_list(list);
  for (var k = 0u; k < l.x; k++) {
    if (push_collider(bitcast<u32>(collider_word(l.y + k)), p, 0.0).inside) { return false; }
  }
  return true;
}

// Where a particle at `p` inside the collider of record `r` leaves it
// (`exit` in particles/cpu.rs): by the nearest face, or if that is a box's or
// a hull's and leads into another solid, by the nearest within SUNK that is
// clear.
fn exit_collider(r: u32, p: vec3<f32>, list: u32) -> Hit {
  var h = push_collider(r, p, 0.0);
  let head = collider_record(r, 0u);
  let kind = bitcast<u32>(head.x);
  if (!h.inside || (kind != 3u && kind != 6u)) { return h; }
  let m0 = collider_record(r, 1u); let m1 = collider_record(r, 2u); let m2 = collider_record(r, 3u);
  let p4 = vec4<f32>(p, 1.0);
  let l = vec3<f32>(dot(m0, p4), dot(m1, p4), dot(m2, p4));
  let count = select(bitcast<u32>(head.z), 3u, kind == 3u);
  var least = SUNK;
  for (var j = 0u; j < count; j++) {
    var n = vec3<f32>(0.0);
    var deep = 0.0;
    if (kind == 3u) {
      let axis = collider_record(r, 2u + j);
      let q = dot(p - m0.xyz, axis.xyz);
      n = axis.xyz * select(-1.0, 1.0, q >= 0.0);
      deep = axis.w - abs(q);
    } else {
      let at = bitcast<u32>(head.y) + j * 4u;
      let plane = vec4<f32>(collider_word(at), collider_word(at + 1u), collider_word(at + 2u), collider_word(at + 3u));
      let wn = m0.xyz * plane.x + m1.xyz * plane.y + m2.xyz * plane.z;
      let long = max(length(wn), 1e-12);
      n = wn / long;
      deep = (plane.w - dot(plane.xyz, l)) / long;
    }
    if (deep < least && clear_of_colliders(p + n * (deep + CLEAR), list)) {
      least = deep;
      h = Hit(p + n * deep, n, true, true);
    }
  }
  return h;
}

struct Bounce {
  pos: vec3<f32>,
  vel: vec3<f32>,
  // Any inward contact (a particle that dies on a hit dies), and one past IMPACT_SPEED.
  touched: bool,
  impact: bool,
};

// A step from `before` to `pos` at `vel` against the colliders of `list`
// (`collide` in particles/cpu.rs, the contract): the earliest collider the
// segment enters from outside bounces it (one it started inside lets it
// leave, the others still meet it), then it is pushed out of any collider
// it did not start inside. One it has only sunk into meets it where it stands.
fn bounce_off_colliders(list: u32, col: vec4<f32>, start: vec3<f32>, end: vec3<f32>, vel: vec3<f32>, dt: f32) -> Bounce {
  var before = start;
  var pos = end;
  let l = collider_list(list);
  var best_t = 2.0;
  var best_n = vec3<f32>(0.0);
  var hit_any = false;
  for (var k = 0u; k < l.x; k++) {
    let r = bitcast<u32>(collider_word(l.y + k));
    let kind = bitcast<u32>(collider_record(r, 0u).x);
    let sunk = exit_collider(r, before, list);
    if (sunk.inside) {
      let out = sunk.p - before;
      if (dot(out, out) <= SUNK * SUNK) {
        before += out;
        pos += out;
        if (dot(vel, sunk.n) < 0.0 && best_t > 0.0) {
          best_t = 0.0;
          best_n = sunk.n;
          hit_any = true;
        }
      }
      continue;
    }
    var sw = sweep_collider(r, before, pos);
    if (!sw.hit) {
      let h = push_collider(r, pos, 0.0);
      if (h.hit) {
        var n = h.n;
        if (kind == 3u) { n = box_entry_normal(r, before); }
        sw = SweepHit(1.0, n, true);
      }
    }
    if (sw.hit && dot(vel, sw.n) < 0.0 && sw.t < best_t) {
      best_t = sw.t;
      best_n = sw.n;
      hit_any = true;
    }
  }
  if (hit_any) {
    let vn = dot(vel, best_n);
    let normal_part = best_n * vn;
    let v = (vel - normal_part) * (1.0 - col.z) - normal_part * col.y;
    let hit_p = before + (pos - before) * best_t;
    var p = hit_p + v * (dt * (1.0 - best_t));
    let again = push_out(p, 0.0, list);
    if (again.hit) { p = again.p; }
    return Bounce(p, v, true, (-vn) > IMPACT_SPEED);
  }
  return Bounce(pos, vel, false, false);
}

// A world step from `before` to `pos` at `vel` against the depth prepass:
// the surface it went behind, within a thickness, bounces it.
fn bounce_off_depth(col: vec4<f32>, before: vec3<f32>, pos: vec3<f32>, vel: vec3<f32>, dt: f32) -> Bounce {
  let clip = view.view_proj * vec4<f32>(pos, 1.0);
  if (clip.w <= 0.0) { return Bounce(pos, vel, false, false); }
  let ndc = clip.xy / clip.w;
  let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
  if (any(uv < vec2<f32>(0.0)) || any(uv >= vec2<f32>(1.0))) { return Bounce(pos, vel, false, false); }
  let size = vec2<i32>(textureDimensions(scene_depth));
  let px = clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1);
  let surface = textureLoad(scene_depth, px, 0).r;
  let depth = dot(pos - view.cam_pos.xyz, view.cam_forward.xyz);
  let thickness = max(0.25, length(vel) * dt * 2.0);
  if (depth <= surface || depth >= surface + thickness) { return Bounce(pos, vel, false, false); }
  let nrm = oct_decode(textureLoad(scene_gbuffer, px, 0).xy);
  let vn = dot(vel, nrm);
  if (vn >= 0.0) { return Bounce(pos, vel, false, false); }
  let normal_part = nrm * vn;
  let v = (vel - normal_part) * (1.0 - col.z) - normal_part * col.y;
  return Bounce(before + v * dt, v, true, (-vn) > IMPACT_SPEED);
}

// The inverse of an affine `m` (a local space's placement in the world).
fn affine_inverse(m: mat4x4<f32>) -> mat4x4<f32> {
  let a = m[0].xyz;
  let b = m[1].xyz;
  let c = m[2].xyz;
  let r0 = cross(b, c);
  let r1 = cross(c, a);
  let r2 = cross(a, b);
  let inv_det = 1.0 / dot(a, r0);
  let t = m[3].xyz;
  let row0 = r0 * inv_det;
  let row1 = r1 * inv_det;
  let row2 = r2 * inv_det;
  return mat4x4<f32>(
    vec4<f32>(row0.x, row1.x, row2.x, 0.0),
    vec4<f32>(row0.y, row1.y, row2.y, 0.0),
    vec4<f32>(row0.z, row1.z, row2.z, 0.0),
    vec4<f32>(-dot(row0, t), -dot(row1, t), -dot(row2, t), 1.0),
  );
}

// `meet` in particles/cpu.rs: a step in the emitter's space against what it
// collides with, and where that leaves the particle there.
fn meet(ei: u32, before: vec3<f32>, pos: vec3<f32>, vel: vec3<f32>, dt: f32) -> Bounce {
  let col = sim_entries[ei].collision;
  let still = Bounce(pos, vel, false, false);
  if (col.w <= 0.5 && col.x <= 0.5) { return still; }
  let list = sim_entries[ei].info.z;
  if (sim_entries[ei].ranges2.z <= 0.5) {
    if (col.w > 0.5) { return bounce_off_colliders(list, col, before, pos, vel, dt); }
    return bounce_off_depth(col, before, pos, vel, dt);
  }
  // A local-space particle meets what it is drawn among, in the world (a
  // space folded flat is drawn nowhere: nothing to meet).
  let m = sim_entries[ei].transform;
  if (determinant(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz)) == 0.0) { return still; }
  let w_before = (m * vec4<f32>(before, 1.0)).xyz;
  let w_pos = (m * vec4<f32>(pos, 1.0)).xyz;
  let w_vel = (m * vec4<f32>(vel, 0.0)).xyz;
  var b = still;
  if (col.w > 0.5) {
    b = bounce_off_colliders(list, col, w_before, w_pos, w_vel, dt);
  } else {
    b = bounce_off_depth(col, w_before, w_pos, w_vel, dt);
  }
  if (!b.touched && all(b.pos == w_pos)) { return still; }
  let back = affine_inverse(m);
  return Bounce((back * vec4<f32>(b.pos, 1.0)).xyz, (back * vec4<f32>(b.vel, 0.0)).xyz, b.touched, b.impact);
}

// `arrive` in particles/cpu.rs: what a particle met on the way it has come
// since it was born within the step.
fn arrive(ei: u32, p: Particle) -> StepOut {
  let age = p.pos_age.w;
  let vel = p.vel_life.xyz;
  let b = meet(ei, p.pos_age.xyz - vel * age, p.pos_age.xyz, vel, age);
  var o = p;
  o.pos_age = vec4<f32>(b.pos, select(age, p.vel_life.w, b.touched && sim_entries[ei].counts.w > 0.5));
  o.vel_life = vec4<f32>(b.vel, p.vel_life.w);
  return StepOut(o, b.impact);
}

fn integrate(ei: u32, p: Particle) -> StepOut {
  let dt = sim_entries[ei].ranges2.w;
  var pos = p.pos_age.xyz;
  var vel = p.vel_life.xyz;
  vel += sim_entries[ei].forces.xyz * dt;
  let push = sim_entries[ei].air.w;
  if (push != 0.0) {
    vel += force_field_at(pos) * (push * dt);
  }
  let ns = sim_entries[ei].noise;
  if (ns.x != 0.0) {
    let seed = sim_entries[ei].info.y;
    let w = vec3<i32>(sim_entries[ei].noise_origin[0].xyz);
    let q = pos * ns.y + sim_entries[ei].noise_origin[1].xyz + vec3<f32>(ns.w * ns.z);
    let n = vec3<f32>(value_noise3_at(q, w, seed ^ 0x1111u), value_noise3_at(q, w, seed ^ 0x2222u), value_noise3_at(q, w, seed ^ 0x3333u)) * 2.0 - vec3<f32>(1.0);
    vel += n * ns.x * dt;
  }
  vel += forces(ei, pos) * dt;
  let local = sim_entries[ei].ranges2.z > 0.5;
  let m = sim_entries[ei].transform;
  let flat = local && determinant(mat3x3<f32>(m[0].xyz, m[1].xyz, m[2].xyz)) == 0.0;
  var air = sim_entries[ei].air.xyz;
  let wind = sim_entries[ei].wind;
  if (wind.w > 0.0) {
    let base = sim_entries[ei].air_base;
    if (base != 0u) {
      var world = pos;
      if (local) { world = (m * vec4f(pos, 1.0)).xyz; }
      let gusts = force_fields[base];
      if (gusts.y > 0.0) {
        // The plane the axis stands on (og_env::air `wind_at`).
        let p = world + force_fields[base + 2u].xyz;
        let at = select(p.xz, p.xy, wind.z > 0.5);
        air *= 1.0 + gusts.y * gust_share(force_fields[base + 1u], normalize(air.xz), gusts.z, at);
      }
      let count = u32(gusts.x);
      for (var i = 0u; i < count; i++) {
        let j = base + 3u + 3u * i;
        let centre = force_fields[j];
        let direction = force_fields[j + 1u];
        let push_band = force_fields[j + 2u];
        air += motor_push(world - centre.xyz, wind.xyz, direction.xyz, centre.w, direction.w, push_band.x, push_band.y);
      }
    }
    air *= wind.w;
    if (local && !flat) { air = (affine_inverse(m) * vec4f(air, 0.0)).xyz; }
  }
  vel = air + (vel - air) * (1.0 / (1.0 + max(sim_entries[ei].forces.w, 0.0) * dt));
  let before = pos;
  var speed_scale = 1.0;
  let speed_keys = u32(sim_entries[ei].counts.x);
  if (speed_keys > 0u) {
    let t = clamp(p.pos_age.w / max(p.vel_life.w, 1e-6), 0.0, 1.0);
    speed_scale = curve_at(sim_entries[ei].speed_t, sim_entries[ei].speed_v, speed_keys, t);
  }
  pos += vel * (dt * speed_scale);
  let b = meet(ei, before, pos, vel, dt);
  pos = b.pos;
  vel = b.vel;
  let hit = b.touched;
  let impact = b.impact;
  var o = p;
  o.pos_age = vec4<f32>(pos, select(p.pos_age.w + dt, p.vel_life.w, hit && sim_entries[ei].counts.w > 0.5));
  o.vel_life = vec4<f32>(vel, p.vel_life.w);
  return StepOut(o, impact);
}

// ---------------------------------------------------------------------------
// Deterministic GPU sub-emitters (`Birth`, `Death`, `Collision`, `Life`).
// Each sub-emitter record occupies 4 vec4<u32> elements in `sim_tiles`:
//   d0: (child_entry_idx, counter_idx, trigger, count_or_burst_count)
//   d1: bitcast f32 (inherit_vel, rate, duration, looping)
//   d2: bitcast f32 burst0 (time, count, cycles, interval)
//   d3: bitcast f32 burst1 (time, count, cycles, interval)
// ---------------------------------------------------------------------------

fn child_bursts_in_cycle(b0: vec4<f32>, b1: vec4<f32>, nb: u32, end: f32, dur: f32) -> u32 {
  var n = 0u;
  for (var bi = 0u; bi < nb; bi++) {
    let b = select(b0, b1, bi == 1u);
    let cycles = max(u32(b.z + 0.5), 1u);
    let interval = max(b.w, 0.0);
    let bcount = u32(b.y + 0.5);
    let btime = max(b.x, 0.0);
    for (var ci = 0u; ci < cycles; ci++) {
      let t = btime + f32(ci) * interval;
      if ((t >= dur && dur > 0.0) || t >= end) { break; }
      n += bcount;
    }
  }
  return n;
}

fn child_spawned_before(d1: vec4<f32>, b0: vec4<f32>, b1: vec4<f32>, nb: u32, elapsed: f32) -> u32 {
  let dur = max(d1.z, 1e-6);
  let looping = d1.w > 0.5;
  let end = select(min(elapsed, dur), elapsed, looping);
  if (end <= 0.0) { return 0u; }
  let continuous = u32(floor(max(d1.y, 0.0) * end));
  var bursts = 0u;
  if (looping) {
    let full = u32(floor(end / dur));
    let per_cycle = child_bursts_in_cycle(b0, b1, nb, dur, dur);
    bursts = full * per_cycle + child_bursts_in_cycle(b0, b1, nb, end - f32(full) * dur, dur);
  } else {
    bursts = child_bursts_in_cycle(b0, b1, nb, end, dur);
  }
  return continuous + bursts;
}

// Computes how many children this slot emits for sub-emitter `sk`.
fn sub_emit_count(
  ei: u32,
  sk: u32,
  a0: f32,
  a1: f32,
  born: bool,
  died: bool,
  collided: bool,
) -> u32 {
  let base = sim_entries[ei].sub_info.x + sk * 4u;
  let d0 = sim_tiles[base];
  let trigger = d0.z;
  let count = d0.w;
  if (trigger == 3u) {
    let d1 = bitcast<vec4<f32>>(sim_tiles[base + 1u]);
    let b0 = bitcast<vec4<f32>>(sim_tiles[base + 2u]);
    let b1 = bitcast<vec4<f32>>(sim_tiles[base + 3u]);
    let s0 = child_spawned_before(d1, b0, b1, count, a0);
    let s1 = child_spawned_before(d1, b0, b1, count, a1);
    return select(0u, s1 - s0, s1 > s0);
  }
  let fire = ((trigger == 0u) && born) || ((trigger == 1u) && died) || ((trigger == 2u) && collided);
  return select(0u, count, fire);
}

// Writes child particle `n` deterministically into `cbase + (n % cmax)`,
// matching CPU `spawn_child`'s sequential `c.born` RNG and ring placement.
fn spawn_child_at(child_ei: u32, n: u32, at: vec3<f32>, inherited: vec3<f32>) {
  let cmax = max(sim_entries[child_ei].info.x, 1u);
  let cseed = sim_entries[child_ei].info.y;
  let cbase = sim_entries[child_ei].pool.x;
  let r0 = sim_entries[child_ei].ranges0;
  let r1 = sim_entries[child_ei].ranges1;
  let r2 = sim_entries[child_ei].ranges2;
  let life = max(mix(r0.x, r0.y, rand(cseed, n, 0u)), 1e-3);
  let speed = mix(r0.z, r0.w, rand(cseed, n, 1u));
  let size = mix(r1.x, r1.y, rand(cseed, n, 2u));
  let rot = mix(r1.z, r1.w, rand(cseed, n, 3u));
  let spin = mix(r2.x, r2.y, rand(cseed, n, 4u));
  let s = shape_sample(child_ei, vec4<f32>(rand(cseed, n, 6u), rand(cseed, n, 7u), rand(cseed, n, 8u), rand(cseed, n, 11u)));
  var dir = s.dir;
  let spread = sim_entries[child_ei].shape2.w;
  if (spread > 0.0) { dir = cone_dir(dir, spread, rand(cseed, n, 9u), rand(cseed, n, 10u)); }
  var age = 0.0;
  if (rand(cseed, n, 15u) >= sim_entries[child_ei].counts.z) { age = life; }
  var cp: Particle;
  cp.pos_age = vec4<f32>(at + s.pos, age);
  cp.vel_life = vec4<f32>(dir * speed + inherited, life);
  cp.misc = vec4<f32>(size, rot, spin, rand(cseed, n, 5u));
  particles_pool[cbase + (n % cmax)] = cp;
}

@compute @workgroup_size(64)
fn simulate(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
  let tile_idx = wid.x + wid.y * dispatch.dispatch_x;
  if (tile_idx >= dispatch.tile_count) { return; }
  let tile = sim_tiles[dispatch.tile_offset + tile_idx];
  let ei = tile.x;
  let slot = tile.y + lid.x;
  let max_particles = sim_entries[ei].info.x;
  let sub_count = sim_entries[ei].sub_info.y;
  var emit_counts = array<u32, 4>(0u, 0u, 0u, 0u);

  if (slot < max_particles) {
    let p_idx = sim_entries[ei].pool.x + slot;
    let count = sim_entries[ei].spawn.y;
    let off = (slot + max_particles - sim_entries[ei].spawn.z) % max_particles;
    let trails = sim_entries[ei].trail.x > 0.0;
    let t_base = sim_entries[ei].pool.y;
    if (off < count) {
      let k = off + ((count - 1u - off) / max_particles) * max_particles;
      let pid = sim_entries[ei].spawn.x + k;
      var p = spawn(ei, pid, k);
      let alive = p.pos_age.w < p.vel_life.w;
      let age = p.pos_age.w;
      var impact = false;
      if (alive && age > 0.0) {
        let met = arrive(ei, p);
        p = met.p;
        impact = met.impact;
      }
      particles_pool[p_idx] = p;
      if (trails && alive) {
        for (var i = 0u; i < TRAIL_POINTS; i++) {
          trails_pool[(t_base + slot) * TRAIL_POINTS + i] = vec4<f32>(p.pos_age.xyz, 0.0);
        }
      }
      if (alive && sub_count > 0u) {
        let died = p.pos_age.w >= p.vel_life.w;
        for (var sk = 0u; sk < sub_count; sk++) {
          emit_counts[sk] = sub_emit_count(ei, sk, 0.0, age, true, died, impact);
        }
      }
    } else {
      let p = particles_pool[p_idx];
      if (p.pos_age.w < p.vel_life.w) {
        let before_age = p.pos_age.w;
        let before_pos = p.pos_age.xyz;
        let res = integrate(ei, p);
        let q = res.p;
        particles_pool[p_idx] = q;
        let alive = q.pos_age.w < q.vel_life.w;
        let t_count = sim_entries[ei].pool.w;
        if (trails && (sim_entries[ei].trail.w >= 0.0) && (t_count > 0u) && alive) {
          let first_idx = u32(sim_entries[ei].trail.w);
          for (var s = 0u; s < t_count; s++) {
            let frac = f32(s + 1u) / f32(t_count);
            let pt = mix(before_pos, q.pos_age.xyz, frac);
            trails_pool[(t_base + slot) * TRAIL_POINTS + ((first_idx + s) % TRAIL_POINTS)] = vec4<f32>(pt, 0.0);
          }
        }
        if (sub_count > 0u) {
          // The ages this step lived through: one that died on a hit
          // lived to the hit, not to the end of its lifetime.
          let a1 = min(before_age + sim_entries[ei].ranges2.w, q.vel_life.w);
          let a0 = min(before_age, a1);
          for (var sk = 0u; sk < sub_count; sk++) {
            emit_counts[sk] = sub_emit_count(ei, sk, a0, a1, false, !alive, res.impact);
          }
        }
      }
    }
  }

  // Uniform across the workgroup: record per-slot counts and per-tile sums
  // into `sub_counters` scratch for deterministic prefix-summed emission.
  if (sub_count > 0u) {
    let tile_local = tile.z;
    let num_tiles = (max_particles + 63u) / 64u;
    let tile_base = sim_entries[ei].sub_info.z;
    let slot_base = sim_entries[ei].sub_info.w;
    for (var sk = 0u; sk < sub_count; sk++) {
      let c = emit_counts[sk];
      if (slot < max_particles) {
        atomicStore(&sub_counters[slot_base + sk * max_particles + slot], c);
      }
      sim_prefix(c, lid.x);
      if (lid.x == 0u) {
        atomicStore(&sub_counters[tile_base + sk * num_tiles + tile_local], wg_prefix[63]);
      }
      workgroupBarrier();
    }
  }
}

// Stage 2 of deterministic GPU sub-emitters: one 64-lane workgroup per
// (parent, child) prefix-sums tile counts and advances the child's running counter.
@compute @workgroup_size(64)
fn sub_scan(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
  let job_idx = wid.x + wid.y * dispatch.dispatch_x;
  if (job_idx >= dispatch.tile_count) { return; }
  let job = sim_tiles[dispatch.tile_offset + job_idx];
  let parent_ei = job.x;
  let sk = job.y;
  let num_tiles = job.z;
  let sub_base = sim_entries[parent_ei].sub_info.x;
  let counter_idx = sim_tiles[sub_base + sk * 4u].y;
  let tile_sum_base = sim_entries[parent_ei].sub_info.z + sk * num_tiles;
  let base_born = atomicLoad(&sub_counters[counter_idx]);
  let l = lid.x;
  var running = 0u;
  for (var base = 0u; base < num_tiles; base += 64u) {
    let idx = base + l;
    var c = 0u;
    if (idx < num_tiles) { c = atomicLoad(&sub_counters[tile_sum_base + idx]); }
    let inc = sim_prefix(c, l);
    if (idx < num_tiles) {
      atomicStore(&sub_counters[tile_sum_base + idx], base_born + running + inc - c);
    }
    running += wg_prefix[63];
    workgroupBarrier();
  }
  if (l == 0u) {
    atomicStore(&sub_counters[counter_idx], base_born + running);
  }
}

// Stage 3 of deterministic GPU sub-emitters: spawns each slot's children into
// strictly unique ring indices (skipping any overwritten prefix when wrapping).
@compute @workgroup_size(64)
fn sub_emit(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
  let tile_idx = wid.x + wid.y * dispatch.dispatch_x;
  if (tile_idx >= dispatch.tile_count) { return; }
  let tile = sim_tiles[dispatch.tile_offset + tile_idx];
  let ei = tile.x;
  let slot = tile.y + lid.x;
  let tile_local = tile.z;
  let max_particles = sim_entries[ei].info.x;
  let sub_count = sim_entries[ei].sub_info.y;
  let sub_base = sim_entries[ei].sub_info.x;
  let num_tiles = (max_particles + 63u) / 64u;
  let tile_base = sim_entries[ei].sub_info.z;
  let slot_base = sim_entries[ei].sub_info.w;
  var at = vec3<f32>(0.0);
  var vel = vec3<f32>(0.0);
  if (slot < max_particles) {
    let p = particles_pool[sim_entries[ei].pool.x + slot];
    at = p.pos_age.xyz;
    vel = p.vel_life.xyz;
    if (sim_entries[ei].ranges2.z > 0.5) {
      at = (sim_entries[ei].transform * vec4<f32>(at, 1.0)).xyz;
      vel = (sim_entries[ei].transform * vec4<f32>(vel, 0.0)).xyz;
    }
  }
  for (var sk = 0u; sk < sub_count; sk++) {
    let d0 = sim_tiles[sub_base + sk * 4u];
    let child_ei = d0.x;
    let counter_idx = d0.y;
    var my_count = 0u;
    if (slot < max_particles) {
      my_count = atomicLoad(&sub_counters[slot_base + sk * max_particles + slot]);
    }
    let inc = sim_prefix(my_count, lid.x);
    let my_local_off = inc - my_count;
    let tile_base_n = atomicLoad(&sub_counters[tile_base + sk * num_tiles + tile_local]);
    let end_born = atomicLoad(&sub_counters[counter_idx]);
    if (slot < max_particles && my_count > 0u) {
      let d1 = bitcast<vec4<f32>>(sim_tiles[sub_base + sk * 4u + 1u]);
      let inherited = vel * d1.x;
      let cmax = max(sim_entries[child_ei].info.x, 1u);
      let my_start = tile_base_n + my_local_off;
      let dist_from_end = end_born - my_start;
      let first_em = select(0u, dist_from_end - cmax, dist_from_end > cmax);
      for (var em = first_em; em < my_count; em++) {
        spawn_child_at(child_ei, my_start + em, at, inherited);
      }
    }
    workgroupBarrier();
  }
}

// Empties every slot of reset systems (and resets any child's running counter).
@compute @workgroup_size(64)
fn clear(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
  let tile_idx = wid.x + wid.y * dispatch.dispatch_x;
  if (tile_idx >= dispatch.tile_count) { return; }
  let tile = sim_tiles[dispatch.tile_offset + tile_idx];
  let ei = tile.x;
  let slot = tile.y + lid.x;
  let max_particles = sim_entries[ei].info.x;
  if (slot >= max_particles) { return; }
  var p: Particle;
  p.pos_age = vec4<f32>(0.0);
  p.vel_life = vec4<f32>(0.0);
  p.misc = vec4<f32>(0.0);
  particles_pool[sim_entries[ei].pool.x + slot] = p;
  if (slot == 0u && sim_entries[ei].pool.w != 0xffffffffu) {
    atomicStore(&sub_counters[sim_entries[ei].pool.w], 0u);
  }
}

// Moves every slot by the entry's translation (a move of the render origin).
@compute @workgroup_size(64)
fn shift(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
  let tile_idx = wid.x + wid.y * dispatch.dispatch_x;
  if (tile_idx >= dispatch.tile_count) { return; }
  let tile = sim_tiles[dispatch.tile_offset + tile_idx];
  let ei = tile.x;
  let slot = tile.y + lid.x;
  let max_particles = sim_entries[ei].info.x;
  if (slot >= max_particles) { return; }
  let p_idx = sim_entries[ei].pool.x + slot;
  let delta = sim_entries[ei].transform[3].xyz;
  var p = particles_pool[p_idx];
  p.pos_age = vec4<f32>(p.pos_age.xyz + delta, p.pos_age.w);
  particles_pool[p_idx] = p;
  if (sim_entries[ei].trail.x > 0.0) {
    let t_base = sim_entries[ei].pool.y;
    for (var i = 0u; i < TRAIL_POINTS; i++) {
      let at = (t_base + slot) * TRAIL_POINTS + i;
      trails_pool[at] = vec4<f32>(trails_pool[at].xyz + delta, 0.0);
    }
  }
}
