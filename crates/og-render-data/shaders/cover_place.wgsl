// A cover chunk's copies (cover/place.rs): after the kernel's passes
// (og-cover grid.wgsl: darts, resolve and emit per rule, every rule of the
// chunk's footprint chain), `cover_chunk` stands the chunk's own rule's
// kept cells on the ground (og-cover copy.wgsl `cover_shape`), in cell
// order compacted by a prefix sum, into the chunk's slot of the cull's
// pool, and writes its two draws after them. Composed after terrain.wgsl
// (group 1), the kernel (group 0) with cover_ground.wgsl as its host.

// cover/place.rs ChunkGpu.
struct CoverChunk {
  model: mat4x4<f32>,  // the terrain's space to the frame's, less its place
  origin: vec4<f32>,   // xz: the job's own.lo in the terrain's space (m)
  counts: vec4<u32>,   // rule in placement order, rule cells, mesh indices, all job cells
  individual: vec4<u32>,  // which of how many unlike plants this draws
};

// The chunk's copies (instances.rs GpuTransform, four vectors each), then
// at COVER_TAIL its draws: an indexed indirect draw and a plain one.
@group(2) @binding(0) var<storage, read_write> out: array<vec4<f32>>;
@group(2) @binding(1) var<uniform> chunk: CoverChunk;

@compute @workgroup_size(64)
fn cover_clear(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) n: vec3<u32>) {
  let slot = cover_slot(id, n);
  if (slot < chunk.counts.w) { cover_cells[slot] = vec4<u32>(0u); }
}

// The placement reads no rasters of its own (a density map thins in the cull).
fn cover_texel_extra(raster: u32, c: u32, r: u32) -> u32 {
  return 0u;
}

@compute @workgroup_size(64)
fn cover_dart_sites(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) n: vec3<u32>) {
  let slot = cover_slot(id, n);
  if (slot >= arrayLength(&cover_dart_buf)) { return; }
  let k = cover_step.x;
  var request = vec4<u32>(COVER_NONE);
  if (slot < cover_step.w && cover_cells[cover_job.rules[k].place.x + slot].w == 0u) {
    request = vec4<u32>(cover_dart_site(k, slot).xy, k, 0u);
  }
  cover_dart_buf[slot] = request;
}

fn cover_dart_chance(slot: u32, k: u32, x: i32, z: i32) -> vec2<u32> {
  return cover_dart_buf[slot].zw;
}

// 128 lanes (compatibility mode's most invocations a workgroup) of eight
// cells a round: scatter_cull.rs MAX_CHUNK_COPIES copies at most.
const COVER_LANES: u32 = 128u;
const COVER_PER_LANE: u32 = 8u;
// scatter_cull.rs MAX_CHUNK_COPIES: the chunk's draws' first vector.
const COVER_TAIL: u32 = 4096u;
const COVER_MAX_COPIES: u32 = 1024u;

var<workgroup> lane_counts: array<u32, COVER_LANES>;

// Where a copy of shape `s` stands on the terrain, in field coordinates.
fn cover_foot(s: CoverShaped) -> vec2<f32> {
  return (chunk.origin.xz + s.at.xz - terrain_min()) / terrain_cell();
}

// Whether a cell's record is a copy this draws.
fn cover_mine(k: u32, rec: vec4<u32>) -> bool {
  if (rec.z == 0u || (cover_draw16(rec.w, 70u) * chunk.individual.y) >> 16u != chunk.individual.x) {
    return false;
  }
  // The kernel asks at the middle of a terrain's cell whether what is laid over
  // a cut reaches it: one out past the edge there would stand over the cut.
  return terrain.ring.w == 0u || !terrain_gone(cover_foot(cover_shape(k, rec)));
}

