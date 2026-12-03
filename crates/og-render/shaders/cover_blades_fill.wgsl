// Grass chunks' fill (blades.rs): the compute passes that place a field's
// blades over a chunk once, for the draws of every frame after to take a
// share of. Prepended by terrain.wgsl (group 1: the terrain's uniform,
// tile arrays and table, a compute group of its own), cover_blades_common.wgsl
// and the placement kernel's rules (og-cover; its job at binding 6) over
// cover_ground.wgsl.
//
// The CPU lists the chunks to fill this frame (`work`: two words a job,
// then a word per slice of GRASS_SLICE candidates). A chunk's candidates
// are the points of a progressive blue-noise tile copied over its cells,
// point-major: candidate i is point i / cells of cell i % cells, so every
// prefix of them is the tile's prefix over the whole chunk, evenly spread.
// A chunk filled at a level keeps the candidates of the first `points`
// points whose rank is below the share its spot keeps (the kernel's
// chance there and the density map); the draws keep a
// prefix of those by distance (cover_blades_vertex.wgsl). For each fill:
//
// 1. `evaluate`: one workgroup per slice: each candidate placed and
//    packed at its own slot, the slice's blades counted.
// 2. `scan`: one workgroup per job: an exclusive prefix sum of its
//    slices' counts, and its rank table cleared.
// 3. `compact`: one workgroup per slice: each blade to its job's first
//    place plus its slice's prefix plus its rank in the slice, in
//    candidate order, and counted into its chunk's rank table (how many
//    of its blades come from each run of GRASS_BUCKET points).
//
// Every blade's place follows from the candidates alone, so a chunk
// holds the same blades on every run and after every refill.
//
// Ported from bevy_grass v0.20.3 (src/shaders/generate.wesl;
// third_party/bevy-grass). MIT License, Copyright (c) 2026 Gediminas
// Mikelenas: the full notice is in cover_blades_common.wgsl and
// third_party/bevy-grass/LICENSE.

const GRASS_SLICE: u32 = 512u;
const GRASS_TILE_POINTS: u32 = 1024u;
const GRASS_BUCKET: u32 = 16u;
const GRASS_BUCKETS: u32 = 64u;
// A packed blade's mark (grass_pack leaves w's top bits clear).
const GRASS_STORED: u32 = 0x80000000u;

// blades.rs FillGpu.
struct GrassFill {
  counts: vec4<u32>,    // x: jobs, y: the slices' first word in `work`, z: slices, w: the slices' counts' first word in `tally`
  field: vec4<f32>,     // x: candidates per square metre (the terrain's space), y: blades per square metre there, z: a tile's side, w: tiles per chunk side
  chunk: vec4<f32>,     // x: a chunk's side (the terrain's space), y: the layers it grows on (a bit each, 0: every one), z: the seed (24 bits), w: the widest root (m)
  shape: vec4<f32>,     // x: the tallest blade (m), y: height variation, z: lean, w: clump lean
  clump: vec4<f32>,     // x: clump size (the terrain's space), y: tufts, z: the lowest root height stored (the terrain's space), w: the range above it
  // Per kind of blade, the field's own first (blades.rs Grass::kinds): x its
  // tallest (m), y its root width (m), z where its share ends in [0, 1]
  // (shares summed in order), w 1 when the field has it.
  kinds: array<vec4<f32>, 4>,
  maps: vec4<f32>,      // 1 where the field has x a type map, y a density map, z a height map
};

