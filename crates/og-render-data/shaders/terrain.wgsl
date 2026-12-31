// Terrain: a height field drawn as a geometry clipmap from a pyramid of
// tiles (terrain_tiles.rs). Every clipmap level is the same grid of quads
// (`level.grid.x` per side) around the camera, each level twice the
// spacing of the one inside it, its centre snapped to twice its spacing
// so its vertices stay on the terrain's grid. A ring level leaves out the
// quads the finer level covers (the index buffer has the four hole
// positions). Near its outer edge a level morphs into the coarser one
// (terrain_local_vertex), so where two levels meet both draw the same
// surface: no cracks and no pops.
//
// Heights come from the tile pyramid: every vertex reads the finest
// resident tile at its point (a tile fading in is mixed with its parent,
// which has fully faded in), so the height is one function of the point
// whichever clipmap level asks and levels meet without cracks. Tiles sit
// in texture-array slots; `table` maps every tile to its slot and fade.
// Pyramid levels are decimations of the field: a coarser tile standing in
// for one that has not arrived agrees with it on its own samples.
// Heights are read as f32 words and filtered here. Shared by the lit, prepass and shadow passes,
// each of which prepends its own group 0.

struct TerrainLayerGpu {
  color: vec4<f32>,     // rgb: tint (linear), w: roughness
  mapping: vec4<f32>,   // x: repeats per metre, y: 1 triplanar, z: normal strength, w: bits (1 albedo map, 2 normal map, 4 the normal map holds x and y alone, 8 surface only, 16 x in red and y in alpha)
  slope: vec4<f32>,     // x: min (deg), y: max (deg), z: fade (deg), w: the albedo's slice of albedo_array
  altitude: vec4<f32>,  // x: min (m), y: max (m), z: fade (m), w: the normal map's slice of normal_array
  offset: vec4<f32>,    // xyz: the layer's uv at the frame's origin, whole repeats dropped (origin.rs), w: displacement (world m)
  look: vec4<f32>,      // x: anti-tiling, y: height contrast, z: cover, w: macro tint
  // The hex-tiling lattice at the frame's origin, per projection plane
  // (xz, zy, xy): xy the origin's place in its skewed cell, zw the
  // origin cell's centre in uv, whole repeats dropped (terrain_layers.wgsl
  // plane_taps); computed in f64 on the CPU so the tiles stay put when
  // the origin moves.
  hex: array<vec4<f32>, 3>,
  hex_base: array<vec4<i32>, 2>,  // the origin cell's ids: xz.xy, zy.xy | xy.xy, -, -
  detail: vec4<f32>,    // xyz: the detail read's uv at the frame's origin, whole repeats dropped, w: its strength (0: none)
  macro_color: vec4<f32>,  // rgb: the colour the macro tint's patches lean towards (macroColor), w: macro relief
  shape: vec4<f32>,     // x: how many times finer than the layer's repeat the detail read is, y: cell variation, z: metres from one bed of its rock to the next (0: none), w: 1 where its texture lies one way
  pressed: vec4<f32>,   // x: how much darker its pressed ground is, y: how slick (terrain_marks.wgsl); z: its image's width over its height
};

