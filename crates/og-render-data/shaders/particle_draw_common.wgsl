// Draw-only emitter uniform (`EmitterDrawGpu` in particles_gpu/emitter.rs)
// and appearance helpers shared by the draw (particle_draw.wgsl and the
// stages after it) and particle_sprites.wgsl.
// Prepended after particle_common.wgsl.

struct EmitterDraw {
  transform: mat4x4<f32>,        // frame local -> world
  color: vec4<f32>,              // linear tint (system tint applied)
  size_t: array<vec4<f32>, 2>,
  size_v: array<vec4<f32>, 2>,
  height_t: array<vec4<f32>, 2>,
  height_v: array<vec4<f32>, 2>,
  spin_t: array<vec4<f32>, 2>,
  spin_v: array<vec4<f32>, 2>,
  color_t: array<vec4<f32>, 2>,
  color_v: array<vec4<f32>, 8>,
  color2_t: array<vec4<f32>, 2>,
  color2_v: array<vec4<f32>, 8>,
  sheet: vec4<f32>,              // columns, rows, frames, mode (0 off, 1 over life, 2 fps, 3 random)
  sheet2: vec4<f32>,             // x: cycles or fps, y: textured, z: blend frames, w: local space (1 local, 0 world)
  render: vec4<f32>,             // x: align, y: stretch, z: soft distance (below 0: half of each particle's radius), w: 1 to light a medium cheaply (FxBudget::cheap_medium)
  counts: vec4<f32>,             // x: size keys, y: colour keys, z: height keys, w: second colour keys
  counts2: vec4<f32>,            // x: spin keys, y: hue turn (rad), z: trail newest sample age (s), w: size scale (1/sqrt of the quality's thinning)
  look: vec4<f32>,               // its FxLook (fx_look.wgsl: x kind, yzw parameters)
  axis: vec4<f32>,               // xyz: upright/facing axis in emitter space; w: 1 effect mesh billboard
  trail: vec4<f32>,              // x: lifetime, y: width share, z: sample interval, w: newest sample index
  crop: vec4<f32>,               // tight opaque UV cutout [u0, v0, u1, v1] for billboards
  pivot: vec4<f32>,              // xy: quad pivot offset in size units (default 0, 0); z: the drawn instant against the tick in the system's seconds (0 at the tick, below between ticks)
  info: vec4<u32>,               // x: max particles, y: seed, z: sheet directions, w: precipitation
};

// A particle as the frame draws it: its state at the tick, carried back to
// the drawn instant (emitter.pivot.z seconds, 0 at the tick) along its
// velocity, its age with it. Unchanged at the tick.
struct Drawn {
  pos: vec3<f32>,
  age: f32,
  // Living at the tick and born by the drawn instant.
  alive: bool,
};

fn drawn_particle(pos_age: vec4<f32>, vel_life: vec4<f32>) -> Drawn {
  let back = emitter.pivot.z;
  if (back < 0.0) {
    let age = pos_age.w + back;
    return Drawn(pos_age.xyz + vel_life.xyz * back, age, age >= 0.0 && pos_age.w < vel_life.w);
  }
  return Drawn(pos_age.xyz, pos_age.w, pos_age.w < vel_life.w);
}

fn size_curve(t: f32) -> f32 {
  let n = u32(emitter.counts.x);
  return curve_at(array(emitter.size_t[0], emitter.size_t[1]), array(emitter.size_v[0], emitter.size_v[1]), n, t);
}

// A particle's width and height at life `t` from its start size `s`
// (appearance in particles/cpu.rs).
fn particle_size(s: f32, t: f32) -> vec2<f32> {
  let k = s * emitter.counts2.w;
  let w = k * size_curve(t);
  let n = u32(emitter.counts.z);
  if (n == 0u) { return vec2<f32>(w, w); }
  let ts = array(emitter.height_t[0], emitter.height_t[1]);
  let vs = array(emitter.height_v[0], emitter.height_v[1]);
  return vec2<f32>(w, k * curve_at(ts, vs, n, t));
}

// A particle's colour at life `t` with random value `r`: the colour curve,
// or a share of the way to the second one.
fn color_curve(t: f32, r: f32) -> vec4<f32> {
  let first = &emitter.color_v;
  let v = color_at(array(emitter.color_t[0], emitter.color_t[1]),
    array((*first)[0], (*first)[1], (*first)[2], (*first)[3], (*first)[4], (*first)[5], (*first)[6], (*first)[7]),
    u32(emitter.counts.y), t);
  let n2 = u32(emitter.counts.w);
  if (n2 == 0u) { return v; }
  let second = &emitter.color2_v;
  let other = color_at(array(emitter.color2_t[0], emitter.color2_t[1]),
    array((*second)[0], (*second)[1], (*second)[2], (*second)[3], (*second)[4], (*second)[5], (*second)[6], (*second)[7]), n2, t);
  return mix(v, other, color_share(r));
}

// A particle's rotation at age `age` of `life` (t = age / life):
// particle_rotation in particles.rs.
fn particle_rotation(misc: vec4<f32>, age: f32, life: f32, t: f32) -> f32 {
  let n = u32(emitter.counts2.x);
  if (n == 0u) { return misc.y + misc.z * age; }
  let ts = array(emitter.spin_t[0], emitter.spin_t[1]);
  let vs = array(emitter.spin_v[0], emitter.spin_v[1]);
  return misc.y + misc.z * life * curve_integral(ts, vs, n, t);
}
