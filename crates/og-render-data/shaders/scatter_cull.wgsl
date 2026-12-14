// Scatter culling (scatter_cull.rs): each chunk's copies tested one by one
// before the passes that draw them, the survivors compacted, in order, into
// the frame's copy list and counted into the chunk's indirect draws.
//
// A copy goes when it stands past the scatter's distance along x and z or
// when the scatter's density map is below the copy's own value at its
// place. What is left is the chunk's second set, which the passes off the
// main camera draw (shadows, reflections, probe faces: a copy the camera
// does not see may still cast). The main camera's set, the first, also
// drops a copy whose bounding sphere (the mesh's radius times its scale,
// grown by the furthest the wind and the trample move it) is outside the
// view, or that the frame's depth pyramid (cull_gpu.rs, its occluders'
// farthest depth) covers everywhere it would draw.
//
// Each set is a region of the list per level of detail of the mesh, then
// one for the copies that draw as the card (the impostor), each with a
// draw of its own. A copy's level is its distance against the level's
// error (lod.rs: the level whose error is under the set's pixels on
// screen); a copy past the impostor distance is in the card's region only,
// so no pass runs the mesh's vertices for it, and one in the crossfade
// before it is in both. A copy within CULL_LOD_FADE past a level's switch
// is in that level's region and the finer one's, each written with the
// share of the dither it keeps in its look's zw (scatter_common.wgsl
// scatter_cut), so the levels cross over a band instead of popping.
//
// One workgroup per chunk of at most 1024 copies (scatter.rs CHUNK_CELLS
// squared), all of a frame's chunks whose copies share a page of the pool
// in one dispatch: each lane takes up to eight consecutive copies, a prefix sum
// over the lanes gives each its place in each region, so the lists keep
// the chunk's order on every run.

// scatter_cull.rs ViewGpu.
struct CullView {
  view_proj: mat4x4<f32>,       // the jittered view the pyramid was drawn with
  planes: array<vec4<f32>, 6>,  // inside: dot(xyz, p) + w >= 0
  camera: vec4<f32>,            // xyz: the camera (frame coordinates)
  sizes: vec4<u32>,             // x, y: the pyramid's base (the frame's pixels), z: its levels (0: no occlusion)
  lod: vec4<f32>,               // metres per metre of error: x camera, y second set; z extra range for a receding mesh
  wind: WindField,
  trample: vec4f,
};

// scatter_cull.rs ItemGpu: one chunk.
struct CullItem {
  to_terrain: mat4x4<f32>,  // the terrain's space from the frame's (its density map's uv)
  item: vec4<u32>,          // x: the chunk's first place in the list, y: its copies, z: its draws' row, w: 1 with a density map
  mesh: vec4<u32>,          // x: the mesh's index count, y: 1 when placed on the GPU (scatter_place.wgsl: its count follows its copies), z, w: its second and third levels' index counts
  shape: vec4<f32>,         // x: the mesh's radius about its origin, y: how far a copy moves at most (m), z: the scatter's distance (m), w: the distance past which a copy draws as the card (0: never)
  extent: vec4<f32>,        // xy: the terrain's size (its space), zw: the second and third levels' errors (m, at a copy's scale of 1)
  bins: vec4<u32>,          // x: the places each region holds, y: the mesh's levels (1 to 3), z: 1 with a card region, w: the sets (1: the main camera's only)
  bands: vec4<u32>,         // x: the first level the main camera's set has a region for, y: how many it has (0: no copy draws its mesh), zw: the second set's
  source: vec4<u32>,        // x: first vector in `copies`; y: mesh history (0 none, 1 initialise, 2 retain)
  offset: vec4<f32>,        // xyz: where the copies, placed about the terrain, stand in the frame
  root: vec4f,              // fade start, top, sway, recovery
  sphere: vec4f,            // baked model centre and radius (0 without an impostor)
};

// scatter_cull.rs ITEM_SLOT: a chunk's row, one per workgroup.
struct CullRow {
  @size(256) item: CullItem,
};

