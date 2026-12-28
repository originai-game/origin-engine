// Grass draws' blades (blades.rs): each frame, the blades of every drawn
// chunk the view keeps, listed level by level, and the draws' arguments.
// A chunk's blades lie in the pool by rank (cover_blades_fill.wgsl) and
// the view keeps a share of them that falls with distance, each at the
// level its distance and its dither give (cover_blades_view.wgsl
// `grass_kept`), so most of any prefix of a chunk is blades a level's
// draw would leave out; a vertex of one costs the GPU nearly what a shown
// one does. The draws read the blades through the list instead and
// submit none they do not show: a chunk is drawn when any of it is in the
// view, so the list also leaves out each blade that stands outside the
// view and throws no shadow into it (`grass_seen`). Needs
// cover_blades_common.wgsl and cover_blades_view.wgsl before it.
//
// The pool is walked in slices of GRASS_SHOW_SLICE blades, a workgroup
// each, a lane a block of GRASS_SHOW_BLOCK:
//
// 1. `mark`: a slice's blades each marked with the level that draws it
//    (GRASS_NO_LEVEL: none), the slice's blades of each level counted.
// 2. `place`: one invocation per chunk: where each level's blades start
//    in the chunk's part of the list (level 0's first, then 1's, then
//    2's), where each slice's
//    go, and the three draws' arguments.
// 3. `list`: each marked blade's index to its level's start plus its
//    slice's plus those marked before it in the slice, in pool order.
//
// Only the storage addresses vary. Draw order and order within each
// level are independent of which chunk reserves its range first.

// blades.rs SHOW_SLICE, SHOW_BLOCK, PAGE, BUCKETS, MAX_CHUNKS.
const GRASS_SHOW_SLICE: u32 = 1024u;
const GRASS_SHOW_BLOCK: u32 = 16u;
const GRASS_PAGE: u32 = 4096u;
const GRASS_BUCKETS: u32 = 64u;
const GRASS_CHUNKS: u32 = 2048u;
const GRASS_NO_LEVEL: u32 = 3u;

// blades.rs ShowGpu.
struct GrassShow {
  counts: vec4<u32>,  // x: chunks drawn, y: 1 crossed, z: the view's planes
  // xyz: from a blade's root to where its shadow lands on level ground
  // (0: the field casts none), w: how far past that a blade out of the
  // view is still listed (m).
  sweep: vec4<f32>,
  // The view's planes in the frame (n . p + d >= 0 inside).
  planes: array<vec4<f32>, 6>,
  // Per page of the pool: 1 + the drawn chunk whose blades it may hold
  // (0: none of a chunk's the view draws).
  owners: array<vec4<u32>, 256>,
  // Per drawn chunk: x its rank table, y the buckets of points its
  // longest draw keeps, z the pages their blades reach.
  chunks: array<vec4<u32>, 2048>,
};

@group(0) @binding(0) var<uniform> grass: GrassUniform;
// The pool of the chunks' blades (cover_blades_fill.wgsl).
//#if !VERTEX_STORAGE
@group(0) @binding(1) var grass_blades: texture_2d<u32>;
fn grass_blade_word(i: u32) -> vec4<u32> { return textureLoad(grass_blades, data_at(i), 0); }
//#else
//#hook grass_blades_read
//#endif
// cover_blades_vertex.wgsl's.
@group(0) @binding(2) var<storage, read> grass_records: array<vec4<u32>, 2048>;
@group(0) @binding(3) var<storage, read> show: GrassShow;
// The chunks' rank tables (cover_blades_fill.wgsl).
@group(0) @binding(4) var<storage, read> tally: array<u32>;
// Per block a word: two bits a blade, the level that draws it.
struct GrassBlocks {
  listed: atomic<u32>,
  words: array<u32>,
};
@group(0) @binding(5) var<storage, read_write> blocks: GrassBlocks;
// Per drawn chunk (the draws' `grass_starts`): where each level's blades
// start in its part of the list. Then, from GRASS_CHUNKS, per slice: its
// blades of each level, then (after `place`) where they go in its chunk's
// part (xyz) and the total to pose (w).
@group(0) @binding(6) var<storage, read_write> starts: array<vec4<u32>>;
// Per chunk and level (4 a chunk) an indexed indirect draw (index count,
// instances, first index, base vertex, first instance).
@group(0) @binding(7) var<storage, read_write> draws_out: array<u32>;
// The list (cover_blades_vertex.wgsl `grass_listed`).
//#if !VERTEX_STORAGE
@group(0) @binding(8) var grass_list: texture_storage_2d<r32uint, write>;
fn grass_list_blade(i: u32, blade: u32) { textureStore(grass_list, data_at(i), vec4<u32>(blade, 0u, 0u, 0u)); }
//#else
//#hook grass_list_write
//#endif
@group(0) @binding(9) var grass_wind_tex: texture_2d<f32>;
@group(0) @binding(10) var grass_trample_tex: texture_2d<f32>;

// The drawn chunk slice `w`'s page holds blades of, plus 1 (0: none).
fn grass_owner(w: u32) -> u32 {
  let page = w * GRASS_SHOW_SLICE / GRASS_PAGE;
  return show.owners[page / 4u][page % 4u];
}