@group(0) @binding(0) var<uniform> fill: GrassFill;
// The blue-noise tile (blades.rs blue_noise_tile): two points to a vector.
@group(0) @binding(1) var<uniform> tile: array<vec4<f32>, 512>;
// Per job two words: x, y its chunk, z its first blade in the pool, w how
// many it may hold; x its rank table, y its first slice, z its slices, w
// the points it keeps candidates of. Then per slice: x its job, y its
// first candidate in the chunk, z how many.
@group(0) @binding(2) var<storage, read> work: array<vec4<u32>>;
// GRASS_SLICE packed blades per slice (0: none).
@group(0) @binding(3) var<storage, read_write> scratch: array<vec4<u32>>;
// GRASS_BUCKETS a chunk, the chunks' rank tables; from counts.w, per
// slice its blades, then (after `scan`) the blades before them in its job.
@group(0) @binding(4) var<storage, read_write> tally: array<atomic<u32>>;
// The pool of every chunk's blades: a data texture (data_texture.rs),
// which the vertex stage reads.
@group(0) @binding(5) var pool: texture_storage_2d<rgba32uint, write>;
fn grass_store_blade(i: u32, words: vec4<u32>) { textureStore(pool, data_at(i), words); }
// The field's maps over the terrain's extent (Grass.typeMap, densityMap,
// heightMap; white without), sampled linearly.
@group(2) @binding(0) var grass_type_map: texture_2d<f32>;
@group(2) @binding(1) var grass_density_map: texture_2d<f32>;
@group(2) @binding(2) var grass_height_map: texture_2d<f32>;
@group(2) @binding(3) var grass_map_sampler: sampler;

// The kind of blade a clump whose own value is `u` (in [0, 1)) grows at
// map point `uv`: by the type map's shares there, else by the kinds'.
fn grass_kind(u: f32, uv: vec2<f32>) -> u32 {
  var bounds = vec4<f32>(fill.kinds[0].z, fill.kinds[1].z, fill.kinds[2].z, fill.kinds[3].z);
  if (fill.maps.x > 0.5) {
    let m = textureSampleLevel(grass_type_map, grass_map_sampler, uv, 0.0).rgb
      * vec3<f32>(fill.kinds[1].w, fill.kinds[2].w, fill.kinds[3].w);
    let sum = m.r + m.g + m.b;
    let shares = select(m, m / sum, sum > 1.0);
    let own = 1.0 - (shares.r + shares.g + shares.b);
    bounds = vec4<f32>(own, own + shares.r, own + shares.r + shares.g, 1.0);
  }
  if (u < bounds.x) { return 0u; }
  if (u < bounds.y) { return 1u; }
  if (u < bounds.z) { return 2u; }
  return 3u;
}

