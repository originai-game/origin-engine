// The clipmap's displacement, once a frame per body drawn as the clipmap (waves/clipmap.rs): every grid point of its
// levels, its waves now and a frame earlier (water_waves.wgsl clip_point), into the layers the vertices read
// (water_clipmap.wgsl), so the prepass, the frame and the probe faces each read a point's waves instead of summing them
// at each of the triangles that share it. Prepended by the library and water_waves.wgsl.

struct FillBlock {
  waves: WavesBlock,
  // The seabed (the sea's form map): xy texel (0, 0)'s centre (frame xz), z its texel (m), w 1 with one.
  seabed: vec4<f32>,
  // x, y: its texels along x and z; z: the first level filled (the body's nearest drawn), w unused.
  extent: vec4<f32>,
};

@group(0) @binding(0) var<uniform> water: FillBlock;
@group(0) @binding(1) var water_waves: texture_2d_array<f32>;
@group(0) @binding(2) var water_repeat: sampler;
// The seabed's texels: depth, signed distance to the waterline, the distance's gradient (og_env::shore).
@group(0) @binding(3) var seabed: texture_2d<f32>;
@group(0) @binding(4) var clip_out: texture_storage_2d_array<rgba32float, write>;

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
  if (water.seabed.w < 0.5) { return off; }
  let g = (p - water.seabed.xy) / water.seabed.z;
  if (any(g < vec2<f32>(0.0)) || any(g > water.extent.xy - 1.0)) { return off; }
  let size = vec2<i32>(water.extent.xy);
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

@compute @workgroup_size(8, 8, 1)
fn fill(@builtin(global_invocation_id) id: vec3<u32>) {
  let s = u32(water.waves.clip.y);
  let level = u32(water.extent.z) + id.z;
  if (id.x > s || id.y > s || level >= u32(water.waves.clip.x)) { return; }
  let half = f32(s) * 0.5;
  let g = vec2<f32>(id.xy) - half;
  // A point more than a cell inside the square of the level inside this one is under no cell of this level.
  if (level > 0u) {
    let lv = water.waves.levels[level];
    let inner = water.waves.levels[level - 1u];
    if (all(abs(lv.xy + g * lv.z - inner.xy) < vec2<f32>((half * 0.5 - 1.0) * lv.z))) { return; }
  }
  let w = clip_point(level, g);
  textureStore(clip_out, id.xy, 2u * level, vec4<f32>(w.d, 0.0));
  textureStore(clip_out, id.xy, 2u * level + 1u, vec4<f32>(w.d_prev, 0.0));
}