struct TerrainUniform {
  model: mat4x4<f32>,   // the terrain's space (its centre at height 0, x and z along its sides) to the world
  normal: mat3x3<f32>,  // normals from the terrain's space to the world (inverse transpose)
  origin: vec4<f32>,    // xyz: the terrain's centre in the world, w: layers
  extent: vec4<f32>,    // xy: size along x and z (m), zw: samples along x and z
  params: vec4<f32>,    // x: height blend, y: 1 with a control map, z: 1 with holes, w: 1 with horizon shadows
  tiles: vec4<f32>,     // x: quads per tile, y: control texels per tile, z: pyramid levels, w: control pages (four layers each, then the tracks')
  displace: vec4<f32>,  // x: the displacement's reach (the terrain's horizontal metres, 0: none), y: world metres per unit of the terrain's y, z: the terrain's y in its horizontal metres, w: lying snow's lift (world m, terrain.rs snow_lift)
  view_proj: mat4x4<f32>,       // unjittered (prepass velocity)
  prev_view_proj: mat4x4<f32>,
  pyramid: array<vec4<f32>, 16>,  // per level: x its first tile, y tiles along x, z along z
  layers: array<TerrainLayerGpu, 16>,
  // RenderQuality.terrain: x the hex-tiling (0 none, 1 pruned to the
  // seams, 2 whole), y the macro relief's octaves, z 1 with detail
  // normals, w the azimuths a stamp's sky is read in (terrain_stamp.wgsl).
  quality: vec4<f32>,
  // The far albedo's read (terrain_far.wgsl): x the layers' mean macro
  // relief, y world metres per unit of the terrain's x and z.
  far: vec2<f32>,
  expose_soil: f32,     // 1: meadow tint only as the ribbons fade out
  damp: f32,            // how damp its open, level ground is, 0 to 1 (og.Terrain moisture)
  water: vec4<f32>,     // x: the standing water's level in the layers' relief (0..1, weather_surface.wgsl weather_flood; 0: none)
  // Its halo past the tiles' slots in `heights` (terrain_tiles/ring.rs): x
  // its first word, y how many samples wide (0: none), z the control
  // channels each of its cells holds (cover_ground.wgsl); w: the first word
  // of the ground laid over the field (`laid_height`; 0: none).
  ring: vec4<u32>,
  // How its roads' ruts are drawn (terrain_tracks.wgsl; TrackLook): x
  // brighter, y smoother, z the depth they are shaded (m), w the loose
  // ground's darkening.
  track: vec4<f32>,
  // x: how far their edges stray, y: how slick soft ground is, z: 1 where
  // the control map's last page is its tracks.
  track_edge: vec4<f32>,
};

// A terrain stamp's draw (terrain.rs TerrainStampDraw; bound as group 2
// by the stamps' passes in terrain_stamp.wgsl and terrain_shadow.wgsl).
struct TerrainStampUniform {
  model: mat4x4<f32>,       // the mesh to the world
  normal: mat3x3<f32>,      // its normals to the world (inverse transpose)
  to_terrain: mat4x4<f32>,  // the world to the terrain's space
  params: vec4<f32>,        // x: blend (m), y: world metres per unit of the terrain's y, z: its layer + 1 past the blend (0: the rules decide; below 0: they do, and what grows on the ground is on all of it), w: metres per strata band of its own layer (0: none; below 0: its vertices carry their beds' colours)
  join: vec4<f32>,          // x: how far from the line it blends with objects that join (m; 0: not at all)
//#hook stamp_aged_uniform
};

// Positions are in grid units of the finest level's spacing from the
// terrain's -x, -z corner: whole numbers, so two levels compute a shared
// vertex bit for bit the same.
struct TerrainLevel {
  center: vec4<f32>,    // xy: the level's centre (grid units), z: grid units per quad, w: level
  grid: vec4<f32>,      // x: quads per side, y: morph start (quads from the camera), z: morph width (0: none)
  camera: vec4<f32>,    // xy: the camera (grid units), z: metres per grid unit
  corners: vec4<f32>,   // xy: the coarser level's centre (grid units), z: this level's first corner in the corner cache, w: the coarser level's (terrain_vertex.wgsl)
};

// Every tile's slot and fade, four to a vector: (slot + 1) * 256 + fade * 255; 0 when not resident.
struct TerrainTable {
  entries: array<vec4<f32>, 1024>,
};