// Whether blade `b` (its root in the frame), drawn at level `lod`, can
// show in the view or throw its shadow there: no plane of the view has
// both the blade and its shadow's end beyond it. Every point of a blade
// lies within twice its height of its root (its arch and its flutter:
// cover_blades_vertex.wgsl grass_vertex), half its widest width to either
// side, and the view's own planes move by under a pixel (TAA's jitter).
fn grass_seen(b: GrassBlade, lod: u32) -> bool {
  let pixel = abs((grass.view_proj * vec4<f32>(b.root, 1.0)).w) * grass.forward.w;
  let width = b.width * GRASS_WIDTH_RANGE * grass.shape.y * grass.limits.x * grass_stands_for(lod);
  let reach = 2.0 * b.height * grass.shape.x + 0.5 * max(width, grass.limits.y * pixel) + pixel + show.sweep.w;
  for (var i = 0u; i < show.counts.z; i++) {
    let p = show.planes[i];
    if (dot(p.xyz, b.root) + p.w + max(dot(p.xyz, show.sweep.xyz), 0.0) < -reach) { return false; }
  }
  return true;
}

// A block's blades of each level, 10 bits a level (the sum of the blocks
// before a slice's last fits).
fn grass_marked(word: u32) -> u32 {
  let lo = word & 0x55555555u;
  let hi = (word >> 1u) & 0x55555555u;
  return countOneBits(~(lo | hi) & 0x55555555u) | (countOneBits(lo & ~hi) << 10u) | (countOneBits(hi & ~lo) << 20u);
}

// Blades the slice's chunk's longest draw keeps: those of its first
// buckets of points.
var<workgroup> slice_blades: u32;
var<workgroup> slice_marked: array<atomic<u32>, 3>;

@compute @workgroup_size(64)
fn mark(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
  let w = group.x;
  let owner = grass_owner(w);
  if (lane == 0u) {
    if (w == 0u) { atomicStore(&blocks.listed, 0u); }
    var blades = 0u;
    if (owner != 0u) {
      let chunk = show.chunks[owner - 1u];
      for (var b = 0u; b < min(chunk.y, GRASS_BUCKETS); b++) { blades += tally[chunk.x * GRASS_BUCKETS + b]; }
    }
    slice_blades = blades;
    for (var l = 0u; l < 3u; l++) { atomicStore(&slice_marked[l], 0u); }
  }
  workgroupBarrier();
  if (owner != 0u) {
    let record = grass_records[owner - 1u];
    let corner = vec2<f32>(bitcast<f32>(record.y), bitcast<f32>(record.z));
    let first = w * GRASS_SHOW_SLICE + lane * GRASS_SHOW_BLOCK;
    let blades = slice_blades;
    var word = 0xffffffffu;
    var marked = array<u32, 3>(0u, 0u, 0u);
    for (var k = 0u; k < GRASS_SHOW_BLOCK; k++) {
      let i = first + k;
      if (i - record.x >= blades) { break; }
      var b = grass_unpack(grass_blade_word(i), corner, grass.heights.z, grass.heights.x, grass.heights.y);
      b.root = (grass.model * vec4<f32>(b.root, 1.0)).xyz;
      let kept = grass_kept(b, false);
      let keep = kept.share / grass_stands_for(kept.lod);
      // Trample can only shorten a blade. Below the vertex cutoff it
      // cannot contribute to either the camera or a shadow.
      if (b.rank < keep && grass_height(b, kept.d, keep) >= 0.01 && grass_seen(b, kept.lod)) {
        word ^= (GRASS_NO_LEVEL ^ kept.lod) << (2u * k);
        marked[kept.lod] += 1u;
      }
    }
    blocks.words[first / GRASS_SHOW_BLOCK] = word;
    for (var l = 0u; l < 3u; l++) {
      if (marked[l] != 0u) { atomicAdd(&slice_marked[l], marked[l]); }
    }
  }
  workgroupBarrier();
  if (lane == 0u && owner != 0u) {
    starts[GRASS_CHUNKS + w] = vec4<u32>(atomicLoad(&slice_marked[0]), atomicLoad(&slice_marked[1]), atomicLoad(&slice_marked[2]), 0u);
  }
}