@group(0) @binding(0) var<uniform> view: CullView;
// The dispatch's chunks, a workgroup each.
@group(0) @binding(1) var<storage, read> items: array<CullRow>;
@group(0) @binding(2) var<storage, read_write> list: array<vec4<f32>>;
// Per chunk two sets of 20 words (CULL_SET_WORDS): three indexed indirect
// draws, one per level (index count, instances, first index, base vertex,
// first instance), then a plain one, the card's (vertices, instances,
// first vertex, first instance), then a pad holding the chunk's copies.
@group(0) @binding(3) var<storage, read_write> draws: array<u32>;
@group(0) @binding(4) var pyramid: texture_2d<f32>;
@group(0) @binding(5) var scatter_wind_tex: texture_2d<f32>;
@group(0) @binding(6) var scatter_trample_tex: texture_2d<f32>;
// A page of the pool the chunks' copies live in (scatter_cull.rs
// ChunkPool): each chunk's copies (instances.rs GpuTransform, four vectors
// each) from its `source`, a placed chunk's count after them.
@group(1) @binding(0) var<storage, read_write> copies: array<vec4<f32>>;
@group(2) @binding(0) var density_map: texture_2d<f32>;
@group(2) @binding(1) var density_sampler: sampler;

// 128 lanes (compatibility mode's most invocations a workgroup) of eight
// copies: a chunk's 1024 (scatter_cull.rs MAX_CHUNK_COPIES).
const CULL_LANES: u32 = 128u;
const CULL_PER_LANE: u32 = 8u;
const CULL_SET_WORDS: u32 = 20u;
// How far past a level's switch its finer level still draws, crossfading
// into it, as a share of the switch's distance (scatter_cull.rs
// LOD_FADE): the card's crossfade is the last tenth before it.
const CULL_LOD_FADE: f32 = 0.15;

// The workgroup's chunk.
var<private> item: CullItem;

// Vector `c` of the chunk's copy `k`.
fn cull_copy(k: u32, c: u32) -> vec4<f32> {
  return copies[item.source.x + k * 4u + c];
}

fn cull_outside(c: vec3<f32>, r: f32) -> bool {
  for (var i = 0; i < 6; i++) {
    if (!plane_keeps(view.planes[i], c, r)) { return true; }
  }
  return false;
}

// The box about the sphere behind the pyramid everywhere it covers
// (cull_hiz.wgsl).
fn cull_occluded(c: vec3<f32>, r: f32) -> bool {
  if (view.sizes.z == 0u) { return false; }
  let box = hiz_sphere(view.view_proj, c, r, vec2<f32>(view.sizes.xy));
  return hiz_hidden(box, view.sizes.xy, view.sizes.z);
}

// The regions copy `k` of the chunk is listed in, a bit each, and how far
// into the crossfade from its finer level it is (0: none): x in the main
// camera's set, y in the second.
struct CullRegions {
  sets: vec2<u32>,
  fade: vec2<f32>,
  lean: vec2f,
  near: f32,
};

// Clamp the last mesh share between the original approach fade and a
// delayed retreat fade. Reversing direction anywhere in the transition
// holds coverage instead of jumping to the other curve. The source look
// starts at zero on placement; store 1 + share in z, leaving w zero so
// whole-chunk draws still recognise the unculled transform.
fn cull_near(k: u32, d: f32, far: f32) -> f32 {
  if (far <= 0.0) { return 1.0; }
  let approach = 1.0 - smoothstep(0.9 * far, far, d);
  let index = item.source.x + k * 4u + 3u;
  let last = copies[index].z;
  var near = approach;
  if (item.source.y == 2u && last > 0.0) {
    let end = far * (1.0 + view.lod.z);
    let retreat = 1.0 - smoothstep(0.9 * end, end, d);
    near = clamp(last - 1.0, approach, retreat);
  }
  if (last != near + 1.0) { copies[index].z = near + 1.0; }
  return near;
}