@group(1) @binding(0) var<uniform> terrain: TerrainUniform;
@group(1) @binding(1) var<uniform> level: TerrainLevel;
@group(1) @binding(2) var<storage, read> heights: array<f32>;
@group(1) @binding(3) var terrain_normals: texture_2d_array<f32>;
@group(1) @binding(4) var control_map: texture_2d_array<f32>;
// The layers' maps, packed by the renderer into one array each (pack.rs):
// layer i's slices are its slope.w and altitude.w.
@group(1) @binding(5) var albedo_array: texture_2d_array<f32>;
@group(1) @binding(6) var normal_array: texture_2d_array<f32>;
@group(1) @binding(7) var layer_sampler: sampler;
@group(1) @binding(8) var map_sampler: sampler;
@group(1) @binding(9) var<uniform> table: TerrainTable;

// The -x, -z corner in the terrain's space.
fn terrain_min() -> vec2<f32> {
  return -terrain.extent.xy * 0.5;
}

// The field's sample spacing along x and z.
fn terrain_cell() -> vec2<f32> {
  return terrain.extent.xy / max(terrain.extent.zw - 1.0, vec2<f32>(1.0));
}

// Field-sample coordinates `s` on `lvl`'s grid: every 2^lvl-th sample and
// the last (whose cell may be shorter).
fn level_coord(lvl: u32, s: vec2<f32>) -> vec2<f32> {
  let step = f32(1u << lvl);
  let quads = max(terrain.extent.zw - 1.0, vec2<f32>(1.0));
  let n = ceil(quads / step) + 1.0;
  let last = (n - 2.0) * step;
  let span = max(quads - last, vec2<f32>(1e-6));
  let u = select(s / step, (n - 2.0) + (s - last) / span, s > last);
  return clamp(u, vec2<f32>(0.0), n - 1.0);
}

struct TileRef {
  slot: f32,          // < 0: not resident
  fade: f32,
  tile: vec2<f32>,    // the tile's position on its level
};

fn tile_ref(lvl: u32, u: vec2<f32>) -> TileRef {
  let p = terrain.pyramid[lvl];
  var r: TileRef;
  r.tile = clamp(floor(u / terrain.tiles.x), vec2<f32>(0.0), p.yz - 1.0);
  let i = u32(p.x + r.tile.y * p.y + r.tile.x);
  // Entry i: its vec4, then the lane by masks.
  let w = bitcast<vec4<u32>>(table.entries[i / 4u]);
  let odd = 0u - (i & 1u);
  let lo = w.x ^ ((w.x ^ w.y) & odd);
  let hi = w.z ^ ((w.z ^ w.w) & odd);
  let v = bitcast<f32>(lo ^ ((lo ^ hi) & (0u - ((i >> 1u) & 1u))));
  if (v < 255.5) {
    r.slot = -1.0;
    r.fade = 0.0;
    return r;
  }
  let slot = floor(v / 256.0);
  r.slot = slot - 1.0;
  r.fade = (v - slot * 256.0) / 255.0;
  return r;
}

// The same rows as TerrainLayout::heights_rows: heights, then horizon
// words, then with holes the hole mask's words (three cells a word).
fn height_rows() -> u32 {
  let side = u32(terrain.tiles.x) + 3u;
  let horizon = (u32(terrain.tiles.x) + HORIZON_SPACING - 1u) / HORIZON_SPACING + 1u;
  let holes = select(0u, (side * side + 2u) / 3u, terrain.params.z > 0.5);
  return side + (horizon * horizon * 4u + side - 1u) / side + (holes + side - 1u) / side;
}

fn height_word(p: vec2<i32>, slot: i32) -> f32 {
  let side = u32(terrain.tiles.x) + 3u;
  return heights[(u32(slot) * height_rows() + u32(p.y)) * side + u32(p.x)];
}

// Whether the cell at sample `c` of resident slot `slot` (its tile's
// (tile + 3)² samples, the border included) is cut: its byte of the hole
// mask's words after the horizon's rows (terrain_tiles.rs pack_hole_words).
fn hole_cell(c: vec2<u32>, slot: i32) -> bool {
  let side = u32(terrain.tiles.x) + 3u;
  let horizon = (u32(terrain.tiles.x) + HORIZON_SPACING - 1u) / HORIZON_SPACING + 1u;
  let first = (side + (horizon * horizon * 4u + side - 1u) / side) * side;
  let i = min(c.y, side - 1u) * side + min(c.x, side - 1u);
  let w = u32(heights[u32(slot) * height_rows() * side + first + i / 3u]);
  return ((w >> (8u * (i % 3u))) & 255u) > 127u;
}

