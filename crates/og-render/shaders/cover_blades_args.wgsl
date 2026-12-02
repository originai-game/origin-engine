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
  counts: vec4<u32>,  // x: draws, z: rows of LOD 0, w: LOD 1's and 2's (8 bits each)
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
  // Each level's strip in the index buffer (blades.rs lod_indices: 7, 3
  // and 1 rows); a strip's first 3 (2r - 1) indices are a strip of r rows.
  var first = array<u32, 3>(0u, 39u, 54u);
  let first_index = first[d.z];
  // The farthest level's strip is a quad (6 indices).
  draws_out[i * 5u] = select(3u * (2u * rows[d.z] - 1u), 6u, d.z == 2u);
  draws_out[i * 5u + 1u] = blades;
  draws_out[i * 5u + 2u] = first_index;
  draws_out[i * 5u + 3u] = (i * 4u + d.z) * GRASS_LOD_STRIDE;
  draws_out[i * 5u + 4u] = 0u;
}
