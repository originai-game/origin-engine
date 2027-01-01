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
  camera: vec4<f32>,            // xyz: the camera (frame coordinates), w: use indirect first instance
  sizes: vec4<u32>,             // xy: pyramid size, z: levels (0: no occlusion), w: non-probe chunks
  lod: vec4<f32>,               // metres per metre of error: x camera, y second set; z retreat range, w off-camera mesh tolerance
  wind: array<FoliageWind, 2>,
  trample: vec4f,
  shadow_error: vec4f,          // metres per cascade texel times the biased vegetation tolerance
  cascades: array<array<vec4f, 12>, 4>, // receiver volumes swept towards the sun
  across: vec4f,                // how far across the sun from its box's middle each cascade shades (m)
  receivers: vec4f,             // radius about the camera, zero for a different anchor or a held overlay
};

// scatter_cull.rs ItemGpu: one chunk.
struct CullItem {
  to_terrain: mat4x4<f32>,  // the terrain's space from the frame's (its density map's uv)
  item: vec4<u32>,          // x: the chunk's first place in the list, y: its copies, z: its draws' row, w: 1 with a density map
  index_count: u32,         // the mesh's
  placed: u32,              // 1 when placed on the GPU (scatter_place.wgsl: its count follows its copies)
  extent: vec2<f32>,        // the terrain's size (its space)
  shape: vec4<f32>,         // x: the mesh's radius about its origin, y: how far a copy moves at most (m), z: the scatter's distance (m), w: the distance past which a copy draws as the card (0: never)
  counts: vec4<u32>,        // the coarser levels' index counts, finest first
  errors: vec4<f32>,        // their errors (m, at a copy's scale of 1)
  bins: vec4<u32>,          // x: places per region, y: mesh levels, z: card bits (general, cascade), 4 when its shadow is drawn anew each frame, then a byte a general set: its first level with a region and, four bits up, how many it has (0: no copy draws its mesh), w: general sets
  source: vec4<u32>,        // x: first vector in `copies`; y: mesh history (0 none, 1 initialise, 2 retain); z: split cascades; w: mesh stride in transforms
  offset: vec4<f32>,        // xyz: terrain offset, w: cube/camera focal ratio (0 for camera)
  root: vec4f,              // fade start, top, sway, recovery
  sphere: vec4f,            // baked model centre and radius (0 without an impostor)
  rest: array<vec4f, 2>,    // centre, kind (1 foliage box, -1 root rotation, 0 unknown); half extent, travel per unit lean
};

// scatter_cull.rs ITEM_SLOT: a chunk's row, one per workgroup.
struct CullRow {
  @size(256) item: CullItem,
};

@group(0) @binding(0) var<uniform> view: CullView;
// The dispatch's chunks, a workgroup each.
@group(0) @binding(1) var<storage, read> items: array<CullRow>;
@group(0) @binding(2) var<storage, read_write> list: array<vec4<f32>>;
// Per chunk two general sets and four cascade sets of 30 words (CULL_SET_WORDS): five indexed indirect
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
// The levels a mesh has at most (scatter_cull.rs SCATTER_LEVELS), its draws
// before the card's, and the bits a set's regions take in a mask.
const CULL_LEVELS: u32 = 5u;
const CULL_REGIONS: u32 = CULL_LEVELS + 1u;
const CULL_SET_WORDS: u32 = CULL_REGIONS * 5u;
const CULL_SETS: u32 = 6u;
// How far past a level's switch its finer level still draws, crossfading
// into it, as a share of the switch's distance (scatter_cull.rs
// LOD_FADE): the card's crossfade is the last tenth before it.
const CULL_LOD_FADE: f32 = 0.15;

// The farthest the lit shaders read the sun's map across it from a point
// (m; shadow_sun.wgsl FILL_STEPS: its filter reads nearer).
const SUN_ASIDE: f32 = 2.5;

// The workgroup's chunk, and the sets it can list a copy in, a bit each.
var<private> item: CullItem;
var<private> chunk_sets: u32;

