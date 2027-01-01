// Shared particle types and curve utilities (`ParticleViewGpu`, `ParticleState`).
// Prepended after noise.wgsl by particle sim, draw, sprites and compaction shaders.

struct ParticleView {
  view_proj: mat4x4<f32>,  // unjittered (collision)
  cam_pos: vec4<f32>,      // w: 1 orthographic
  cam_forward: vec4<f32>,  // w: the depth of the box the sun's view holds (puff_depth.rs; 0: a camera's)
  cam_right: vec4<f32>,    // w: how near the glass stands that the pass draws behind (m of view depth), else 0
  cam_up: vec4<f32>,       // w: 1 where scene_depth holds all a puff could stand before (particle_billboard.wgsl)
  screen: vec4<f32>,       // w, h, 1/w, 1/h
};

struct Particle {
  pos_age: vec4<f32>,
  vel_life: vec4<f32>,
  misc: vec4<f32>,         // start size, start rotation, angular velocity, random
};

// The level way a falling blade of random value `random` keeps to, `up` metres
// over its emitter (`heading` in particles/blade.rs).
fn blade_heading(random: f32, up: f32) -> vec3<f32> {
  let a = radians(360.0) * fract(random * 43.758) + 0.35 * up;
  return vec3<f32>(cos(a), 0.0, sin(a));
}

// Where the distant rain is drawn (m from the eye).
const RAIN_NEAR: f32 = 7.0;
const RAIN_FAR: f32 = 92.0;
// How far a distant rain particle's drops lie from it at most (m, along
// each axis): past the metres between the particles drawn in all but the
// lightest rain, so no group of drops shows.
const RAIN_SCATTER: f32 = 4.0;
// The drops of a distant rain particle (og-render-data `drops`).
const RAIN_DROPS: u32 = 10u;
// The least of a pixel a distant streak covers: below it the eye sees the
// rain's sum alone, and fewer streaks, each as much wider, make the same.
const RAIN_FAINT: f32 = 0.1;

// Of the distant rain particles `width` metres wide and `depth` into the
// view, where a metre spans `lens` pixels at depth 1, the share drawn, each
// as much wider: so many hide as much. A longer lens or a finer screen
// parts the streaks, and draws more.
fn rain_kept(depth: f32, lens: f32, width: f32) -> f32 {
  return clamp(width * lens / (RAIN_FAINT * max(depth, RAIN_NEAR)), 0.1, 1.0);
}

// Whether a distant rain particle is of that share.
fn rain_drawn(p: Particle, kept: f32) -> bool {
  let h = bitcast<u32>(p.misc.w) * 747796405u;
  return f32((h ^ (h >> 15u)) & 0xffffffu) < kept * 16777216.0;
}

fn key4(a: array<vec4<f32>, 2>, i: u32) -> f32 {
  let v = a[i / 4u];
  let j = i % 4u;
  if (j == 0u) { return v.x; }
  if (j == 1u) { return v.y; }
  if (j == 2u) { return v.z; }
  return v.w;
}

// A curve over life (keys `ts`, `vs`, `n` of them) at `t`.
fn curve_at(ts: array<vec4<f32>, 2>, vs: array<vec4<f32>, 2>, n: u32, t: f32) -> f32 {
  var v = key4(vs, 0u);
  for (var i = 1u; i < n; i++) {
    let t0 = key4(ts, i - 1u);
    let t1 = key4(ts, i);
    if (t >= t1) {
      v = key4(vs, i);
    } else if (t > t0) {
      v = mix(key4(vs, i - 1u), key4(vs, i), (t - t0) / max(t1 - t0, 1e-6));
      break;
    } else {
      break;
    }
  }
  return v;
}

// The area under a curve from 0 to `t` (Curve::integral in particles.rs).
fn curve_integral(ts: array<vec4<f32>, 2>, vs: array<vec4<f32>, 2>, n: u32, t: f32) -> f32 {
  if (n == 0u) { return t; }
  var area = 0.0;
  var pt = 0.0;
  var pv = key4(vs, 0u);
  for (var i = 0u; i < n; i++) {
    let kt = key4(ts, i);
    let kv = key4(vs, i);
    if (kt <= pt) {
      pv = kv;
      continue;
    }
    if (t <= kt) {
      let f = max((t - pt) / (kt - pt), 0.0);
      let v = pv + (kv - pv) * f;
      return area + max(t - pt, 0.0) * (pv + v) * 0.5;
    }
    area += (kt - pt) * (pv + kv) * 0.5;
    pt = kt;
    pv = kv;
  }
  return area + max(t - pt, 0.0) * pv;
}

// A colour curve over life (keys `ts`, `vs`, `n` of them) at `t`.
fn color_at(ts: array<vec4<f32>, 2>, vs: array<vec4<f32>, 8>, n: u32, t: f32) -> vec4<f32> {
  var v = vs[0];
  for (var i = 1u; i < n; i++) {
    let t0 = key4(ts, i - 1u);
    let t1 = key4(ts, i);
    if (t >= t1) {
      v = vs[i];
    } else if (t > t0) {
      v = mix(vs[i - 1u], vs[i], (t - t0) / max(t1 - t0, 1e-6));
      break;
    } else {
      break;
    }
  }
  return v;
}

// Where a particle's colour sits between the two curves, from its random
// value (`color_share` in og-render-data's cpu.rs).
fn color_share(r: f32) -> f32 {
  return fract(r * 61.0);
}