// A kept record's transform columns in the frame.
fn cover_columns(k: u32, rec: vec4<u32>) -> array<vec3<f32>, 4> {
  let s = cover_shape(k, rec);
  let q = s.rotation;
  let x2 = q.x + q.x;
  let y2 = q.y + q.y;
  let z2 = q.z + q.z;
  let xx = q.x * x2;
  let xy = q.x * y2;
  let xz = q.x * z2;
  let yy = q.y * y2;
  let yz = q.y * z2;
  let zz = q.z * z2;
  let wx = q.w * x2;
  let wy = q.w * y2;
  let wz = q.w * z2;
  let m = mat3x3<f32>(chunk.model[0].xyz, chunk.model[1].xyz, chunk.model[2].xyz);
  var c: array<vec3<f32>, 4>;
  c[0] = m * (vec3<f32>(1.0 - (yy + zz), xy + wz, xz - wy) * s.scale.x);
  c[1] = m * (vec3<f32>(xy - wz, 1.0 - (xx + zz), yz + wx) * s.scale.y);
  c[2] = m * (vec3<f32>(xz + wy, yz - wx, 1.0 - (xx + yy)) * s.scale.z);
  var local = vec3<f32>(chunk.origin.x, 0.0, chunk.origin.z) + s.at;
  local.y += cover_ground_height(cover_foot(s));
  c[3] = (chunk.model * vec4<f32>(local, 1.0)).xyz;
  return c;
}

@compute @workgroup_size(COVER_LANES)
fn cover_chunk(@builtin(local_invocation_index) lane: u32) {
  let k = chunk.counts.x;
  let n = chunk.counts.y;
  let first = cover_job.rules[k].place.x;
  var placed = 0u;
  let rounds = (n + COVER_LANES * COVER_PER_LANE - 1u) / (COVER_LANES * COVER_PER_LANE);
  for (var w = 0u; w < rounds; w++) {
    var mine = 0u;
    for (var j = 0u; j < COVER_PER_LANE; j++) {
      let slot = (w * COVER_LANES + lane) * COVER_PER_LANE + j;
      if (slot < n && cover_mine(k, cover_copies[first + slot])) { mine += 1u; }
    }
    lane_counts[lane] = mine;
    workgroupBarrier();
    // An inclusive scan over the lanes (Hillis and Steele).
    for (var step = 1u; step < COVER_LANES; step <<= 1u) {
      var add = 0u;
      if (lane >= step) { add = lane_counts[lane - step]; }
      workgroupBarrier();
      lane_counts[lane] += add;
      workgroupBarrier();
    }
    var at = placed + lane_counts[lane] - mine;
    for (var j = 0u; j < COVER_PER_LANE; j++) {
      let slot = (w * COVER_LANES + lane) * COVER_PER_LANE + j;
      if (slot >= n) { break; }
      let rec = cover_copies[first + slot];
      if (!cover_mine(k, rec)) { continue; }
      if (at < COVER_MAX_COPIES) {
        let c = cover_columns(k, rec);
        // instances.rs GpuTransform: the columns' xyz, layer 0, no look.
        out[at * 4u] = vec4<f32>(c[0], c[1].x);
        out[at * 4u + 1u] = vec4<f32>(c[1].yz, c[2].xy);
        out[at * 4u + 2u] = vec4<f32>(c[2].z, c[3]);
        out[at * 4u + 3u] = vec4<f32>(0.0);
      }
      at += 1u;
    }
    placed += lane_counts[COVER_LANES - 1u];
    workgroupBarrier();
  }
  if (lane == COVER_LANES - 1u) {
    let total = bitcast<f32>(min(placed, COVER_MAX_COPIES));
    out[COVER_TAIL] = vec4<f32>(bitcast<f32>(chunk.counts.z), total, 0.0, 0.0);
    // The card's draw: its vertices (scatter.rs IMPOSTOR_CARD_VERTICES).
    out[COVER_TAIL + 1u] = vec4<f32>(0.0, bitcast<f32>(10u), total, 0.0);
    out[COVER_TAIL + 2u] = vec4<f32>(0.0);
  }
}
