// The caustics' grid (systems/water/caustics.rs): the curvature of the drawn surface of the body the frame's caustics
// follow, on a camera-centred grid, read by caustics.wgsl `caustics` on everything under it.
//
// The refracted-area method (Wallace's WebGL Water, the method: light refracted through a curved surface converges or
// spreads, and the irradiance on a receiver is the surface's area over the area its rays cover there; Watt, "Light-water
// interaction using backward beam tracing", SIGGRAPH 1990). Under small slopes a ray through surface point x reaches
// depth d at x + d c ∇h(x), c = 1 - 1/1.33, so the map's Jacobian is I + d c H with H the height's Hessian, and the
// irradiance 1 / |det(I + d c H)|. The Hessian does not depend on the depth, so one grid serves every receiver; the
// shading evaluates the determinant at the receiver's own depth.
//
// The Hessian is the body's slopes differenced across a texel (water_waves.wgsl): a sea's Gerstner waves and its wave
// field's cascades, a lake's or a river's inland field, each wave faded by what a texel holds of it, each cascade read
// at the mip whose texel is the grid's. The open water's (the seabed's shoaling is left out). Prepended by the library
// and water_waves.wgsl.

struct CausticBlock {
  waves: WavesBlock,
  // xy the grid's texel (0, 0) centre in the frame's xz, z its texel (m), w its texels along an edge.
  grid: vec4<f32>,
};

@group(0) @binding(0) var<uniform> water: CausticBlock;
@group(0) @binding(1) var water_waves: texture_2d_array<f32>;
@group(0) @binding(2) var water_repeat: sampler;
// Per texel the Hessian (xx, zz, xz) as caustics.wgsl `caustic_h` reads it.
@group(0) @binding(3) var<storage, read_write> hessian: array<u32>;

// The seabed under a point, for water_waves.wgsl: the open water's (none).
struct ShoreSample {
  depth: f32,
  distance: f32,
  gradient: vec2<f32>,
  on: bool,
  inside: f32,
};

fn shore_at(p: vec2<f32>) -> ShoreSample {
  return ShoreSample(1e4, 1e4, vec2<f32>(0.0), false, 0.0);
}

const CAUSTIC_H: f32 = 8.0;

fn word(h: f32) -> u32 {
  let s = sign(h) * sqrt(min(abs(h) / CAUSTIC_H, 1.0));
  return u32(round(s * 511.0 + 511.0));
}

// The body's slope (∂h/∂x, ∂h/∂z) at frame point p as a texel of the grid holds it.
fn caustic_slope(p: vec2<f32>) -> vec2<f32> {
  let ts = water.grid.z;
  let gx = vec2<f32>(ts, 0.0);
  let gy = vec2<f32>(0.0, ts);
  let w = wave_add(gerstner_surface(p, gx, gy, OPEN_SEA), field_surface(p, gx, gy, water.waves.head.w, OPEN_SEA));
  return w.s;
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let n = u32(water.grid.w);
  if (id.x >= n || id.y >= n) { return; }
  let ts = water.grid.z;
  let p = water.grid.xy + vec2<f32>(id.xy) * ts;
  let dx = caustic_slope(p + vec2<f32>(ts, 0.0)) - caustic_slope(p - vec2<f32>(ts, 0.0));
  let dz = caustic_slope(p + vec2<f32>(0.0, ts)) - caustic_slope(p - vec2<f32>(0.0, ts));
  let hxx = dx.x / (2.0 * ts);
  let hzz = dz.y / (2.0 * ts);
  let hxz = 0.25 * (dx.y + dz.x) / ts;
  hessian[id.y * n + id.x] = word(hxx) | (word(hzz) << 10u) | (word(hxz) << 20u);
}
