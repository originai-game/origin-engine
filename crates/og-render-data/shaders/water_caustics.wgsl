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
// at the mip whose texel is the grid's. The open water's (the seabed's shoaling is left out).
//
// After the Hessian's rows, how high the drawn surface stands over its rest level: what decides whether a point is in
// the water at all. On half as many texels an edge, each six of the Hessian's, about the same centre, over the seabed.
// Prepended by the library and water_waves.wgsl.

struct CausticBlock {
  waves: WavesBlock,
  // xy the grid's texel (0, 0) centre in the frame's xz, z its texel (m), w its texels along an edge.
  grid: vec4<f32>,
  // The seabed: xy its texel (0, 0)'s centre (frame xz), z its texel (m).
  seabed: vec4<f32>,
  // xy its texels along x and z (0 without one).
  extent: vec4<f32>,
};

@group(0) @binding(0) var<uniform> water: CausticBlock;
@group(0) @binding(1) var water_waves: texture_2d_array<f32>;
@group(0) @binding(2) var water_repeat: sampler;
// Per texel the Hessian (xx, zz, xz) as caustics.wgsl `caustic_h` reads it.
@group(0) @binding(3) var<storage, read_write> hessian: array<u32>;

// Depth, signed distance to the waterline, the distance's gradient (og_env::shore).
@group(0) @binding(4) var seabed: texture_2d<f32>;

// The seabed under frame point p, bilinear (og_env::shore::Shore::sample, as the surface's own shore_at).
fn shore_at(p: vec2<f32>) -> ShoreSample {
  let g = (p - water.seabed.xy) / max(water.seabed.z, 1e-6);
  if (any(g < vec2<f32>(0.0)) || any(g > water.extent.xy - 1.0)) { return NO_SHORE; }
  let size = vec2<i32>(water.extent.xy);
  let i = clamp(vec2<i32>(floor(g)), vec2<i32>(0), size - 2);
  let f = clamp(g - vec2<f32>(i), vec2<f32>(0.0), vec2<f32>(1.0));
  let a = textureLoad(seabed, i, 0);
  let b = textureLoad(seabed, i + vec2<i32>(1, 0), 0);
  let c = textureLoad(seabed, i + vec2<i32>(0, 1), 0);
  let d = textureLoad(seabed, i + vec2<i32>(1, 1), 0);
  return shore_between(g, vec2<f32>(size), a, b, c, d, f);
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

// The drawn surface's height over its rest level above the frame's xz `at`: of the rest point its waves carry there.
fn surface_over(at: vec2<f32>, cell: f32) -> f32 {
  var rest = at;
  for (var i = 0; i < 3; i++) { rest = at - wave_vertex(rest, cell).d.xz; }
  return wave_vertex(rest, cell).d.y;
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let n = u32(water.grid.w);
  if (id.x >= n || id.y >= n) { return; }
  let ts = water.grid.z;
  let half = n / 2u;
  if (id.x < half / 2u && id.y < half) {
    let wide = 6.0 * ts;
    let first = water.grid.xy - f32(half) / 3.0 * wide;
    let at = first + vec2<f32>(f32(2u * id.x), f32(id.y)) * wide;
    // (Waves down to some two texels long, which the reader's filter holds.)
    let pair = vec2<f32>(surface_over(at, 0.5 * wide), surface_over(at + vec2<f32>(wide, 0.0), 0.5 * wide));
    hessian[n * n + id.y * (half / 2u) + id.x] = pack2x16float(pair);
  }
  let p = water.grid.xy + vec2<f32>(id.xy) * ts;
  let dx = caustic_slope(p + vec2<f32>(ts, 0.0)) - caustic_slope(p - vec2<f32>(ts, 0.0));
  let dz = caustic_slope(p + vec2<f32>(0.0, ts)) - caustic_slope(p - vec2<f32>(0.0, ts));
  let hxx = dx.x / (2.0 * ts);
  let hzz = dz.y / (2.0 * ts);
  let hxz = 0.25 * (dx.y + dz.x) / ts;
  hessian[id.y * n + id.x] = word(hxx) | (word(hzz) << 10u) | (word(hxz) << 20u);
}