// The height at level coordinates `u` from a resident tile: bilinear
// between its four samples (the tile's border holds the neighbours').
fn slot_height(r: TileRef, u: vec2<f32>) -> f32 { return slot_surface(r, u).x; }

// slot_height, and its change over a sample's spacing along x and z there.
fn slot_surface(r: TileRef, u: vec2<f32>) -> vec3<f32> {
  let t = terrain.tiles.x;
  let l = u - r.tile * t + 1.0;
  let i = clamp(floor(l), vec2<f32>(0.0), vec2<f32>(t + 1.0));
  let f = clamp(l - i, vec2<f32>(0.0), vec2<f32>(1.0));
  let a = vec2<i32>(i);
  let b = min(a + 1, vec2<i32>(i32(t) + 2));
  let s = i32(r.slot);
  let h00 = height_word(a, s);
  let h10 = height_word(vec2<i32>(b.x, a.y), s);
  let h01 = height_word(vec2<i32>(a.x, b.y), s);
  let h11 = height_word(b, s);
  let near = mix(h00, h10, f.x);
  let next = mix(h01, h11, f.x);
  return vec3<f32>(mix(near, next, f.y), mix(h10 - h00, h11 - h01, f.y), next - near);
}

// Level-0 triangle height using the same shortest-height-difference diagonal
// split as og_core::math::heightfield_zigzag and scatter_place.wgsl so grass
// roots sit flush on the ground at saddle quads.
fn slot_height_zigzag(r: TileRef, u: vec2<f32>) -> f32 {
  let t = terrain.tiles.x;
  let l = u - r.tile * t + 1.0;
  let i = clamp(floor(l), vec2<f32>(0.0), vec2<f32>(t + 1.0));
  let f = clamp(l - i, vec2<f32>(0.0), vec2<f32>(1.0));
  let a = vec2<i32>(i);
  let b = min(a + 1, vec2<i32>(i32(t) + 2));
  let s = i32(r.slot);
  let h00 = height_word(a, s);
  let h10 = height_word(vec2<i32>(b.x, a.y), s);
  let h01 = height_word(vec2<i32>(a.x, b.y), s);
  let h11 = height_word(b, s);
  if (!(abs(h00 - h11) <= abs(h10 - h01))) {
    if (f.x + f.y <= 1.0) {
      return h00 + (h10 - h00) * f.x + (h01 - h00) * f.y;
    }
    return h11 + (h01 - h11) * (1.0 - f.x) + (h10 - h11) * (1.0 - f.y);
  }
  if (f.y >= f.x) {
    return h00 + (h11 - h01) * f.x + (h01 - h00) * f.y;
  }
  return h00 + (h10 - h00) * f.x + (h11 - h10) * f.y;
}

struct Resident {
  lvl: u32,
  r: TileRef,
  u: vec2<f32>,
};

// The finest resident tile at or above `base` under field coordinates `s`.
fn resident_from(base: u32, s: vec2<f32>) -> Resident {
  let top = u32(terrain.tiles.z) - 1u;
  var o: Resident;
  o.lvl = min(base, top);
  o.u = level_coord(o.lvl, s);
  o.r = tile_ref(o.lvl, o.u);
  loop {
    if (o.r.slot >= 0.0 || o.lvl >= top) { break; }
    o.lvl += 1u;
    o.u = level_coord(o.lvl, s);
    o.r = tile_ref(o.lvl, o.u);
  }
  return o;
}

