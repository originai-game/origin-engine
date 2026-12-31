// The tiles of a planar reflection the water in view reads (systems/water/mirror_tiles.rs): each pixel of the water's
// prepass marks those its taps fall in, by the same rule the surface reads them by (water_planar.wgsl). Prepended
// by fxpost_uniform.wgsl and water_planar.wgsl.

struct MirrorTiles {
  // The mirror's size and the tiles in a row.
  size: vec2<u32>,
  row: u32,
  used: atomic<u32>,
  marked: array<atomic<u32>>,
};

@group(0) @binding(0) var<uniform> fxp: FxPost;
@group(0) @binding(1) var tex_depth: texture_2d<f32>;
@group(0) @binding(2) var tex_under: texture_2d<f32>;
@group(0) @binding(3) var tex_gbuffer: texture_2d<f32>;
@group(0) @binding(4) var<storage, read_write> tiles: MirrorTiles;

// A tile's side (mirror pixels); mirror_tiles.rs `TILE` and water_mirror_cut.wgsl hold the same.
const TILE: f32 = 8.0;

fn screen_of(at: vec2<i32>) -> vec2f {
  return (vec2f(at) + 0.5) * fxp.screen.zw;
}

// Where the water's pixel `at` reads the mirror, and its distance; that below 0 where the pixel shows no water.
fn mirror_read(at: vec2<i32>) -> vec3f {
  let size = vec2<i32>(textureDimensions(tex_depth));
  if (any(at < vec2<i32>(0)) || any(at >= size)) { return vec3f(-1.0); }
  let d = textureLoad(tex_depth, at, 0).r;
  if (d == textureLoad(tex_under, at, 0).r) { return vec3f(-1.0); }
  let n = oct_decode(textureLoad(tex_gbuffer, at, 0).xy);
  let slope = -n.xz / select(min(n.y, -1e-3), max(n.y, 1e-3), n.y >= 0.0);
  let uv = screen_of(at);
  let dist = length(view_point(fxp.inv_proj, uv, d));
  return vec3f(planar_uv(uv, slope, dist), dist);
}

@compute @workgroup_size(8, 8)
fn cs_mark(@builtin(global_invocation_id) id: vec3<u32>) {
  let at = vec2<i32>(id.xy);
  let here = mirror_read(at);
  if (here.z < 0.0) { return; }
  // Match MirrorPass's batch limit. An unbounded count can stall the driver.
  if (atomicLoad(&tiles.used) == 0u) { atomicStore(&tiles.used, 256u); }
  // The derivatives the surface takes across its two by two pixels; beside dry ones, a level surface's.
  let side = 1 - 2 * (at & vec2<i32>(1));
  let across = mirror_read(at + vec2<i32>(side.x, 0));
  let down = mirror_read(at + vec2<i32>(0, side.y));
  let dx = select(vec2f(-fxp.screen.z, 0.0), (across.xy - here.xy) * f32(side.x), across.z >= 0.0);
  let dy = select(vec2f(0.0, fxp.screen.w), (down.xy - here.xy) * f32(side.y), down.z >= 0.0);
  let size = vec2f(tiles.size);
  // Round a tap: the texels it blends, and how far off the prepass's half-float normal puts it.
  let margin = 2.0 + size * (0.012 / max(here.z, 1.0));
  let uv = screen_of(at);
  let packed = textureLoad(tex_depth, at, 0).rg;
  let up = fxp.view[1];
  let toward = -normalize(view_point(fxp.inv_proj, uv, packed.r));
  let rough = 1.0 - (packed.g - 256.0 * floor(packed.g / 256.0)) / 255.0;
  let spread = mirror_spread(vec2f(at), rough, dot(toward, up.xyz), 0.5 * (fxp.proj * up).xy, fxp.jitter.z);
  let count = mirror_taps(spread);
  for (var i = 0; i < count; i++) {
    let p = mirror_tap(uv, here.xy, dx, dy, spread, i, count) * size;
    let lo = vec2<u32>(clamp(p - margin, vec2f(0.0), size - 1.0) / TILE);
    let hi = vec2<u32>(clamp(p + margin, vec2f(0.0), size - 1.0) / TILE);
    for (var y = lo.y; y <= hi.y; y++) {
      for (var x = lo.x; x <= hi.x; x++) {
        let t = y * tiles.row + x;
        if (atomicLoad(&tiles.marked[t]) == 0u) { atomicStore(&tiles.marked[t], 1u); }
      }
    }
  }
}
