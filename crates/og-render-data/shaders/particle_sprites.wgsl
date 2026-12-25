// Sprite-mode particles simulated in compute, as the 2D batch draws them:
// one instance per live slot of the system's slab in `particles_pool`
// (`SpriteInstance` in sprites.rs, written word by word: 31 words), sized,
// coloured, turned (or aligned along velocity), hue-shifted and framed as the
// CPU path does, at the frame's instant (`drawn_particle`); a dead or not yet
// born slot an empty quad. Prepended by LIBRARY_WGSL,
// particle_common.wgsl and particle_draw_common.wgsl.

struct SpriteParams {
  first: u32,          // the range's first instance
  max: u32,            // live slots in this range (r0.len + r1.len)
  frames: u32,         // the sheet's frames (an array emitter's: the array's)
  columns: u32,
  rows: u32,
  array: u32,          // 1: an array emitter (the frame is the layer)
  soft: u32,           // 1: the soft dot's round edge
  particle_base: u32,  // slot offset in particles_pool
  r0_start: u32,       // first live range start inside system slab
  r0_len: u32,         // first live range length
  r1_start: u32,       // second live range start (wrapped tail)
  dispatch_x: u32,     // workgroups in X for 2D dispatch
  z: f32,              // the system's z (the sprite order's)
  glow: f32,
  lit: f32,            // the light map its instances take
  grid: f32,           // the side of the pixels it moves by; 0: none
};

@group(0) @binding(0) var<uniform> emitter: EmitterDraw;
@group(0) @binding(1) var<storage, read> particles: array<Particle>;
@group(0) @binding(2) var<uniform> params: SpriteParams;
@group(0) @binding(3) var<storage, read_write> instances: array<u32>;

const WORDS: u32 = 31u;
// The flash bytes of an instance without one (rgb 255, a 0: NO_FLASH).
const NO_FLASH: u32 = 0x00ffffffu;

fn put(at: u32, v: vec4<f32>) {
  instances[at] = bitcast<u32>(v.x);
  instances[at + 1u] = bitcast<u32>(v.y);
  instances[at + 2u] = bitcast<u32>(v.z);
  instances[at + 3u] = bitcast<u32>(v.w);
}

@compute @workgroup_size(64)
fn expand(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
  let i = (wid.x + wid.y * params.dispatch_x) * 64u + lid.x;
  if (i >= params.max) { return; }
  let slot = select(params.r1_start + (i - params.r0_len), params.r0_start + i, i < params.r0_len);
  let p = particles[params.particle_base + slot];
  let at = (params.first + i) * WORDS;
  let d = drawn_particle(p.pos_age, p.vel_life);
  let age = d.age;
  let alive = d.alive;
  let t = clamp(age / max(p.vel_life.w, 1e-6), 0.0, 1.0);
  var size = particle_size(p.misc.x, t);
  var color = color_curve(t, p.misc.w) * emitter.color;
  if (emitter.counts2.y != 0.0) {
    color = vec4<f32>(hue_rotate(color.rgb, emitter.counts2.y), color.a);
  }
  var pos = d.pos;
  var vel = p.vel_life.xyz;
  if (emitter.sheet2.w > 0.5) {
    pos = (emitter.transform * vec4<f32>(pos, 1.0)).xyz;
    vel = (emitter.transform * vec4<f32>(vel, 0.0)).xyz;
  }
  var rotation = particle_rotation(p.misc, age, p.vel_life.w, t);
  if (u32(emitter.render.x + 0.5) == 1u) {
    let speed = length(vel.xy);
    if (speed > 1e-4) {
      size.y += speed * abs(emitter.render.y);
      rotation = atan2(-vel.x, vel.y);
    }
  }
  if (!alive) {
    size = vec2<f32>(0.0);
    color = vec4<f32>(0.0);
  }
  let frames = max(params.frames, 1u);
  let mode = u32(emitter.sheet.w);
  var frame = 0u;
  if (mode == 1u) {
    let cycles = max(emitter.sheet2.x, 0.0);
    let total = max(cycles * f32(frames), 1.0);
    let played = clamp(t * cycles * f32(frames), 0.0, max(total - 1e-4, 0.0));
    frame = u32(played) % frames;
  }
  if (mode == 2u) { frame = u32(age * max(emitter.sheet2.x, 0.0)) % frames; }
  if (mode == 3u) { frame = min(u32(p.misc.w * f32(frames)), frames - 1u); }
  var uv = vec4<f32>(0.0, 0.0, 1.0, 1.0);
  var layer = 0u;
  if (params.array == 1u) {
    layer = frame;
  } else {
    let du = 1.0 / f32(params.columns);
    let dv = 1.0 / f32(params.rows);
    let col = f32(frame % params.columns);
    let row = f32(frame / params.columns);
    uv = vec4<f32>(col * du, row * dv, (col + 1.0) * du, (row + 1.0) * dv);
  }
  let anchor = vec2<f32>(0.5, 0.5) + emitter.pivot.xy;
  if (params.grid > 0.0) {
    // Sprite::snap (scene/sprites.rs).
    let corner = select(anchor * size, vec2<f32>(0.0), rotation != 0.0);
    pos = vec3<f32>(round((pos.xy - corner) / params.grid) * params.grid + corner, pos.z);
  }
  put(at, vec4<f32>(pos.x, pos.y, params.z, rotation));
  put(at + 4u, vec4<f32>(size.x, size.y, anchor.x, anchor.y));
  put(at + 8u, uv);
  put(at + 12u, color);
  instances[at + 16u] = NO_FLASH;
  instances[at + 17u] = bitcast<u32>(params.glow);
  instances[at + 18u] = bitcast<u32>(params.lit);
  instances[at + 19u] = bitcast<u32>(f32(params.soft));
  put(at + 20u, vec4<f32>(0.0));
  instances[at + 24u] = layer;
  instances[at + 25u] = 0u;
  put(at + 26u, vec4<f32>(0.0));
  instances[at + 30u] = 0u;
}