fn cull_regions(k: u32) -> CullRegions {
  var none: CullRegions;
  let v0 = cull_copy(k, 0u);
  let v1 = cull_copy(k, 1u);
  let v2 = cull_copy(k, 2u);
  let at = v2.yzw + item.offset.xyz;
  let up = vec3f(v0.w, v1.xy);
  let scale = scatter_extent(v0.xyz, up, vec3f(v1.zw, v2.x));
  let flat = at.xz - view.camera.xz;
  let d2 = dot(flat, flat);
  let d = sqrt(d2);
  let near = cull_near(k, d, item.shape.w * scale);
  if (d2 > item.shape.z * item.shape.z) { return none; }
  if (item.item.w == 1u) {
    let local = (item.to_terrain * vec4<f32>(at, 1.0)).xyz;
    let uv = local.xz / item.extent.xy + 0.5;
    let q = vec2<i32>(round(local.xz * 64.0));
    let own = hash_to_unit(hash_lowbias(bitcast<u32>(q.x) ^ hash_lowbias(bitcast<u32>(q.y) + 0x9e3779b9u)));
    if (own >= textureSampleLevel(density_map, density_sampler, uv, 0.0).r) { return none; }
  }
  let size = scatter_size(d, item.root.x, item.shape.z, at.xz - item.offset.xz);
  if (size <= 0.0) { return none; }
  let card = select(0u, 1u, item.bins.z == 1u && near < 1.0);
  var sets = vec2<u32>(0u);
  var fade = vec2<f32>(0.0);
  for (var s = 0u; s < item.bins.w; s++) {
    // The set's regions: the levels the chunk's copies can draw, as the
    // CPU bounded them (scatter_cull.rs band), then the card's.
    let first = item.bands[s * 2u];
    let count = item.bands[s * 2u + 1u];
    sets[s] = card << count;
    if (count > 0u && near > 0.0) {
      var level = 0u;
      var switch_at = 0.0;
      for (var l = 1u; l < item.bins.y; l++) {
        let at_l = item.extent[l + 1u] * scale * view.lod[s];
        if (d > at_l) { level = l; switch_at = at_l; }
      }
      let held = clamp(level, first, first + count - 1u);
      sets[s] |= 1u << (held - first);
      // Within the band past its switch, the finer level too.
      let t = (d - switch_at) / max(CULL_LOD_FADE * switch_at, 1e-6);
      if (held == level && level > first && t < 1.0) {
        sets[s] |= 1u << (level - 1u - first);
        fade[s] = max(smoothstep(0.0, 1.0, t), 1e-3);
      }
    }
  }
  // The cook encloses the entire tree, not just its trunk. Test this
  // sphere about the crown rather than a tree-height ball at ground level.
  var centre = at;
  let axes = mat3x3f(v0.xyz, up, vec3f(v1.zw, v2.x));
  // A rotated copy under nonuniform scale can shear. The largest absolute
  // row sum of A^T A bounds its squared stretch, exact for orthogonal axes.
  let gram = transpose(axes) * axes;
  let sums = abs(gram[0]) + abs(gram[1]) + abs(gram[2]);
  let stretch = sqrt(max(sums.x, max(sums.y, sums.z)));
  var r = item.shape.x * stretch + item.shape.y;
  if (item.sphere.w > 0.0) {
    let shrink = max(size, 1e-4);
    centre += axes * item.sphere.xyz * shrink;
    r = item.sphere.w * stretch * shrink + item.shape.y;
  }
  if (cull_outside(centre, r) || cull_occluded(centre, r)) { sets.x = 0u; }
  var lean = vec2f(0.0);
  // Cards clamp their scale for invertibility. Leave that tiny tail to
  // the vertex path rather than changing the height tested for trample.
  if (any(sets != vec2u(0u)) && item.root.z > 0.0 && size >= 1e-4) {
    lean = scatter_lean(at, item.root.y * length(up * size), item.root.z, item.root.w, view.wind, view.trample, false);
  }
  return CullRegions(sets, fade, lean, near);
}

// Per lane, the copies it lists in each region of the two sets.
var<workgroup> lane_counts: array<array<vec4<u32>, 2>, CULL_LANES>;

fn cull_count(mask: u32) -> vec4<u32> {
  return (vec4<u32>(mask) >> vec4<u32>(0u, 1u, 2u, 3u)) & vec4<u32>(1u);
}