// The height (in the terrain's space) at field coordinates `s`, read at
// pyramid level `base` or the finest resident level above it.
// The tile and, while it fades in, its parent are read in one loop: one
// copy of the lookup's code (DXC inlines every call).
fn terrain_height_at(base: u32, s: vec2<f32>) -> f32 {
  return terrain_height_from(resident_from(base, s), s);
}

// Level-0 height matching physics/scatter triangulation (`slot_height_zigzag`),
// falling back to bilinear on coarser resident tiles while streaming.
fn terrain_height_zigzag(s: vec2<f32>) -> f32 {
  let first = resident_from(0u, s);
  if (first.r.slot < 0.0) { return 0.0; }
  if (first.lvl > 0u) { return terrain_height_from(first, s); }
  let h = slot_height_zigzag(first.r, first.u);
  let top = u32(terrain.tiles.z) - 1u;
  if (first.r.fade < 1.0 && top > 0u) {
    let parent = resident_from(1u, s);
    if (parent.r.slot >= 0.0) {
      return mix(slot_height(parent.r, parent.u), h, first.r.fade);
    }
  }
  return h;
}

// The ground laid over the field (ground/laid.rs), kept at its samples in
// blocks of this many a side.
const LAID_BLOCK: u32 = 16u;

// At sample `p`: how high it lies (below -1e8: none is near) and how far in
// from its edge that is (m, below 0 past it).
fn laid_sample(p: vec2<u32>) -> vec2<f32> {
  let first = terrain.ring.w;
  let which = p / LAID_BLOCK;
  let block = u32(heights[first + which.y * ((u32(terrain.extent.z) + LAID_BLOCK - 1u) / LAID_BLOCK) + which.x]);
  if (block == 0u) { return vec2<f32>(-1e9, -1.0); }
  let own = p % LAID_BLOCK;
  let at = first + block + 2u * (own.y * LAID_BLOCK + own.x);
  return vec2<f32>(heights[at], heights[at + 1u]);
}

// The ground laid over the field at field coordinates `s`: how high it lies and
// how far in from its edge that is (m); both -1e9 where none is near.
fn laid_at(s: vec2<f32>) -> vec2<f32> {
  if (terrain.ring.w == 0u) { return vec2<f32>(-1e9); }
  let i = clamp(floor(s), vec2<f32>(0.0), terrain.extent.zw - 2.0);
  let f = clamp(s - i, vec2<f32>(0.0), vec2<f32>(1.0));
  var at = vec2<f32>(0.0);
  for (var j = 0u; j < 4u; j++) {
    let c = vec2<u32>(j & 1u, j >> 1u);
    let v = laid_sample(vec2<u32>(i) + c);
    if (v.x < -1e8) { return vec2<f32>(-1e9); }
    let w = select(1.0 - f, f, c == vec2<u32>(1u));
    at += w.x * w.y * v;
  }
  return at;
}

// Whether ground laid over a cut in the field, `at` (`laid_at`), is there. It is
// all the ground there is, and goes on a little past its edge: a strip a cell
// wide has every sample on its edge.
fn laid_over_cut(at: vec2<f32>) -> bool { return at.y > -0.3 * terrain_cell().x; }

// The height of the ground at field coordinates `s`, where the field's is
// `field`: what stands on it stands on what is laid over it.
fn laid_height(s: vec2<f32>, field: f32) -> f32 {
  let at = laid_at(s);
  return select(field, max(field, at.x), at.y > 0.0 || (laid_over_cut(at) && terrain_hole(s)));
}

// Whether there is no ground at field coordinates `s`: the field is cut out,
// and nothing is laid over it.
fn terrain_gone(s: vec2<f32>) -> bool {
  return terrain_hole(s) && !laid_over_cut(laid_at(s));
}

// The height at `s` of what blades stand on.
fn terrain_root_height(s: vec2<f32>) -> f32 {
  return laid_height(s, terrain_height_zigzag(s));
}