// How much wider a blade draws where `falloff` of them are kept, up to `widest`.
// Candidate `index` of job `j`'s chunk, packed (0: no blade there).
fn grass_evaluate(j: u32, index: u32) -> vec4<u32> {
  let none = vec4<u32>(0u);
  let job = work[j * 2u];
  let tiles = u32(fill.field.w);
  let cells = tiles * tiles;
  let point = index / cells;
  let cell = index % cells;
  let seed_bits = u32(fill.chunk.z);
  let cell_hash = wind_hash2(wind_hash2(job.x, job.y), wind_hash2(cell, seed_bits));
  let offset = vec2<f32>(hash_to_unit(cell_hash), hash_to_unit(pcg(cell_hash)));
  let pair = tile[point / 2u];
  let tp = select(pair.xy, pair.zw, (point & 1u) == 1u);
  let p = fract(tp + offset);
  let corner = vec2<f32>(f32(job.x), f32(job.y)) * fill.chunk.x;
  var rel = corner + (vec2<f32>(f32(cell % tiles), f32(cell / tiles)) + p) * fill.field.z;
  // Clumps: Voronoi cells of the terrain's space. Tufts pull a blade part
  // of the way to its clump's centre, each clump by its own share.
  let clump = grass_clump(rel, fill.clump.x, seed_bits);
  rel -= clump.zw * min(fill.clump.y * (0.6 + 0.8 * clump.y), 0.95);
  // A tuft pulled over the chunk's edge stays in it, so it is stored in
  // the chunk it was drawn for.
  rel = clamp(rel, corner, corner + vec2<f32>(fill.chunk.x * 0.99998));
  if (any(rel < vec2<f32>(0.0)) || any(rel >= terrain.extent.xy)) { return none; }
  let rank = (f32(point) + 0.5) / f32(GRASS_TILE_POINTS);
  // Where the field grows: the placement kernel's chance at the point
  // (og-cover rules.wgsl `cover_chance`: holes, clearings, water, the
  // layers' lead with its edge), in the cover frame (cover/ground.rs: the
  // terrain's space from its corner, in 1/256 m).
  let clump_hash = pcg(bitcast<u32>(clump.x) ^ (bitcast<u32>(clump.y) * 0x9e3779b9u) ^ seed_bits);
  let at = vec2<i32>(floor(rel * 256.0));
  let chance = cover_chance(0u, at.x, at.y);
  if (chance.x == 0u) { return none; }
  // Across the edge the field thins by clumps, not blades: a clump grows
  // where its own draw is under the edge there, with all its blades, so
  // the meadow frays into tufts and bare ground instead of a lawn that
  // stays opaque until it stops.
  let edge = f32(chance.y) / 65536.0;
  if (hash_to_unit(clump_hash) >= edge) { return none; }
  let samples = rel / terrain_cell();
  let height = terrain_height_zigzag(samples);
  let uv = rel / terrain.extent.xy;
  var painted = 1.0;
  if (fill.maps.y > 0.5) { painted = textureSampleLevel(grass_density_map, grass_map_sampler, uv, 0.0).r; }
  // The share of the tile's points its spot keeps: the rule's density
  // past its edge (the chance over the edge) and the density map's.
  let density = f32(chance.x) / f32(chance.y);
  let keep = clamp(fill.field.y * density * painted / fill.field.x, 0.0, 1.0);
  if (rank >= keep) { return none; }

  let seed = wind_hash2(cell_hash, point);
  // Each clump grows one kind of blade.
  let kind = grass_kind(fract(clump.x * 5.0 + clump.y * 11.0 + 0.37), uv);
  let k = fill.kinds[kind];
  // Blades shorten towards the edge to the rule's edge scale, so the
  // fringe is short grass (og-cover copy.wgsl `cover_edge_scale`).
  var scaled = k.x * cover_edge_scale(0u, chance.y);
  if (fill.maps.z > 0.5) { scaled *= textureSampleLevel(grass_height_map, grass_map_sampler, uv, 0.0).r; }
  // What the height variation shortens a blade by: its own share, its
  // clump's, and the swales the field lies in (six clumps and two across),
  // which carry the variation over the clumps' edges. None is taller than
  // the tallest blade, and none varies where the variation is 0.
  let wave = 0.6 * wind_noise(rel / (6.0 * fill.clump.x) + vec2<f32>(17.0, 31.0))
    + 0.4 * wind_noise(rel / (2.0 * fill.clump.x) + vec2<f32>(53.0, 11.0));
  let short = 0.3 * hash_to_unit(pcg(seed ^ 0x68u)) + 0.25 * clump.y + 0.45 * (1.0 - wave);
  // A tuft is a mound: its rim's blades shorter than its centre's.
  let rim = clamp(length(clump.zw) / max(fill.clump.x * 0.5, 1e-4), 0.0, 1.0);
  let mound = 1.0 - 0.2 * rim * rim * clamp(fill.clump.y, 0.0, 1.0);
  let tall = scaled * mound * (1.0 - fill.shape.y * short);
  if (tall < 0.01) { return none; }

  var b: GrassBlade;
  b.root = vec3<f32>(rel.x, height, rel.y);
  b.kind = kind;
  b.facing = hash_to_unit(pcg(seed ^ 0x66u));
  b.height = tall / max(fill.shape.x, 1e-3);
  let width = k.y * (0.75 + 0.5 * hash_to_unit(pcg(seed ^ 0x77u)));
  b.width = width / (GRASS_WIDTH_RANGE * max(fill.chunk.w, 1e-5));
  b.seed = hash_to_unit(pcg(seed ^ 0x5eu));
  b.clump = clump.x;
  b.rank = rank / keep;
  // Out from its clump's centre, more at its rim.
  let out = clump.zw / max(fill.clump.x * 0.5, 1e-4);
  let out_len = length(out);
  b.away = select(vec2<f32>(0.0), out / max(out_len, 1e-6) * min(out_len, 1.0), out_len > 1e-4);
  let words = grass_pack(b, corner, fill.chunk.x, fill.clump.z, fill.clump.w);
  return vec4<u32>(words.xyz, words.w | GRASS_STORED);
}

