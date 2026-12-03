// Grass draws' arguments (blades.rs): per draw of a chunk at a level of
// detail, the blades it draws this frame, from the chunk's rank table
// (cover_blades_fill.wgsl): every blade from the first `points` points of the
// tile, the prefix the nearest of the chunk keeps at its distance (the
// draws drop the rest by their own: cover_blades_vertex.wgsl). Needs
// cover_blades_common.wgsl before it.

const GRASS_BUCKET: u32 = 16u;
const GRASS_BUCKETS: u32 = 64u;

// blades.rs ArgsGpu.
struct GrassArgs {
  counts: vec4<u32>,  // x: draws, y: 1 crossed, z: rows of LOD 0, w: LOD 1's and 2's (8 bits each)
};

@group(0) @binding(0) var<uniform> args_in: GrassArgs;
// Per draw: x its chunk's rank table, y the points it draws blades of, z its level.
@group(0) @binding(1) var<storage, read> draws_in: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read> tally: array<u32>;
// Per draw an indexed indirect draw (index count, instances, first index,
// base vertex, first instance).
@group(0) @binding(3) var<storage, read_write> draws_out: array<u32>;

@compute @workgroup_size(64)
fn args(@builtin(global_invocation_id) id: vec3<u32>) {
  let i = id.x;
  if (i >= args_in.counts.x) { return; }
  let d = draws_in[i];
  let table = d.x * GRASS_BUCKETS;
  let buckets = min((d.y + GRASS_BUCKET - 1u) / GRASS_BUCKET, GRASS_BUCKETS);
  var blades = 0u;
  for (var b = 0u; b < buckets; b++) { blades += tally[table + b]; }
  var rows = array<u32, 3>(args_in.counts.z, args_in.counts.w & 0xffu, (args_in.counts.w >> 8u) & 0xffu);
  let crossed = args_in.counts.y != 0u;
  let r = rows[d.z];
  // Uncrossed: 7-row quad strip at index 0 (6 indices per row).
  // Crossed: 7-row crossed pair at index 42 (12 indices per row).
  draws_out[i * 5u] = select(6u, 12u, crossed) * r;
  draws_out[i * 5u + 1u] = blades;
  draws_out[i * 5u + 2u] = select(0u, 42u, crossed);
  draws_out[i * 5u + 3u] = (i * 4u + d.z) * GRASS_LOD_STRIDE;
  draws_out[i * 5u + 4u] = 0u;
}