// `terrain_height_at` from the resident tile `first` already looked up
// there (a fragment shares one lookup between its reads).
fn terrain_height_from(first: Resident, s: vec2<f32>) -> f32 {
  let top = u32(terrain.tiles.z) - 1u;
  var h = 0.0;
  var fade = 1.0;
  var start = 0u;
  var o = first;
  for (var k = 0u; k < 2u; k++) {
    if (k == 1u) { o = resident_from(start, s); }
    if (o.r.slot < 0.0) { break; }
    let v = slot_height(o.r, o.u);
    if (k == 1u) { h = mix(v, h, fade); break; }
    h = v;
    if (!(o.r.fade < 1.0 && o.lvl < top)) { break; }
    fade = o.r.fade;
    start = o.lvl + 1u;
  }
  return h;
}

// A point of the terrain's space in the world.
fn terrain_world(local: vec3<f32>) -> vec3<f32> {
  return (terrain.model * vec4<f32>(local, 1.0)).xyz;
}

struct TerrainMaps {
  normal: vec3<f32>,    // in the terrain's space
  // The spread of the normals under the texel read (Toksvig: 1 / |mean|
  // - 1, 0 for one sample), which widens the specular lobe.
  variance: f32,
  // The layers' channels, four to a page (1 without a control map, or past its pages).
  control: array<vec4<f32>, 4>,
  // The height there (terrain_height_at), when asked for (else 0).
  height: f32,
  // With the height: how far the drawn face departs from `normal` over a
  // sample's spacing along x and z (the terrain's y).
  bend: vec2<f32>,
};

fn no_control() -> array<vec4<f32>, 4> {
  return array<vec4<f32>, 4>(vec4<f32>(1.0), vec4<f32>(1.0), vec4<f32>(1.0), vec4<f32>(1.0));
}