var<workgroup> slice_count: atomic<u32>;

@compute @workgroup_size(64)
fn evaluate(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
  let w = group.x;
  let s = work[fill.counts.y + w];
  if (lane == 0u) { atomicStore(&slice_count, 0u); }
  workgroupBarrier();
  for (var k = lane; k < GRASS_SLICE; k += 64u) {
    var words = vec4<u32>(0u);
    if (k < s.z) { words = grass_evaluate(s.x, s.y + k); }
    scratch[w * GRASS_SLICE + k] = words;
    if (words.w != 0u) { atomicAdd(&slice_count, 1u); }
  }
  workgroupBarrier();
  if (lane == 0u) { atomicStore(&tally[fill.counts.w + w], atomicLoad(&slice_count)); }
}

// The scan's lanes: compatibility mode's most invocations a workgroup.
const GRASS_SCAN_LANES: u32 = 128u;
var<workgroup> partial: array<u32, GRASS_SCAN_LANES>;

@compute @workgroup_size(GRASS_SCAN_LANES)
fn scan(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
  let job = work[group.x * 2u + 1u];
  if (lane < GRASS_BUCKETS) { atomicStore(&tally[job.x * GRASS_BUCKETS + lane], 0u); }
  let n = job.z;
  let per = (n + GRASS_SCAN_LANES - 1u) / GRASS_SCAN_LANES;
  let first = fill.counts.w + job.y + min(lane * per, n);
  let last = fill.counts.w + job.y + min(lane * per + per, n);
  var sum = 0u;
  for (var i = first; i < last; i++) { sum += atomicLoad(&tally[i]); }
  partial[lane] = sum;
  workgroupBarrier();
  for (var s = 1u; s < GRASS_SCAN_LANES; s <<= 1u) {
    var v = partial[lane];
    if (lane >= s) { v += partial[lane - s]; }
    workgroupBarrier();
    partial[lane] = v;
    workgroupBarrier();
  }
  var run = partial[lane] - sum;
  for (var i = first; i < last; i++) {
    let c = atomicLoad(&tally[i]);
    atomicStore(&tally[i], run);
    run += c;
  }
}

var<workgroup> compact_scan: array<u32, 64>;
var<workgroup> placed: u32;

@compute @workgroup_size(64)
fn compact(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
  let w = group.x;
  let s = work[fill.counts.y + w];
  let job = work[s.x * 2u];
  let table = work[s.x * 2u + 1u].x * GRASS_BUCKETS;
  let cells = u32(fill.field.w) * u32(fill.field.w);
  if (lane == 0u) { placed = atomicLoad(&tally[fill.counts.w + w]); }
  for (var round = 0u; round < GRASS_SLICE / 64u; round++) {
    let k = round * 64u + lane;
    let words = scratch[w * GRASS_SLICE + k];
    let stored = words.w != 0u;
    compact_scan[lane] = u32(stored);
    workgroupBarrier();
    for (var step = 1u; step < 64u; step <<= 1u) {
      var v = compact_scan[lane];
      if (lane >= step) { v += compact_scan[lane - step]; }
      workgroupBarrier();
      compact_scan[lane] = v;
      workgroupBarrier();
    }
    if (stored) {
      let at = placed + compact_scan[lane] - 1u;
      if (at < job.w) {
        grass_store_blade(job.z + at, vec4<u32>(words.xyz, words.w & ~GRASS_STORED));
        atomicAdd(&tally[table + (s.y + k) / cells / GRASS_BUCKET], 1u);
      }
    }
    workgroupBarrier();
    if (lane == 0u) { placed += compact_scan[63u]; }
    workgroupBarrier();
  }
}

// The kernel's own rasters past the terrain's (cover_ground.wgsl): the
// blades read none.
fn cover_texel_extra(raster: u32, c: u32, r: u32) -> u32 {
  return 0u;
}
