// The irradiance field (field.rs): what its sampling (gi_sample.wgsl, after
// frame.wgsl or fxpost.wgsl), the probe GI's trace (gi_trace.wgsl) and its
// blend (gi_blend.wgsl) share. The probe GI is a port of Wicked Engine's
// DDGI (ShaderInterop_DDGI.h, ddgi_raytraceCS.hlsl, ddgi_updateCS.hlsl;
// MIT, Copyright (c) Turánszki János, third_party/wicked-ddgi), itself
// after diharaw's hybrid-rendering (MIT) and Majercik et al., "Dynamic
// Diffuse Global Illumination with Ray-Traced Irradiance Fields" (JCGT
// 2019).
//
// The field lives in probe_data (frame binding 8), its header's first
// rows describing it:
//   row 0: x entries in use (0: none), z the normal bias and w the view
//          bias (in spacings)
//   row 1: x how many of the entries are regions (they come first), y the
//          vec4 the coats' table starts at (coat.wgsl; 0: none)
//   per entry e, rows 2 + 3e .. 4 + 3e: (its first cell, spacing), (its
//          probes along x, y, z, its first probe's vec4), (x its first
//          probe's visibility tile; -1: a baked region, whose probes need
//          no visibility test)
// An entry is a grid of probes on the world's cells of its spacing: the
// probe of world cell w sits at w × spacing (plus its relocation offset)
// and is stored at slot w mod counts. A cascade's grid lies ahead of the
// camera (gi_probes.rs `plan`) and scrolls with it without moving what it
// keeps; a region's is fixed over its box, one cell past it on every side.
// A probe's record (GI_RECORD vec4):
//   0: its state: xyz its offset (spacings), w its key (+ active, - inside
//      geometry, 0 never traced): which world cell the slot holds now
//   1..4: its irradiance over π, `[c1.x, c1.y, c1.z, c0]` per channel
// A live probe's visibility is its normalized distance moments (mean/range,
// (mean/range)²) on a GI_MOMENTS² octahedral map, in its tile of the
// moments atlas (frame binding 4, field_moments.rs): GI_TILE texels a side,
// the map inside a border of one texel that repeats it folded over the
// octahedron's edges, so a bilinear read near an edge stays in the tile.

const GI_HEADER_AT: u32 = 0u;
// The most entries: regions (field.rs REGIONS) and cascades (CASCADES).
const GI_ENTRIES: u32 = 12u;
// The most slices of a frame's probe GI (gi_probes.rs MAX_SLICES): one an
// entry and the settled probes' refresh.
const GI_SLICES: u32 = GI_ENTRIES + 1u;
const GI_ENTRY_ROWS: u32 = 3u;
const GI_RECORD: u32 = 4u;
const GI_SH_AT: u32 = 1u;
// The moments' map, its tile and the atlas's tiles a row and a layer
// (field_moments.rs).
const GI_MOMENTS: u32 = 8u;
const GI_TILE: u32 = 10u;
const GI_TILES_ROW: u32 = 32u;
const GI_TILES_LAYER: u32 = 1024u;
// Distance map range in probe spacings (matches gi_probes.rs `blend[0]`).
const GI_DEPTH_RANGE: f32 = 1.5;
// The radiance's octahedral texels the blend filters in time (6 × 6).
const GI_RADIANCE: u32 = 6u;

// The texel of an n × n octahedral map that texel (x, y), up to one past
// an edge, stands for: across an edge the map folds over itself, so the
// border texel there repeats the mirrored one (Wicked's
// DDGI_DEPTH_BORDER_OFFSETS, computed instead of stored).
fn gi_oct_wrap(p: vec2<i32>, n: i32) -> vec2<i32> {
  let c = clamp(p, vec2<i32>(0), vec2<i32>(n - 1));
  let out_x = p.x < 0 || p.x >= n;
  let out_y = p.y < 0 || p.y >= n;
  if (out_x && out_y) { return vec2<i32>(n - 1) - c; }
  if (out_x) { return vec2<i32>(c.x, n - 1 - c.y); }
  if (out_y) { return vec2<i32>(n - 1 - c.x, c.y); }
  return p;
}

// Tile `t`'s first texel in its layer (xy) and its layer (z).
fn gi_tile_origin(t: u32) -> vec3<u32> {
  let k = t % GI_TILES_LAYER;
  return vec3<u32>((k % GI_TILES_ROW) * GI_TILE, (k / GI_TILES_ROW) * GI_TILE, t / GI_TILES_LAYER);
}

// The slot of world cell `w` in a grid of `counts` probes, and the key
// that says which of the cells sharing that slot it holds (field.rs
// `slot_and_key`, which writes a baked region's): the cell's wrap count
// along each axis, 8 bits each, plus one (0 is a slot never traced).
fn gi_slot(w: vec3<i32>, counts: vec3<i32>) -> vec3<i32> {
  return ((w % counts) + counts) % counts;
}

fn gi_key(w: vec3<i32>, counts: vec3<i32>) -> f32 {
  let g = ((w - gi_slot(w, counts)) / counts) & vec3<i32>(255);
  return f32(g.x + g.y * 256 + g.z * 65536 + 1);
}

fn gi_flat(s: vec3<i32>, counts: vec3<i32>) -> u32 {
  return u32((s.z * counts.y + s.y) * counts.x + s.x);
}

// Spherical Fibonacci point `i` of `n` (diharaw's gi_ray_trace.rgen, as
// Wicked's ddgi_raytraceCS), turned by the frame's random rotation: the
// directions a probe's rays take this frame. The first GI_FIXED_RAYS are
// not turned, so the relocation reads the same rays every frame; they
// bring no light.
const GI_FIXED_RAYS: u32 = 16u;

fn gi_fibonacci(i: f32, n: f32) -> vec3<f32> {
  let golden = 0.61803398875;
  let phi = 2.0 * PI * fract(i * golden);
  let cos_theta = 1.0 - (2.0 * i + 1.0) / n;
  let sin_theta = sqrt(clamp(1.0 - cos_theta * cos_theta, 0.0, 1.0));
  return vec3<f32>(cos(phi) * sin_theta, sin(phi) * sin_theta, cos_theta);
}

fn gi_ray_dir(i: u32, n: u32, rotation: mat3x3<f32>) -> vec3<f32> {
  if (i < GI_FIXED_RAYS) { return gi_fibonacci(f32(i), f32(GI_FIXED_RAYS)); }
  return normalize(rotation * gi_fibonacci(f32(i - GI_FIXED_RAYS), f32(n - GI_FIXED_RAYS)));
}
