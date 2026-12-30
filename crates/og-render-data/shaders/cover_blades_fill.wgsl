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
// 1. `grass_sites` writes the roots into scratch, `cover_growth` fills
//    in their chances and `evaluate` packs the survivors in the same
//    slots, counting the slice's blades. One workgroup per slice.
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

const GRASS_SLICE: u32 = 64u;
const GRASS_TILE_POINTS: u32 = 1024u;
const GRASS_BUCKET: u32 = 16u;
const GRASS_BUCKETS: u32 = 64u;
// A packed blade's mark (grass_pack leaves w's top bit clear).
const GRASS_STORED: u32 = 0x80000000u;

// blades.rs FillGpu.
struct GrassFill {
  counts: vec4<u32>,    // x: jobs, y: the slices' first word in `work`, z: slices, w: the slices' counts' first word in `tally`
  field: vec4<f32>,     // x: candidates per square metre (the terrain's space), y: blades per square metre there, z: a tile's side, w: tiles per chunk side
  chunk: vec4<f32>,     // x: a chunk's side (the terrain's space), y: the layers it grows on (a bit each, 0: every one), z: the seed (24 bits), w: the root width (m)
  shape: vec4<f32>,     // x: the tallest blade (m), y: height variation, z: variant count (1..16), w: 1 variant by clump
  clump: vec4<f32>,     // x: clump size (the terrain's space), y: tufts, z: the lowest root height stored (the terrain's space), w: the range above it
  maps: vec4<f32>,      // 1 where the field has x a density map, y a height map; z: 1 but under a stylised look, whose edges stay clean; w: how far its blades lean
  // The world's grids at the terrain's corner (cover_ground.rs CoverFrame):
  // what is drawn from a hash counts from the world's first sample.
  first: vec4<i32>,     // xy: the world's chunk the terrain's first is, zw: its corner in the cover frame (units)
  into: vec4<f32>,      // xy: how far into that chunk its corner lies (m), zw: into its clump (clumps)
  clumps: vec4<i32>,    // xy: the world's clump at its corner, z: 1 where its blades keep the ground's slope (blades.rs Grass::slopes)
  swales: vec4<f32>,    // its corner in the swales' two noises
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
//#if !VERTEX_STORAGE
@group(0) @binding(5) var pool: texture_storage_2d<rgba32uint, write>;
fn grass_store_blade(i: u32, words: vec4<u32>) { textureStore(pool, data_at(i), words); }
//#else
//#hook grass_blades_write
//#endif
// The field's maps over the terrain's extent (Grass.densityMap, heightMap;
// white without), sampled linearly.
@group(2) @binding(0) var grass_density_map: texture_2d<f32>;
@group(2) @binding(1) var grass_height_map: texture_2d<f32>;
@group(2) @binding(2) var grass_map_sampler: sampler;

// The swales a field lies in, six clumps and two across, at `q` (clumps from
// the terrain's corner), 0 to 1 about 0.5.
fn grass_wave(q: vec2<f32>) -> f32 {
  // Rotate the shorter octave off the long one's grid. Restore the
  // contrast lost by averaging, keeping the canopy's midpoint at 0.5.
  let across = vec2f(0.8 * q.x - 0.6 * q.y, 0.6 * q.x + 0.8 * q.y);
  return 0.6 * wind_noise(q / 6.0 + vec2f(17.0, 31.0) + fill.swales.xy)
    + 0.4 * wind_noise(across / 2.0 + vec2f(53.0, 11.0) + fill.swales.zw);
}

// Candidate `index` of job `j`'s chunk, packed (0: no blade there).
fn grass_evaluate(j: u32, index: u32, slot: u32, locate: bool) -> vec4<u32> {
  let none = vec4<u32>(0u, 0u, 0u, select(0u, COVER_NONE, locate));
  let job = work[j * 2u];
  let tiles = u32(fill.field.w);
  let cells = tiles * tiles;
  let point = index / cells;
  let cell = index % cells;
  let seed_bits = u32(fill.chunk.z);
  let world = bitcast<vec2<u32>>(fill.first.xy + vec2<i32>(job.xy));
  let cell_hash = wind_hash2(wind_hash2(world.x, world.y), wind_hash2(cell, seed_bits));
  let offset = vec2<f32>(hash_to_unit(cell_hash), hash_to_unit(pcg(cell_hash)));
  let pair = tile[point / 2u];
  let tp = select(pair.xy, pair.zw, (point & 1u) == 1u);
  let p = fract(tp + offset);
  let corner = vec2<f32>(f32(job.x), f32(job.y)) * fill.chunk.x - fill.into.xy;
  var rel = corner + (vec2<f32>(f32(cell % tiles), f32(cell / tiles)) + p) * fill.field.z;
  // Neighbouring tussocks interleave. Jitter membership, not the blue-noise
  // roots: lean and pull still use the real offset to the chosen centre.
  let seed = wind_hash2(cell_hash, point);
  let jitter = (vec2<f32>(hash_to_unit(pcg(seed ^ 0x32u)), hash_to_unit(pcg(seed ^ 0x83u))) - 0.5) * (0.38 * fill.clump.x);
  let site = grass_clump(rel + jitter, fill.clump.x, seed_bits, fill.clumps.xy, fill.into.zw);
  let clump = vec4<f32>(site.xy, site.zw - jitter);
  let tight = min(fill.clump.y * (0.6 + 0.8 * clump.y), 0.95);
  let pull = clump.zw * tight;
  // Ease outward pulls to zero at the storage boundary rather than
  // stacking every root that would cross it on a straight line.
  let local = rel - corner;
  let room = select(fill.chunk.x - local, local, pull > vec2<f32>(0.0));
  let shift = pull * smoothstep(vec2<f32>(0.0), max(2.0 * abs(pull), vec2<f32>(1e-5)), room);
  rel -= shift;
  let radial = (clump.zw - shift) / (0.5 * fill.clump.x);
  if (any(rel < vec2<f32>(0.0)) || any(rel >= terrain.extent.xy)) { return none; }
  let rank = (f32(point) + 0.5) / f32(GRASS_TILE_POINTS);
  // Where the field grows: the placement kernel's chance at the point
  // (og-cover rules.wgsl `cover_chance`: holes, clearings, water, the
  // layers' lead with its edge, its shade and moisture), in the cover
  // frame (cover_ground.rs: from the world's first sample, in 1/256 m). The field's rule is the job's last: the covers that hold a
  // canopy over it are placed before it.
  let rule = cover_job.counts.x - 1u;
  let clump_hash = pcg(bitcast<u32>(clump.x) ^ (bitcast<u32>(clump.y) * 0x9e3779b9u) ^ seed_bits);
  let at = fill.first.zw + vec2<i32>(floor(rel * 256.0));
  if (locate) { return vec4<u32>(vec2<u32>(at), rule, 0u); }
  let chance = scratch[slot].zw;
  if (chance.x == 0u) { return none; }
  // Across the edge the field thins by clumps, not blades: a clump grows
  // where its own draw is under the edge there, with all its blades, so
  // the meadow frays into tufts and bare ground instead of a lawn that
  // stays opaque until it stops.
  let edge = f32(chance.y) / 65536.0;
  let ragged = fill.maps.z > 0.5;
  let wave = grass_wave(rel / fill.clump.x);
  // Neighbouring clumps tend to grow or fail together, so that they join
  // into stands of every breadth, with a few by themselves about them.
  var draw = hash_to_unit(clump_hash);
  if (ragged) { draw = mix(draw, smoothstep(0.2, 0.8, grass_wave(rel / fill.clump.x - 0.5 * radial)), 0.35); }
  // Where one all but grew, single blades stand.
  let stray = draw >= edge;
  if (stray && (!ragged || hash_to_unit(pcg(seed ^ 0xe3u)) >= grass_strays(edge, draw, length(radial)))) { return none; }
  // One that grows there draws in round its middle, so what is left of the
  // sward stands in tufts with bare ground between: small and broad ones, of
  // no round outline, and thinning outwards into single blades.
  if (ragged && !stray) {
    let around = atan2(radial.y, radial.x);
    let turn = 2.0 * PI * hash_to_unit(pcg(clump_hash ^ 0x29u));
    let lobes = 1.0 + 0.22 * sin(2.0 * around + turn) + 0.16 * sin(3.0 * around + 5.0 * turn);
    let own = mix(0.3, 1.5, hash_to_unit(pcg(clump_hash ^ 0x5fu)));
    let out = hash_to_unit(pcg(seed ^ 0x91u));
    if (length(radial) > grass_tuft(edge, own) * lobes * (0.5 + 1.2 * out * out)) { return none; }
  }
  let samples = rel / terrain_cell();
  if (terrain_gone(samples)) { return none; }
  let height = terrain_root_height(samples);
  let uv = rel / terrain.extent.xy;
  var painted = 1.0;
  if (fill.maps.x > 0.5) { painted = textureSampleLevel(grass_density_map, grass_map_sampler, uv, 0.0).r; }
  // The share of the tile's points its spot keeps: the rule's density
  // past its edge (the chance over the edge) and the density map's.
  let density = f32(chance.x) / f32(chance.y);
  let keep = clamp(fill.field.y * density * painted / fill.field.x, 0.0, 1.0);
  if (rank >= keep) { return none; }

  let variants = max(u32(fill.shape.z), 1u);
  let variant_hash = select(pcg(seed ^ 0x45u), pcg(clump_hash ^ 0x45u), fill.shape.w > 0.5);
  // Blades shorten towards the edge to the rule's edge scale (og-cover
  // copy.wgsl `cover_edge_scale`), a tuft by a share of its own: low ones
  // beside full ones, and every stray for itself.
  let own = select(1.0, hash_to_unit(pcg(select(clump_hash, seed, stray) ^ 0xd7u)), ragged) * select(1.0, 0.5, stray);
  var scaled = fill.shape.x * mix(1.0, cover_edge_scale(rule, chance.y), own);
  // One painted under half its height is as much thinner: kept as wide, what
  // the map all but clears stood as a square stub.
  var thin = 1.0;
  if (fill.maps.y > 0.5) {
    let tall_here = textureSampleLevel(grass_height_map, grass_map_sampler, uv, 0.0).r;
    scaled *= tall_here;
    thin = min(2.0 * tall_here, 1.0);
  }
  // What the height variation shortens a blade by: its own share, its
  // clump's, and the swales the field lies in (six clumps and two across),
  // which carry the variation over the clumps' edges. None is taller than
  // the tallest blade, and none varies where the variation is 0.
  let growth = smoothstep(0.15, 0.85, wave);
  let patch_short = 0.2 * clump.y + 0.6 * (1.0 - growth);
  let short = 0.2 * hash_to_unit(pcg(seed ^ 0x68u)) + patch_short;
  // A tuft is a mound: its rim's blades shorter than its centre's.
  let rim = min(length(radial), 1.0);
  let mound = 1.0 - 0.2 * rim * rim * clamp(fill.clump.y, 0.0, 1.0);
  let tall = scaled * mound * (1.0 - fill.shape.y * short);
  if (tall < 0.01) { return none; }

  var b: GrassBlade;
  b.root = vec3<f32>(rel.x, height, rel.y);
  b.variant = variant_hash % variants;
  b.facing = hash_to_unit(pcg(seed ^ 0x66u));
  b.height = tall / max(fill.shape.x, 1e-3);
  // Average only the independent stem variation. Neighbours share this
  // patch's growth, painted height, edge scale and tuft profile.
  b.canopy = scaled * mound * (1.0 - fill.shape.y * (0.1 + patch_short)) / max(fill.shape.x, 1e-3);
  let width = thin * fill.chunk.w * (0.75 + 0.5 * hash_to_unit(pcg(seed ^ 0x77u)));
  b.width = width / (GRASS_WIDTH_RANGE * max(fill.chunk.w, 1e-5));
  b.seed = hash_to_unit(pcg(seed ^ 0x5eu));
  b.clump = clump.x;
  b.rank = rank / keep;
  // Some tussocks stand upright while others fan out. Measure from the
  // settled root, including the reduced pull at a chunk boundary.
  // Stems crowded onto one root part from it as widely as a loose clump's:
  // the tighter the tuft, the more by where they stand in the tuft itself.
  let fan = 0.55 + 0.45 * hash_to_unit(pcg(clump_hash ^ 0xb3u));
  let parts = radial * (1.0 + tight * tight / (1.0 - tight));
  b.away = parts * (fan / max(length(parts), 1.0));
  if (fill.clumps.z != 0) {
    // Over a card's length, not a sample's: it bridges what is smaller. A
    // sward is lit by the lie of the land, not by its lumps.
    let lies = grass_lies(fill.maps.w);
    let reach = select(2.0, max(0.5 * fill.shape.x, 0.05), lies);
    // It has no tufts to tint: its colour follows the land.
    if (!lies) { b.clump = cover_hollow(samples); }
    let cell = terrain_cell();
    let dx = vec2<f32>(reach, 0.0) / cell;
    let dz = vec2<f32>(0.0, reach) / cell;
    b.away = vec2<f32>(
      terrain_root_height(samples + dx) - terrain_root_height(samples - dx),
      terrain_root_height(samples + dz) - terrain_root_height(samples - dz),
    ) / (2.0 * reach);
  }
  let words = grass_pack(b, corner, fill.chunk.x, fill.clump.z, fill.clump.w);
  return vec4<u32>(words.xyz, words.w | GRASS_STORED);
}

var<workgroup> slice_count: atomic<u32>;

@compute @workgroup_size(GRASS_SLICE)
fn grass_sites(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
  let slot = group.x * GRASS_SLICE + lane;
  let s = work[fill.counts.y + group.x];
  var site = vec4<u32>(COVER_NONE);
  if (lane < s.z) { site = grass_evaluate(s.x, s.y + lane, slot, true); }
  scratch[slot] = site;
}

@compute @workgroup_size(GRASS_SLICE)
fn evaluate(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
  let w = group.x;
  let s = work[fill.counts.y + w];
  var words = vec4<u32>(0u);
  if (lane < s.z) { words = grass_evaluate(s.x, s.y + lane, w * GRASS_SLICE + lane, false); }
  scratch[w * GRASS_SLICE + lane] = words;
  if (words.w != 0u) { atomicAdd(&slice_count, 1u); }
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

var<workgroup> compact_scan: array<u32, GRASS_SLICE>;

@compute @workgroup_size(GRASS_SLICE)
fn compact(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
  let w = group.x;
  let s = work[fill.counts.y + w];
  let job = work[s.x * 2u];
  let table = work[s.x * 2u + 1u].x * GRASS_BUCKETS;
  let cells = u32(fill.field.w) * u32(fill.field.w);
  let words = scratch[w * GRASS_SLICE + lane];
  let stored = words.w != 0u;
  compact_scan[lane] = u32(stored);
  workgroupBarrier();
  for (var step = 1u; step < GRASS_SLICE; step <<= 1u) {
    var v = compact_scan[lane];
    if (lane >= step) { v += compact_scan[lane - step]; }
    workgroupBarrier();
    compact_scan[lane] = v;
    workgroupBarrier();
  }
  if (stored) {
    let at = atomicLoad(&tally[fill.counts.w + w]) + compact_scan[lane] - 1u;
    if (at < job.w) {
      grass_store_blade(job.z + at, vec4<u32>(words.xyz, words.w & ~GRASS_STORED));
      atomicAdd(&tally[table + (s.y + lane) / cells / GRASS_BUCKET], 1u);
    }
  }
}

// The kernel's own rasters past the terrain's (cover_ground.wgsl): the
// blades read none.
fn cover_texel_extra(raster: u32, c: u32, r: u32) -> u32 {
  return 0u;
}