@compute @workgroup_size(CULL_LANES)
fn cull(@builtin(local_invocation_index) lane: u32, @builtin(workgroup_id) chunk: vec3<u32>) {
  item = items[chunk.x].item;
  var n = item.item.y;
  if (item.mesh.y == 1u) {
    // scatter_place.wgsl PLACE_TAIL: its indexed draw's instances.
    n = min(bitcast<u32>(cull_copy(1024u, 0u).y), n);
  }
  var kept: array<vec2<u32>, CULL_PER_LANE>;
  var faded: array<vec2<f32>, CULL_PER_LANE>;
  var looks: array<vec4f, CULL_PER_LANE>;
  var mine: array<vec4<u32>, 2>;
  // Spread sparse buckets across lanes without changing source order.
  let stride = (n + CULL_LANES - 1u) / CULL_LANES;
  let start = lane * stride;
  let length_here = min(start + stride, n) - min(start, n);
  for (var j = 0u; j < length_here; j++) {
    let c = cull_regions(start + j);
    kept[j] = c.sets;
    faded[j] = c.fade;
    looks[j] = vec4f(c.lean, 0.0, 1.0 + c.near);
    mine[0] += cull_count(kept[j].x);
    mine[1] += cull_count(kept[j].y);
  }
  lane_counts[lane] = mine;
  workgroupBarrier();
  // An inclusive scan over the lanes (Hillis and Steele).
  for (var step = 1u; step < CULL_LANES; step <<= 1u) {
    // Explicitly reset every iteration: Chrome retained an implicit
    // initializer's previous addend when lane < step, corrupting offsets
    // in the list even though the last lane's total stayed correct.
    var add = array<vec4<u32>, 2>(vec4<u32>(0u), vec4<u32>(0u));
    if (lane >= step) { add = lane_counts[lane - step]; }
    workgroupBarrier();
    lane_counts[lane][0] += add[0];
    lane_counts[lane][1] += add[1];
    workgroupBarrier();
  }
  // The regions before the set's own: the main camera's set's.
  var before = 0u;
  for (var s = 0u; s < item.bins.w; s++) {
    let levels = item.bands[s * 2u + 1u];
    let regions = levels + item.bins.z;
    var at = lane_counts[lane][s] - mine[s];
    for (var j = 0u; j < length_here; j++) {
      let k = start + j;
      let t = faded[j][s];
      // The finer of a crossfade's two levels: its lowest region.
      let finer = firstTrailingBit(kept[j][s]);
      for (var r = 0u; r < regions; r++) {
        if ((kept[j][s] & (1u << r)) == 0u) { continue; }
        let to = item.item.x + (before + r) * item.bins.x + at[r];
        for (var c = 0u; c < 3u; c++) {
          list[to * 4u + c] = cull_copy(k, c);
        }
        // Signed level cut in z; the mesh share in w is identical in
        // both sets and on the card (scatter_common.wgsl scatter_near).
        var look = looks[j];
        if (t > 0.0 && r < levels) {
          look.z = select(1.0 - t, -t, r == finer);
        }
        list[to * 4u + 3u] = look;
        at[r] += 1u;
      }
    }
    before += regions;
  }
  if (lane == CULL_LANES - 1u) {
    let counts = vec3<u32>(item.mesh.x, item.mesh.z, item.mesh.w);
    for (var s = 0u; s < 2u; s++) {
      let total = lane_counts[lane][s];
      let row = item.item.z * 2u * CULL_SET_WORDS + s * CULL_SET_WORDS;
      let first = item.bands[s * 2u];
      let count = item.bands[s * 2u + 1u];
      for (var l = 0u; l < 3u; l++) {
        let listed = l >= first && l < first + count && s < item.bins.w;
        draws[row + l * 5u] = counts[l];
        draws[row + l * 5u + 1u] = select(0u, total[min(max(l, first) - first, 3u)], listed);
        draws[row + l * 5u + 2u] = 0u;
        draws[row + l * 5u + 3u] = 0u;
        draws[row + l * 5u + 4u] = 0u;
      }
      // The card's vertices (scatter.rs IMPOSTOR_CARD_VERTICES).
      draws[row + 15u] = 10u;
      draws[row + 16u] = select(0u, total[count], item.bins.z == 1u && s < item.bins.w);
      draws[row + 17u] = 0u;
      draws[row + 18u] = 0u;
      // The pad: the chunk's copies, before any was culled (scatter_cull.rs
      // ScatterCounts reads them back; no draw reads it).
      draws[row + 19u] = n;
    }
  }
}