// A chunk outside the view, behind the pyramid or clear of a light's box
// has no copy to test for that set. One with a card is left to its copies:
// the card's sphere is the whole model's, the chunk's only this part's.
fn cull_chunk_sets() -> u32 {
  var sets = (1u << (item.bins.w + item.source.z)) - 1u;
  if (item.offset.w > 0.0 || item.sphere.w > 0.0) { return sets; }
  let bounds = transpose(item.to_terrain)[1];
  if (cull_outside(bounds.xyz, bounds.w) || cull_occluded(bounds.xyz, bounds.w)) { sets &= ~1u; }
  for (var i = 0u; i < item.source.z; i++) {
    for (var p = 0u; p < 12u; p++) {
      if (!plane_keeps(view.cascades[i][p], bounds.xyz, bounds.w)) { sets &= ~(4u << i); break; }
    }
  }
  return sets;
}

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
// into the crossfade from its finer level it is (0: none). The camera
// occupies x; y packs the general off-camera set then CULL_REGIONS bits per light box.
struct CullRegions {
  sets: vec2<u32>,
  fade: array<f32, CULL_SETS>,
  lean: vec2f,
  near: f32,
  shadow_near: vec4f,
  roots: array<FoliageRoot, 2>,
  tone: vec2f,
};

// Clamp the last mesh share between the original approach fade and a
// delayed retreat fade. Reversing direction anywhere in the transition
// holds coverage instead of jumping to the other curve. The source look
// starts at zero on placement; store 1 + share in z, leaving w zero so
// whole-chunk draws still recognise the unculled transform.
fn cull_near(k: u32, d: f32, far: f32) -> f32 {
  if (far <= 0.0) { return 1.0; }
  let approach = 1.0 - smoothstep(0.9 * far, far, d);
  // A cube's six faces share a list, never the camera's history word.
  if (item.source.y == 0u) { return approach; }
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

// Adjacent chunks of a mesh level form one multi-draw. Probes follow
// the readback prefix with their own per-chunk arguments (draw_word in Rust).
fn draw_word(s: u32, level: u32) -> u32 {
  let i = item.item.z;
  if (i < view.sizes.w) { return (s * CULL_SET_WORDS + level * 5u) * view.sizes.w + i * 5u; }
  return (i * CULL_SETS + s) * CULL_SET_WORDS + level * 5u;
}

// First level, mesh regions, card regions. Match Culled::band.
fn cull_band(s: u32) -> vec3u {
  if (s >= 2u) { return vec3u(0u, item.bins.y, (item.bins.z >> 1u) & 1u); }
  let band = item.bins.z >> (8u * s + 8u);
  return vec3u(band & 15u, (band >> 4u) & 15u, item.bins.z & 1u);
}

// Whether a caster's sphere can shade what cascade `i` does, a ball inside
// its box (planes 0 to 3 its sides): no point reads the box's corners.
fn cull_shades(i: u32, c: vec3f, r: f32) -> bool {
  let p = &view.cascades[i];
  let at = vec4f(c, 1.0);
  let off = 0.5 * vec2f(dot((*p)[0], at) - dot((*p)[1], at), dot((*p)[2], at) - dot((*p)[3], at));
  return length(off) <= view.across[i] + r + SUN_ASIDE;
}

// Whether the chunk's shadow is drawn anew each frame, so that what shades
// nothing in view may be left out: a kept one must survive a camera turn.
fn cull_redrawn() -> bool {
  return (item.bins.z & 4u) != 0u;
}

// The same ray must reach the cascade's ball and all six view half-spaces
// at once. Expand both by the caster radius and the sun filter's reach.
// Plane 4 of the orthographic light box points away from the sun.
fn reaches_receiver(i: u32, c: vec3f, radius: f32) -> bool {
  let ray = view.cascades[i][4].xyz;
  let rel = c - view.camera.xyz;
  let closest = -dot(rel, ray);
  let side = rel + ray * closest;
  let pad = radius + SUN_ASIDE;
  let outer = view.receivers[i] + pad;
  let span = outer * outer - dot(side, side);
  if (span < 0.0) { return false; }
  let half = sqrt(span);
  var lo = max(0.0, closest - half);
  var hi = closest + half;
  for (var j = 0u; j < 6u; j++) {
    let plane = view.planes[j];
    let speed = dot(plane.xyz, ray);
    if (abs(speed) < 1e-6) { continue; }
    let t = -(dot(plane, vec4f(c, 1.0)) + pad) / speed;
    if (speed > 0.0) { lo = max(lo, t); }
    else { hi = min(hi, t); }
  }
  return lo <= hi;
}

fn cull_wind_field(slot: u32) -> WindField {
  let f = &view.wind[slot].field;
  return WindField((*f).dir, (*f).travel, (*f).time, (*f).grid, (*f).grid_outer);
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
  let cube = item.offset.w > 0.0;
  // Density uses only xz, leaving the y row for a cube's eye and face, or
  // the chunk's own bounds (cull_chunk_sets).
  let eye = transpose(item.to_terrain)[1];
  let delta = abs(at - eye.xyz);
  let depth = select(d, max(delta.x, max(delta.y, delta.z)), cube);
  let near = cull_near(k, depth, item.shape.w * scale);
  if (d2 > item.shape.z * item.shape.z) { return none; }
  if (item.item.w == 1u) {
    let local = (item.to_terrain * vec4<f32>(at, 1.0)).xyz;
    let uv = local.xz / item.extent + 0.5;
    let q = vec2<i32>(round(local.xz * 64.0));
    let own = hash_to_unit(hash_lowbias(bitcast<u32>(q.x) ^ hash_lowbias(bitcast<u32>(q.y) + 0x9e3779b9u)));
    if (own >= textureSampleLevel(density_map, density_sampler, uv, 0.0).r) { return none; }
  }
  let size = scatter_size(d, item.root.x, item.shape.z, at.xz - item.offset.xz);
  if (size <= 0.0) { return none; }
  let card = select(0u, item.bins.z & 1u, near < 1.0);
  // The cook encloses the entire tree, not just its trunk. Test this
  // sphere about the crown rather than a tree-height ball at ground level.
  var centre = at;
  let axes = mat3x3f(v0.xyz, up, vec3f(v1.zw, v2.x));
  // A rotated copy under nonuniform scale can shear. The largest absolute
  // row sum of A^T A bounds its squared stretch, exact for orthogonal axes.
  let gram = transpose(axes) * axes;
  let sums = abs(gram[0]) + abs(gram[1]) + abs(gram[2]);
  let stretch = sqrt(max(sums.x, max(sums.y, sums.z)));
  var r = item.shape.x * stretch;
  if (item.sphere.w > 0.0) {
    let shrink = max(size, 1e-4);
    centre += axes * item.sphere.xyz * shrink;
    r = item.sphere.w * stretch * shrink;
  }
  var sets = vec2<u32>(0u);
  var fade: array<f32, CULL_SETS>;
  var shadow_near = vec4f(near);
  for (var s = 0u; s < item.bins.w + item.source.z; s++) {
    if ((chunk_sets & (1u << s)) == 0u) { continue; }
    let band = cull_band(s);
    let first = band.x;
    let count = band.y;
    var distance = depth;
    var factor = 1.0;
    var share = near;
    if (s < 2u) {
      factor = view.lod[s] * select(1.0, item.offset.w, cube);
    } else {
      // Orthographic light: compare scaled cooked errors directly in metres.
      // The baked atlas uses the stricter camera tolerance. All parts use
      // the same error and share, but only the owner emits the whole tree.
      let error = view.shadow_error[s - 2u];
      if (!cull_shades(s - 2u, centre, r + item.shape.y)) { continue; }
      // Without a foliage box the whole sphere covers meshes and cards.
      if (item.rest[0].w <= 0.0 && cull_redrawn() && view.receivers[s - 2u] > 0.0
          && !reaches_receiver(s - 2u, centre, r + item.shape.y)) { continue; }
      distance = error * view.lod.w;
      let atlas = item.shape.w * scale / view.lod.x;
      // A card in the camera can still throw a fine mesh shadow.
      if (atlas > 0.0) { share = 1.0 - smoothstep(0.9 * atlas, atlas, error); }
      shadow_near[s - 2u] = share;
    }
    var mask = select(0u, band.z << count, share < 1.0);
    if (count > 0u && share > 0.0) {
      var level = 0u;
      var switch_at = 0.0;
      for (var l = 1u; l < item.bins.y; l++) {
        let at_l = item.errors[l - 1u] * scale * factor;
        if (distance > at_l) { level = l; switch_at = at_l; }
      }
      let held = clamp(level, first, first + count - 1u);
      mask |= 1u << (held - first);
      // Within the band past its switch, the finer level too. A cascade's
      // error is its texel's, whatever the camera does: nothing to fade.
      let t = (distance - switch_at) / max(CULL_LOD_FADE * switch_at, 1e-6);
      if (held == level && level > first && t < 1.0 && s < 2u) {
        mask |= 1u << (level - 1u - first);
        fade[s] = max(smoothstep(0.0, 1.0, t), 1e-3);
      }
    }
    if (s == 0u) { sets.x = mask; }
    else { sets.y |= mask << (CULL_REGIONS * (s - 1u)); }
  }
  if (all(sets == vec2u(0u))) { return none; }
  var lean = vec2f(0.0);
  var margin = item.shape.y;
  // Cards clamp their scale for invertibility. Leave that tiny tail to
  // the vertex path rather than changing the height tested for trample.
  if (any(sets != vec2u(0u)) && item.root.z > 0.0 && size >= 1e-4) {
    lean = scatter_lean(at, item.root.y * length(up * size), item.root.z, item.root.w, cull_wind_field(0u), view.trample, false);
    if (!cube && card == 0u && item.rest[0].w < 0.0) {
      margin = min(margin, 1.11 * length(item.sphere.xyz) * length(lean) * stretch * size);
    }
  }
  r += margin;
  // A single 90-degree face has four diagonal side planes. Keep spheres
  // straddling an edge on both faces. Zero shares the list across faces.
  let single = cube && eye.w > 0.0;
  var forward = vec3f(0.0);
  if (single) {
    let face = u32(eye.w) - 1u;
    forward[face / 2u] = select(1.0, -1.0, (face & 1u) != 0u);
    let v = centre - eye.xyz;
    let z = dot(v, forward);
    let side = abs(v - z * forward);
    if (max(side.x, max(side.y, side.z)) > z + 1.414214 * r) { return none; }
  }
  if (!cube && sets.x != 0u && (cull_outside(centre, r) || cull_occluded(centre, r))) { sets.x = 0u; }
  // The owner may be just the trunk. Only the whole model's swept
  // sphere can reject its card, never the part box below.
  for (var i = 0u; i < item.source.z; i++) {
    let bit = 1u << (CULL_REGIONS * (i + 1u) + item.bins.y);
    if ((sets.y & bit) == 0u) { continue; }
    if (item.rest[0].w > 0.0 && view.receivers[i] > 0.0 && !reaches_receiver(i, centre, r)) { sets.y &= ~bit; continue; }
    for (var p = 0u; p < 12u; p++) {
      if (!plane_keeps(view.cascades[i][p], centre, r)) { sets.y &= ~bit; break; }
    }
  }
  // The camera's two passes share this list. Project the part's box onto
  // each plane in model space, including its actual wind and trample.
  // Keep the card (it represents every part). The upper bits of y
  // carry the off-camera mesh levels for each cascade independently.
  let meshes = (1u << cull_band(0u).y) - 1u;
  let casters = (1u << item.bins.y) - 1u;
  if ((!cube || single) && item.rest[0].w > 0.0) {
    let c = at + axes * item.rest[0].xyz * size;
    let margin = item.rest[1].w * length(lean);
    for (var v = 0u; v <= item.source.z; v++) {
      let bits = casters << (CULL_REGIONS * v);
      if (select(sets.y & bits, sets.x & meshes, v == 0u) == 0u) { continue; }
      var keep = true;
      if (size >= 1e-4) {
        if (v > 0u && cull_redrawn() && view.receivers[v - 1u] > 0.0) {
          let radius = stretch * size * (length(item.rest[1].xyz) + margin);
          if (!reaches_receiver(v - 1u, c, radius)) { sets.y &= ~bits; continue; }
        }
        for (var p = 0u; p < select(select(12u, 6u, v == 0u), 4u, single); p++) {
          var plane: vec4f;
          if (single) {
            let a = select(forward.yzx, forward.zxy, p > 1u);
            let normal = forward + select(a, -a, (p & 1u) != 0u);
            plane = vec4f(normal, -dot(normal, eye.xyz));
          } else if (v == 0u) { plane = view.planes[p]; }
          else { plane = view.cascades[v - 1u][p]; }
          let n = transpose(axes) * plane.xyz;
          let reach = size * (dot(abs(n), item.rest[1].xyz) + length(n) * margin);
          if (!plane_keeps(plane, c, reach + 0.001)) { keep = false; break; }
        }
      }
      if (v == 0u) {
        if (!keep) { sets.x &= ~meshes; }
      } else if (!keep) {
        sets.y &= ~bits;
      }
    }
  }
  var roots: array<FoliageRoot, 2>;
  var tone: vec2f;
  if (item.source.w == 2u && any(shadow_near > vec4f(0.0)) && any(sets != vec2u(0u))) {
    tone = scatter_tone(at.xz - item.offset.xz);
    let moved = vec3f(item.to_terrain[0].w, item.to_terrain[1].w, item.to_terrain[2].w);
    let tall = item.root.y * length(up * size);
    for (var frame = 0u; frame < 2u; frame++) {
      let base = select(at, at - moved, frame == 1u);
      let w = &view.wind[frame];
      var wind = FoliageWind((*w).dir_strength, (*w).gust_top, (*w).origin, cull_wind_field(frame));
      wind.gust_top.y = item.root.y;
      var tilt = lean;
      if (frame == 1u || size < 1e-4) {
        tilt = scatter_lean(base, tall, item.root.z, item.root.w, wind.field, view.trample, frame == 1u);
      }
      let model = mat4x4f(vec4f(axes[0] * size, 0.0), vec4f(up * size, 0.0), vec4f(axes[2] * size, 0.0), vec4f(base, 1.0));
      roots[frame] = foliage_root(model, wind, tilt);
    }
    // All mesh passes use the same terrain-relative fade as this cull.
    roots[0].trunk.w = size;
  }
  return CullRegions(sets, fade, lean, near, shadow_near, roots, tone);
}

// Per lane, the copies it lists in each region of the active sets: two
// regions a word, then in w those it lists at all. A chunk's 1024 copies
// at most cannot carry a prefix sum across the halves.
var<workgroup> lane_counts: array<array<vec4<u32>, CULL_SETS>, CULL_LANES>;

fn set_mask(bits: vec2u, s: u32) -> u32 {
  if (s == 0u) { return bits.x; }
  return (bits.y >> (CULL_REGIONS * (s - 1u))) & ((1u << CULL_REGIONS) - 1u);
}

fn cull_count(mask: u32) -> vec4<u32> {
  let low = (vec3u(mask) >> vec3u(0u, 2u, 4u)) & vec3u(1u);
  let high = (vec3u(mask) >> vec3u(1u, 3u, 5u)) & vec3u(1u);
  // Count a fading copy only once.
  return vec4u(low | (high << vec3u(16u)), select(0u, 1u, mask != 0u));
}

fn region_count(counts: vec4u, region: u32) -> u32 {
  return (counts[region >> 1u] >> (16u * (region & 1u))) & 65535u;
}

@compute @workgroup_size(CULL_LANES)
fn cull(@builtin(local_invocation_index) lane: u32, @builtin(workgroup_id) chunk: vec3<u32>) {
  item = items[chunk.x].item;
  var n = item.item.y;
  if (item.placed == 1u) {
    // scatter_place.wgsl PLACE_TAIL: its indexed draw's instances.
    n = min(bitcast<u32>(cull_copy(1024u, 0u).y), n);
  }
  var kept: array<vec2<u32>, CULL_PER_LANE>;
  var faded: array<array<f32, CULL_SETS>, CULL_PER_LANE>;
  var shares: array<vec4f, CULL_PER_LANE>;
  var looks: array<vec4f, CULL_PER_LANE>;
  var tones: array<vec2f, CULL_PER_LANE>;
  var roots: array<array<FoliageRoot, 2>, CULL_PER_LANE>;
  let sets = item.bins.w + item.source.z;
  var mine: array<vec4<u32>, CULL_SETS>;
  // Spread sparse buckets across lanes without changing source order.
  let stride = (n + CULL_LANES - 1u) / CULL_LANES;
  let start = lane * stride;
  chunk_sets = cull_chunk_sets();
  let length_here = select(min(start + stride, n) - min(start, n), 0u, chunk_sets == 0u);
  for (var j = 0u; j < length_here; j++) {
    let c = cull_regions(start + j);
    kept[j] = c.sets;
    faded[j] = c.fade;
    shares[j] = c.shadow_near;
    looks[j] = vec4f(c.lean, 0.0, 1.0 + c.near);
    tones[j] = c.tone;
    roots[j] = c.roots;
    for (var s = 0u; s < sets; s++) {
      mine[s] += cull_count(set_mask(c.sets, s));
    }
  }
  lane_counts[lane] = mine;
  workgroupBarrier();
  // An inclusive scan over the lanes (Hillis and Steele).
  for (var step = 1u; step < CULL_LANES; step <<= 1u) {
    // Explicitly reset every iteration: Chrome retained an implicit
    // initializer's previous addend when lane < step, corrupting offsets
    // in the list even though the last lane's total stayed correct.
    var add = array<vec4u, CULL_SETS>();
    if (lane >= step) { add = lane_counts[lane - step]; }
    workgroupBarrier();
    for (var s = 0u; s < sets; s++) { lane_counts[lane][s] += add[s]; }
    workgroupBarrier();
  }
  // Cascade bands start at level zero and include the owner's card.
  var before = 0u;
  for (var s = 0u; s < sets; s++) {
    let band = cull_band(s);
    let levels = band.y;
    let regions = levels + band.z;
    let earlier = lane_counts[lane][s] - mine[s];
    let packed = s >= 2u && view.camera.w != 0.0;
    let slots = select(levels, 1u, packed);
    let base = item.item.x + before * item.bins.x;
    var at: array<u32, CULL_REGIONS>;
    // Cascade meshes do not crossfade with one another. Concatenate their
    // runs in level order; the card still has its own fixed vertex slice.
    var prefix = 0u;
    for (var r = 0u; r < levels; r++) {
      at[r] = base + (prefix + region_count(earlier, r)) * item.source.w;
      prefix += select(item.bins.x, region_count(lane_counts[CULL_LANES - 1u][s], r), packed);
    }
    if (band.z != 0u) {
      at[levels] = base + slots * item.source.w * item.bins.x + region_count(earlier, levels);
    }
    for (var j = 0u; j < length_here; j++) {
      let k = start + j;
      let t = faded[j][s];
      let mask = set_mask(kept[j], s);
      // The finer of a crossfade's two levels: its lowest region.
      let finer = firstTrailingBit(mask);
      for (var r = 0u; r < regions; r++) {
        if ((mask & (1u << r)) == 0u) { continue; }
        let step = select(1u, item.source.w, r < levels);
        let to = at[r];
        if (step == 2u) {
          list[to * 4u + 4u] = roots[j][0].branch;
          list[to * 4u + 5u] = roots[j][0].trunk;
          list[to * 4u + 6u] = roots[j][1].branch;
          list[to * 4u + 7u] = roots[j][1].trunk;
        }
        // Fold the fade into the three packed axes once per mesh copy.
        // The final three scalars are translation; cards scale independently.
        let scale = select(1.0, roots[j][0].trunk.w, step == 2u);
        list[to * 4u] = cull_copy(k, 0u) * scale;
        list[to * 4u + 1u] = cull_copy(k, 1u) * scale;
        let last = cull_copy(k, 2u);
        list[to * 4u + 2u] = vec4f(last.x * scale, last.yzw);
        // The card and mesh in this set must get complementary cuts.
        var look = looks[j];
        if (s >= 2u) { look.w = 1.0 + shares[j][s - 2u]; }
        // Only the rooted mesh already carries its bend. Cards in the
        // same transition still need the lean in these two words.
        if (step == 2u) { look = vec4f(tones[j], look.zw); }
        if (t > 0.0 && r < levels) {
          look.z = select(1.0 - t, -t, r == finer);
        }
        list[to * 4u + 3u] = look;
        at[r] += step;
      }
    }
    before += slots * item.source.w + band.z;
  }
  if (lane == CULL_LANES - 1u) {
    var first_copy = item.item.x;
    for (var s = 0u; s < sets; s++) {
      let total = lane_counts[lane][s];
      let band = cull_band(s);
      let first = band.x;
      let count = band.y;
      let packed = s >= 2u && view.camera.w != 0.0;
      let base = first_copy;
      for (var l = 0u; l < CULL_LEVELS; l++) {
        let listed = l >= first && l < first + count;
        let row = draw_word(s, l);
        draws[row] = item.index_count;
        if (l > 0u) { draws[row] = item.counts[l - 1u]; }
        draws[row + 1u] = select(0u, region_count(total, max(l, first) - first), listed);
        draws[row + 2u] = 0u;
        draws[row + 3u] = 0u;
        draws[row + 4u] = select(0u, first_copy / item.source.w, view.camera.w != 0.0 && listed);
        if (listed) { first_copy += item.source.w * select(item.bins.x, region_count(total, l), packed); }
      }
      if (packed) { first_copy = base + item.source.w * item.bins.x; }
      // The card's vertices (scatter.rs IMPOSTOR_CARD_VERTICES).
      let card = draw_word(s, CULL_LEVELS);
      draws[card] = 10u;
      draws[card + 1u] = select(0u, region_count(total, count), band.z != 0u);
      draws[card + 2u] = 0u;
      draws[card + 3u] = 0u;
      first_copy += band.z * item.bins.x;
      // ScatterCounts reads the pad; no draw reads it.
      draws[card + 4u] = n | (total.w << 16u);
    }
  }
}
