// The camera's drawn clusters as an index list (meshlet_gpu/reuse.rs): the
// value of a corner is its cluster's place among its batch's work items
// (x 256) plus the first corner of the cluster at the same vertex, so the
// corners at one vertex are one index and the GPU shades them once.
//
// `rows` gives each batch a run of the list from the clusters the cull
// kept, in row order, until the list is full: what is past it keeps the
// unindexed draw, its first vertex naming the place of the first (a device
// without `indirect-first-instance` skips a draw with a first instance).
// `write` fills the runs, a workgroup per cluster; a
// corner past a cluster's triangles repeats its first (no area).
struct Row {
  // DrawIndexedIndirect, then DrawIndirect of the clusters past the list.
  index_count: u32,
  instances: u32,
  first_index: u32,
  base_vertex: u32,
  first_instance: u32,
  clusters: u32,
  pad0: u32,
  pad1: u32,
  rest: vec4<u32>,
};
struct Rows {
  // DispatchWorkgroupsIndirect of `write`, then the clusters listed.
  dispatch: vec4<u32>,
  // Listed, past the list, 0, 0.
  counts: vec4<u32>,
  rows: array<Row>,
};
const CORNERS: u32 = 192u;
const PER_ROW: u32 = 65535u;

@group(0) @binding(0) var<uniform> params: vec4<u32>; // rows, clusters the list holds
@group(0) @binding(1) var<storage, read> draws: array<vec4<u32>>;
@group(0) @binding(2) var<storage, read_write> table: Rows;

@compute @workgroup_size(1)
fn rows() {
  var at = 0u;
  var past = 0u;
  for (var r = 0u; r < params.x; r++) {
    let n = draws[r].y;
    let k = min(n, params.y - at);
    table.rows[r] = Row(k * CORNERS, min(k, 1u), at * CORNERS, 0u, 0u, k, 0u, 0u, vec4<u32>(CORNERS, n - k, k * 256u, 0u));
    at += k;
    past += n - k;
  }
  table.dispatch = vec4<u32>(min(at, PER_ROW), (at + PER_ROW - 1u) / PER_ROW, min(at, 1u), at);
  table.counts = vec4<u32>(at, past, 0u, 0u);
}

@group(1) @binding(0) var<uniform> list: vec4<u32>; // params
@group(1) @binding(1) var<storage, read> runs: Rows;
// BatchRow's two vec4s, as in meshlet_cull.wgsl.
@group(1) @binding(2) var<storage, read> batches: array<vec4<u32>>;
@group(1) @binding(3) var<storage, read> items: array<vec2<u32>>;
@group(1) @binding(4) var<storage, read> clusters: array<vec4<u32>>;
@group(1) @binding(5) var<storage, read> corners: array<u32>;
@group(1) @binding(6) var<storage, read_write> indices: array<u32>;

// First index, triangles, the cluster's bits of its values.
var<workgroup> shared_cluster: vec3<u32>;

@compute @workgroup_size(64)
fn write(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_index) tri: u32) {
  let n = wid.x + wid.y * PER_ROW;
  if (tri == 0u && n < runs.counts.x) {
    var lo = 0u;
    var hi = list.x - 1u;
    loop {
      if (lo >= hi) { break; }
      let mid = (lo + hi + 1u) / 2u;
      if (runs.rows[mid].first_index <= n * CORNERS) { lo = mid; } else { hi = mid - 1u; }
    }
    let k = n - runs.rows[lo].first_index / CORNERS;
    let c = clusters[items[batches[lo * 2u].w + k].y * 3u];
    shared_cluster = vec3<u32>(c.x, c.y, k << 8u);
  }
  let c = workgroupUniformLoad(&shared_cluster);
  if (n >= runs.counts.x) { return; }
  for (var j = 0u; j < 3u; j++) {
    let corner = tri * 3u + j;
    var v = c.z;
    if (tri < c.y) { v |= corners[c.x + corner] >> 24u; }
    indices[n * CORNERS + corner] = v;
  }
}