@compute @workgroup_size(64)
fn place(@builtin(global_invocation_id) id: vec3<u32>) {
  let c = id.x;
  if (c >= show.counts.x) { return; }
  let first = GRASS_CHUNKS + grass_records[c].x / GRASS_SHOW_SLICE;
  let slices = show.chunks[c].z * (GRASS_PAGE / GRASS_SHOW_SLICE);
  var shown = vec3<u32>(0u);
  for (var s = 0u; s < slices; s++) { shown += starts[first + s].xyz; }
  let base = atomicAdd(&blocks.listed, shown.x + shown.y + shown.z);
  var run = base + vec3<u32>(0u, shown.x, shown.x + shown.y);
  starts[c] = vec4<u32>(run, 0u);
  for (var s = 0u; s < slices; s++) {
    let n = starts[first + s].xyz;
    starts[first + s] = vec4<u32>(run, n.x + n.y + n.z);
    run += n;
  }
  // lod_indices: two rows of side shoot then seven of main leaf, first
  // single-sided, then crossed. Authored cards carry their own silhouettes.
  let crossed = show.counts.y != 0u;
  let row_indices = select(6u, 12u, crossed);
  for (var l = 0u; l < 3u; l++) {
    let draw = c * 4u + l;
    let shoot = select(0u, 2u, l == 1u && grass.style.z < 0.5);
    let folded = l == 0u && grass.style.z < 0.5;
    // After the 9 flat rows for one and two planes, each folded row
    // carries two strips. Single-plane folds occupy 7 * 12 indices.
    let flat_start = select(0u, 54u, crossed) + row_indices * (2u - shoot);
    let fold_start = 9u * (6u + 12u) + select(0u, 7u * 12u, crossed);
    // Then a root's leaves near the eye, runs of two and of three.
    let leaves = u32(grass.history.y);
    let leafy = l == 0u && leaves > 1u;
    let leaf_start = (9u + 14u) * (6u + 12u) + select(0u, 7u * 12u, leaves == 3u);
    draws_out[draw * 5u] = select(row_indices * (grass.rows[l] + shoot) * select(1u, 2u, folded), 6u * leaves * grass.rows[l], leafy);
    draws_out[draw * 5u + 1u] = shown[l];
    draws_out[draw * 5u + 2u] = select(select(flat_start, fold_start, folded), leaf_start, leafy);
    draws_out[draw * 5u + 3u] = draw * GRASS_LOD_STRIDE;
    draws_out[draw * 5u + 4u] = 0u;
  }
}

var<workgroup> lane_marked: array<u32, 64>;
// The thin, distant slices otherwise pay for a whole wave of wind and
// trample samples whenever even one lane has a survivor. Queue only the
// survivors, in pool order: 10 bits within the slice, 2 level, 10 rank
// within that level. Neither index can exceed GRASS_SHOW_SLICE - 1.
var<workgroup> survivors: array<u32, GRASS_SHOW_SLICE>;

@compute @workgroup_size(64)
fn list(@builtin(workgroup_id) group: vec3<u32>, @builtin(local_invocation_index) lane: u32) {
  let w = group.x;
  let owner = grass_owner(w);
  let block = w * (GRASS_SHOW_SLICE / GRASS_SHOW_BLOCK) + lane;
  var word = 0xffffffffu;
  if (owner != 0u) { word = blocks.words[block]; }
  lane_marked[lane] = grass_marked(word);
  workgroupBarrier();
  if (word != 0xffffffffu) {
    var before = 0u;
    for (var i = 0u; i < lane; i++) { before += lane_marked[i]; }
    var rank = vec3u(before & 0x3ffu, (before >> 10u) & 0x3ffu, before >> 20u);
    var next = rank.x + rank.y + rank.z;
    for (var k = 0u; k < GRASS_SHOW_BLOCK; k++) {
      let level = (word >> (2u * k)) & 3u;
      if (level != GRASS_NO_LEVEL) {
        survivors[next] = (lane * GRASS_SHOW_BLOCK + k) | (level << 10u) | (rank[level] << 12u);
        rank[level] += 1u;
        next++;
      }
    }
  }
  workgroupBarrier();
  if (owner == 0u) { return; }
  let start = starts[GRASS_CHUNKS + w];
  let record = grass_records[owner - 1u];
  for (var i = lane; i < start.w; i += 64u) {
    let entry = survivors[i];
    let index = w * GRASS_SHOW_SLICE + (entry & 0x3ffu);
    let level = (entry >> 10u) & 3u;
    let at = start[level] + (entry >> 12u);
//#if !VERTEX_STORAGE
    grass_list_blade(at, index);
//#else
    let offset = grass_list_offset(at, record.w);
    grass_list[offset] = index;
    if (at >= record.w) { continue; }
    let corner = bitcast<vec2f>(record.yz);
    var b = grass_unpack(grass_blade_word(index), corner, grass.heights.z, grass.heights.x, grass.heights.y);
    b.root = (grass.model * vec4f(b.root, 1.0)).xyz;
    let pose = grass_pose(b, level);
    grass_list[offset + 1u] = pose.coverage;
    grass_list[offset + 2u] = bitcast<u32>(pose.height.x);
    grass_list[offset + 3u] = bitcast<u32>(pose.height.y);
    grass_list[offset + 4u] = bitcast<u32>(pose.bend.x);
    grass_list[offset + 5u] = bitcast<u32>(pose.bend.y);
    grass_list[offset + 6u] = bitcast<u32>(pose.previous_bend.x);
    grass_list[offset + 7u] = bitcast<u32>(pose.previous_bend.y);
    let bits = vec3u(round(pose.tones * vec3f(1023.0, 1023.0, 511.0) + vec3f(1024.0, 0.0, 512.0)));
    grass_list[offset + 8u] = bits.x | (bits.y << 11u) | (bits.z << 21u);
//#endif
  }
}