// A resident tile's normal map and control texels at level coordinates
// `u`; `gx`, `gy` are the field coordinates' screen derivatives.
fn tile_maps(lvl: u32, r: TileRef, u: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> TerrainMaps {
  let t = terrain.tiles.x;
  let step = f32(1u << lvl);
  let l = u - r.tile * t;
  let k = 1.0 / (step * (t + 1.0));
  // terrain_tiles.rs pack_normal: x and z of the mean's direction, its length.
  let texel = textureSampleGrad(terrain_normals, map_sampler, (l + 0.5) / (t + 1.0), i32(r.slot), gx * k, gy * k);
  let xz = texel.rg * 2.0 - 1.0;
  var m: TerrainMaps;
  m.normal = vec3<f32>(xz.x, sqrt(max(1.0 - dot(xz, xz), 0.0)), xz.y);
  m.variance = 1.0 / max(texel.b, 1e-3) - 1.0;
  m.control = no_control();
  m.height = 0.0;
  if (terrain.params.y > 0.5) {
    let c = terrain.tiles.y;
    // Read over a footprint widened by the slope's stretch (1 / the
    // normal's up, at most 5): the map is laid over x and z, and a steep
    // face spans few of its texels, so read as sharply as level ground it
    // streaked down the face in columns.
    let stretch = 1.0 / clamp(m.normal.y, 0.2, 1.0);
    let ck = c / (t * step * (c + 2.0)) * stretch;
    let uv = (l / t * c + 1.0) / (c + 2.0);
    // Page p of slot s is layer s · pages + p; only the pages the layers use.
    let pages = u32(terrain.tiles.w);
    let used = (u32(terrain.origin.w) + 3u) / 4u;
    for (var p = 0u; p < min(pages - u32(terrain.track_edge.z), used); p++) {
      m.control[p] = textureSampleGrad(control_map, map_sampler, uv, i32(r.slot * f32(pages) + f32(p)), gx * ck, gy * ck);
    }
  }
  return m;
}

// The normal (terrain space) and control at field coordinates `s`, from
// the finest resident tile there (mixed with its parent while it fades in).
// The tile and, while it fades in, its parent are read in one loop, as
// terrain_height_at.
fn terrain_maps_at(s: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>) -> TerrainMaps {
  return terrain_maps_from(resident_from(0u, s), s, gx, gy, false);
}

// `terrain_maps_at` from the resident tile `first` already looked up there;
// `with_height` also reads the height, in the same loop (the same tiles and
// fade as terrain_height_from: one parent lookup for both).
fn terrain_maps_from(first: Resident, s: vec2<f32>, gx: vec2<f32>, gy: vec2<f32>, with_height: bool) -> TerrainMaps {
  let top = u32(terrain.tiles.z) - 1u;
  var m: TerrainMaps;
  m.normal = vec3<f32>(0.0, 1.0, 0.0);
  m.variance = 0.0;
  m.control = no_control();
  m.height = 0.0;
  var fade = 1.0;
  var start = 0u;
  var o = first;
  for (var k = 0u; k < 2u; k++) {
    if (k == 1u) { o = resident_from(start, s); }
    if (o.r.slot < 0.0) {
      if (k == 0u) { return m; }
      break;
    }
    var q = tile_maps(o.lvl, o.r, o.u, gx, gy);
    if (with_height) {
      let face = slot_surface(o.r, o.u);
      q.height = face.x;
      q.bend = face.yz + q.normal.xz / max(q.normal.y, 0.05) * terrain_cell() * f32(1u << o.lvl);
    }
    if (k == 1u) {
      m.height = mix(q.height, m.height, fade);
      m.bend = mix(q.bend, m.bend, fade);
      m.normal = mix(q.normal, m.normal, fade);
      m.variance = mix(q.variance, m.variance, fade);
      for (var p = 0u; p < 4u; p++) {
        m.control[p] = mix(q.control[p], m.control[p], fade);
      }
      break;
    }
    m = q;
    if (!(o.r.fade < 1.0 && o.lvl < top)) { break; }
    fade = o.r.fade;
    start = o.lvl + 1u;
  }
  m.normal = normalize(m.normal);
  return m;
}

// The horizon (terrain_tiles.rs HeightPyramid::horizon): per tile, every
// HORIZON_SPACING-th sample of its level, the elevation of the highest
// ground in 8 azimuths (k · 45° from +x towards +z), 12 bits each over
// -90° to 90°, two to a word, the words stored as numbers in the rows
// under the tile's heights.
const HORIZON_SPACING: u32 = 4u;
const HORIZON_WORDS: u32 = 4u;

// One horizon texel's 8 elevations (radians) in a resident tile's slot.
fn horizon_texel(r: TileRef, i: vec2<u32>) -> array<f32, 8> {
  let t = u32(terrain.tiles.x);
  let hs = t + 3u;
  let side = (t + HORIZON_SPACING - 1u) / HORIZON_SPACING + 1u;
  let first = ((min(i.y, side - 1u) * side) + min(i.x, side - 1u)) * HORIZON_WORDS;
  var out: array<f32, 8>;
  for (var w = 0u; w < HORIZON_WORDS; w++) {
    let k = first + w;
    let v = u32(height_word(vec2<i32>(i32(k % hs), i32(hs + k / hs)), i32(r.slot)));
    for (var b = 0u; b < 2u; b++) {
      out[w * 2u + b] = (f32((v >> (12u * b)) & 4095u) / 4095.0 * 2.0 - 1.0) * (0.5 * PI);
    }
  }
  return out;
}

struct Horizon {
  // The elevations, bilinear between the four texels around the point.
  angles: array<f32, 8>,
  // The four texels' deviation from that mix in each azimuth, under the
  // same weights: the bake's uncertainty at the point, which the mix hides.
  // A texel the point leaves behind has no weight left, so it does not jump
  // from one four to the next, as their extremes do.
  spread: array<f32, 8>,
  ok: bool,
};

// The horizon at the resident tile `o` looked up at a point
// (`resident_from`).
fn terrain_horizon_from(o: Resident) -> Horizon {
  var h: Horizon;
  if (o.r.slot < 0.0) { return h; }
  let t = terrain.tiles.x;
  let side = ceil(t / f32(HORIZON_SPACING)) + 1.0;
  let g = clamp((o.u - o.r.tile * t) / t * (side - 1.0), vec2<f32>(0.0), vec2<f32>(side - 1.0));
  let i = vec2<u32>(floor(g));
  let f = g - floor(g);
  // The four texels in one loop (one copy of the unpacking's code).
  var t4: array<array<f32, 8>, 4>;
  for (var j = 0u; j < 4u; j++) {
    t4[j] = horizon_texel(o.r, i + vec2<u32>(j & 1u, j >> 1u));
  }
  let w = vec4<f32>((1.0 - f.x) * (1.0 - f.y), f.x * (1.0 - f.y), (1.0 - f.x) * f.y, f.x * f.y);
  for (var k = 0u; k < 8u; k++) {
    let e = vec4<f32>(t4[0][k], t4[1][k], t4[2][k], t4[3][k]);
    let mean = dot(w, e);
    h.angles[k] = mean;
    h.spread[k] = sqrt(dot(w, (e - mean) * (e - mean)));
  }
  h.ok = true;
  return h;
}

// The horizon's elevation (radians) towards azimuth `phi` (radians from
// +x towards +z), between its two nearest azimuths.
fn horizon_towards(h: Horizon, phi: f32) -> f32 {
  let a = fract(phi / (2.0 * PI)) * 8.0;
  let k = u32(floor(a)) % 8u;
  return mix(h.angles[k], h.angles[(k + 1u) % 8u], fract(a));
}

// The texels' deviation (radians) towards azimuth `phi`, as `horizon_towards`.
fn horizon_spread(h: Horizon, phi: f32) -> f32 {
  let a = fract(phi / (2.0 * PI)) * 8.0;
  let k = u32(floor(a)) % 8u;
  return mix(h.spread[k], h.spread[(k + 1u) % 8u], fract(a));
}

// The sky a point with an up-facing ground sees past its horizon, cosine
// weighted (each azimuth's slice open from its horizon up: cos² of the
// horizon's elevation above the plane), the mean of the 8 slices.
fn horizon_occlusion(h: Horizon) -> f32 {
  var open = 0.0;
  for (var k = 0u; k < 8u; k++) {
    let e = max(h.angles[k], 0.0);
    open += cos(e) * cos(e);
  }
  return open / 8.0;
}

// A roughness widened by the normals' spread under a texel (Toksvig 2005,
// for GGX as in Filament's specular anti-aliasing): alpha² grows by the
// variance, bounded so a far field never reads rougher than fully rough.
fn toksvig_roughness(roughness: f32, variance: f32) -> f32 {
  let a = roughness * roughness;
  return sqrt(sqrt(clamp(a * a + min(variance, 0.18), 0.0, 1.0)));
}

// Whether the field cell under field coordinates `s` is cut out: with
// holes, the hole mask of the finest resident tile there (`hole_cell`,
// terrain_tiles.rs HoleCounts::tile_mask).
fn terrain_hole(s: vec2<f32>) -> bool {
  if (terrain.params.z < 0.5) { return false; }
  return terrain_hole_from(resident_from(0u, s));
}

// `terrain_hole` from the resident tile `o` already looked up there.
fn terrain_hole_from(o: Resident) -> bool {
  if (terrain.params.z < 0.5) { return false; }
  if (o.r.slot < 0.0) { return false; }
  let t = terrain.tiles.x;
  let c = clamp(floor(o.u) - o.r.tile * t, vec2<f32>(0.0), vec2<f32>(t)) + 1.0;
  return hole_cell(vec2<u32>(c), i32(o.r.slot));
}

// `terrain_hole` at a point of the terrain's space.
fn terrain_hole_at(local: vec3<f32>) -> bool {
  return terrain_hole((local.xz - terrain_min()) / terrain_cell());
}
