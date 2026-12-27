// Crowd culling (crowd.rs, crowd_gpu.rs): per view row, every crowd
// member's clip box is tested against the row's planes (the camera's also
// against the occluders' depth pyramid, cull_box.wgsl), its level is
// picked from the camera, and the visible members are compacted, level by
// level and in member order, into the row's region of skinned instance
// records (skin.rs `SkinnedInstanceGpu`). Each (crowd, part, level) gets an
// indexed indirect draw whose first instance is where its members start in
// the region; a crowd's impostor level (crowd.rs, **Impostors**) writes a
// card's record in the same slot and one quad draw for the crowd. No atomics decide an order: a deterministic prefix sum over
// one-hot level vectors does.
//
// One workgroup row (workgroup_id.y) per view row:
//   visibility  writes each member's one-hot level (zero: not drawn) and
//               each workgroup's sum
//   scan_blocks scans the workgroup sums (one workgroup per row)
//   prefix      turns the one-hots into the exclusive prefix (N + 1 entries)
//   scatter     writes the visible members' records and the draws
//   totals      sums the frame's counts for its stats (cull_gpu.rs
//               `CROWD_COUNT_WORDS`) after the draws

//#const WG

// Row kinds (cull_gpu.rs `PassKind`).
const SHADOW: u32 = 0u;
const OCCLUDERS: u32 = 2u;
const MAIN: u32 = 3u;

// The floats of a member (crowd.rs `MemberGpu`) and of a skinned record.
const MEMBER_FLOATS: u32 = 24u;
const RECORD_FLOATS: u32 = 28u;

struct Params {
  // x: members (N), y: crowds, z: rows, w: draws
  counts: vec4<u32>,
  // x: workgroups per row (blocks), y: pyramid levels (0: no occlusion
  // test), zw: the screen's size
  sizes: vec4<u32>,
  // xyz: the camera's position, w: the view's height in pixels
  camera: vec4<f32>,
  // x: 1 for a perspective camera, y: the tangent of half its vertical
  // field of view (orthographic: the view's height in units), z: 0, w: the
  // first member's previous transform's palette slot plus one (0: none)
  lod: vec4<f32>,
  view_proj: mat4x4<f32>,
};

struct Row {
  planes: array<vec4<f32>, 12>,
  // x: kind, y: planes, z: the row's layer mask
  info: vec4<u32>,
};

struct CrowdGpu {
  // x: first member, y: members, z: levels (its card's among them), w: first draw
  members: vec4<u32>,
  // x: parts, y: casts shadows, z: may be occluded, w: first clip box
  info: vec4<u32>,
  // x: its layer mask, y: its card's draw plus one (0: no impostor), z:
  // the impostor's clip, w: the frames of it the impostor holds
  layers: vec4<u32>,
  errors: vec4<f32>,
  sphere: vec4<f32>,
  // x: the scene's lod bias times its own, y: its mesh levels
  lod: vec4<f32>,
  vertices: vec4<u32>,
};

struct ClipGpu {
  // x: first slot in the baked buffer, y: joints, z: frames
  info: vec4<u32>,
  // w: the clip whose cards show it
  lo: vec4<f32>,
  hi: vec4<f32>,
  vat: vec4<u32>,
};

@group(0) @binding(0) var<uniform> params: Params;
@group(0) @binding(1) var<storage, read> members: array<u32>;
@group(0) @binding(2) var<storage, read> crowds: array<CrowdGpu>;
@group(0) @binding(3) var<storage, read> clips: array<ClipGpu>;
// Per draw: its mesh's index count.
@group(0) @binding(4) var<storage, read> draws: array<u32>;
@group(0) @binding(5) var<storage, read> rows: array<Row>;
@group(0) @binding(6) var pyramid: texture_2d<f32>;
// Per row: N + 1 prefix entries, then `blocks` workgroup sums, then
// `blocks` workgroup counts of the hidden (`visibility`'s `hidden`).
@group(0) @binding(7) var<storage, read_write> scan: array<vec4<u32>>;
// Row r's records from r * N (u32 words for FTZ-safe bitwise copy).
@group(0) @binding(8) var<storage, read_write> records: array<u32>;
@group(0) @binding(10) var palette: texture_2d<f32>;
// Per (row, draw) five words of DrawIndexedIndirect, then the frame's
// counts (`totals`).
@group(0) @binding(9) var<storage, read_write> args: array<u32>;

alias Sum = vec4<u32>;
var<workgroup> shared_sum: array<Sum, WG>;

fn n_members() -> u32 { return params.counts.x; }
fn prefix_at(r: u32) -> u32 { return r * (n_members() + 1u + 2u * params.sizes.x); }
fn blocks_at(r: u32) -> u32 { return prefix_at(r) + n_members() + 1u; }
fn hidden_at(r: u32) -> u32 { return blocks_at(r) + params.sizes.x; }

fn member_f32(idx: u32) -> f32 { return bitcast<f32>(members[idx]); }

fn member_matrix(k: u32) -> mat4x4<f32> {
  let a = k * MEMBER_FLOATS;
  return instance_matrix(
    vec3<f32>(member_f32(a), member_f32(a + 1u), member_f32(a + 2u)),
    vec3<f32>(member_f32(a + 3u), member_f32(a + 4u), member_f32(a + 5u)),
    vec3<f32>(member_f32(a + 6u), member_f32(a + 7u), member_f32(a + 8u)),
    vec3<f32>(member_f32(a + 9u), member_f32(a + 10u), member_f32(a + 11u)));
}

// The crowd holding member k (crowds cover 0..N in order; an empty one
// shares its first member with the next).
fn crowd_of(k: u32) -> u32 {
  var lo = 0u;
  var hi = params.counts.y - 1u;
  loop {
    if (lo >= hi) { break; }
    let mid = (lo + hi + 1u) / 2u;
    if (crowds[mid].members.x <= k) { lo = mid; } else { hi = mid - 1u; }
  }
  return lo;
}

// crowd.rs `member_level`: the coarsest level whose error, projected at
// the member's distance, stays under a pixel (lod.rs `select`, no
// hysteresis).
fn member_level(c: CrowdGpu, m: mat4x4<f32>) -> u32 {
  let levels = c.members.z;
  let bias = c.lod.x;
  if (levels < 2u || bias <= 0.0) { return 0u; }
  let scale = max(length(m[0].xyz), max(length(m[1].xyz), length(m[2].xyz)));
  let centre = (m * vec4<f32>(c.sphere.xyz, 1.0)).xyz;
  var per_unit: f32;
  if (params.lod.x > 0.5) {
    let d = length(centre - params.camera.xyz) - c.sphere.w * scale;
    if (d <= 1e-6) { return 0u; }
    per_unit = params.camera.w / (2.0 * d * max(params.lod.y, 1e-6));
  } else {
    per_unit = params.camera.w / max(params.lod.y, 1e-6);
  }
  var level = 0u;
  var worst = 0.0;
  for (var l = 1u; l < levels; l++) {
    if (lod_holds(&worst, c.errors[l], per_unit, scale, bias, l, NO_LEVEL)) { level = l; } else { break; }
  }
  return level;
}

// crowd.rs `drawn_level`: a member playing a clip other than the
// impostor's, or another stride of it, keeps the coarsest mesh in the
// card's place.
fn drawn_level(c: CrowdGpu, k: u32, level: u32) -> u32 {
  let a = k * MEMBER_FLOATS;
  let clip = u32(clips[c.info.w + u32(member_f32(a + 12u))].lo.w);
  let fading = member_f32(a + 22u) > 0.0 || member_f32(a + 23u) > 0.0;
  if (c.layers.y > 0u && level == u32(c.lod.y) && (clip != c.layers.z || fading)) { return level - 1u; }
  return level;
}

// crowd.rs `card_row`: where `frame` of a clip of `clip_frames` frames
// falls among the `frames` the impostor holds (0 up to `frames`, wrapping).
fn card_row(frame: f32, clip_frames: u32, frames: u32) -> f32 {
  let f = select(0.0, max(frame, 0.0), frame == frame && abs(frame) < 3.0e38);
  let r = f / f32(max(clip_frames, 2u) - 1u) * f32(frames);
  return r - f32(frames) * floor(r / f32(frames));
}

fn one_hot(l: u32) -> vec4<u32> {
  return vec4<u32>(vec4<bool>(l == 0u, l == 1u, l == 2u, l == 3u));
}

@compute @workgroup_size(WG)
fn visibility(@builtin(global_invocation_id) gid: vec3<u32>,
              @builtin(local_invocation_index) li: u32,
              @builtin(workgroup_id) wid: vec3<u32>) {
  let r = wid.y;
  let k = gid.x;
  var v = vec4<u32>(0u);
  // The camera row's hidden records, as GPU culling counts its instances
  // (cull_gpu.rs `GpuCounts`): outside its planes, occluded, and the
  // occluded ones' triangles.
  var hidden = vec4<u32>(0u);
  if (k < n_members()) {
    let c = crowds[crowd_of(k)];
    let row = rows[r];
    let kind = row.info.x;
    let m = member_matrix(k);
    let a = k * MEMBER_FLOATS;
    let clip = clips[c.info.w + u32(member_f32(a + 12u))];
    let source = clips[c.info.w + u32(member_f32(a + 20u))];
    let lo = min(clip.lo.xyz, source.lo.xyz);
    let hi = max(clip.hi.xyz, source.hi.xyz);
    let center = (lo + hi) * 0.5;
    let extent = max(hi - lo, vec3<f32>(0.0)) * 0.5;
    let on_layers = (row.info.z & c.layers.x) != 0u;
    var inside = kind != OCCLUDERS && on_layers && (kind != SHADOW || c.info.y != 0u);
    // The world box around the member's (skin.rs `moved_box`), as the CPU
    // path culls its records (Frustum::intersects_box): the two paths cull
    // the same members.
    let wc = (m * vec4<f32>(center, 1.0)).xyz;
    let we = abs(m[0].xyz) * extent.x + abs(m[1].xyz) * extent.y + abs(m[2].xyz) * extent.z;
    for (var p = 0u; p < row.info.y && inside; p++) {
      let plane = row.planes[p];
      // The box's corner farthest inside the plane.
      let reach = dot(abs(plane.xyz), we) * (1.0 + 1e-5);
      inside = plane_keeps(plane, wc, reach);
    }
    let parts = c.info.x;
    if (kind == MAIN && on_layers && !inside) { hidden.x = parts; }
    if (inside && kind == MAIN && params.sizes.y > 0u && c.info.z != 0u
        && occluded(m, center, extent * (1.0 + 1e-5) + vec3<f32>(1e-6))) {
      inside = false;
      hidden.y = parts;
      let l = drawn_level(c, k, member_level(c, m));
      if (l < u32(c.lod.y)) {
        for (var p = 0u; p < parts; p++) {
          hidden.z += draws[c.members.w + l * parts + p] / 3u;
        }
      } else {
        hidden.z += 2u;
      }
    }
    if (inside) { v = one_hot(drawn_level(c, k, member_level(c, m))); }
    scan[prefix_at(r) + k] = v;
  }
  shared_sum[li] = v;
  workgroupBarrier();
  for (var s = WG / 2u; s > 0u; s >>= 1u) {
    if (li < s) { shared_sum[li] += shared_sum[li + s]; }
    workgroupBarrier();
  }
  if (li == 0u) { scan[blocks_at(r) + wid.x] = shared_sum[0]; }
  workgroupBarrier();
  shared_sum[li] = hidden;
  workgroupBarrier();
  for (var s = WG / 2u; s > 0u; s >>= 1u) {
    if (li < s) { shared_sum[li] += shared_sum[li + s]; }
    workgroupBarrier();
  }
  if (li == 0u) { scan[hidden_at(r) + wid.x] = shared_sum[0]; }
}

@compute @workgroup_size(WG)
//#if SUBGROUPS
fn scan_blocks(@builtin(subgroup_size) _sg_sz: u32,
               @builtin(subgroup_invocation_id) _sg_id: u32,
               @builtin(local_invocation_index) li: u32,
               @builtin(workgroup_id) wid: vec3<u32>) {
  scan_row_blocks(_sg_sz, _sg_id, li, blocks_at(wid.y), params.sizes.x);
}
//#else
fn scan_blocks(@builtin(local_invocation_index) li: u32,
               @builtin(workgroup_id) wid: vec3<u32>) {
  scan_row_blocks(li, blocks_at(wid.y), params.sizes.x);
}
//#endif

@compute @workgroup_size(WG)
//#if SUBGROUPS
fn prefix(@builtin(subgroup_size) _sg_sz: u32,
          @builtin(subgroup_invocation_id) _sg_id: u32,
          @builtin(global_invocation_id) gid: vec3<u32>,
          @builtin(local_invocation_index) li: u32,
          @builtin(workgroup_id) wid: vec3<u32>) {
  let r = wid.y;
  scan_row_prefix(_sg_sz, _sg_id, li, gid.x, n_members(), prefix_at(r), blocks_at(r) + wid.x);
}
//#else
fn prefix(@builtin(global_invocation_id) gid: vec3<u32>,
          @builtin(local_invocation_index) li: u32,
          @builtin(workgroup_id) wid: vec3<u32>) {
  let r = wid.y;
  scan_row_prefix(li, gid.x, n_members(), prefix_at(r), blocks_at(r) + wid.x);
}
//#endif

// Where clip `clip`'s fractional frame `frame` starts in the baked buffer,
// and how far towards the next frame it is (skin.rs `BakedClip::at`).
fn frame_slot(c: CrowdGpu, clip: f32, frame: f32) -> vec2<f32> {
  let info = clips[c.info.w + u32(clip)].info;
  let last = max(info.z, 2u) - 2u;
  // A frame that is not finite plays from the start.
  let f = select(0.0, max(frame, 0.0), frame == frame && abs(frame) < 3.0e38);
  let k = min(u32(floor(f)), last);
  return vec2<f32>(f32(info.x + k * info.y), clamp(f - f32(k), 0.0, 1.0));
}

@compute @workgroup_size(WG)
fn scatter(@builtin(global_invocation_id) gid: vec3<u32>,
           @builtin(workgroup_id) wid: vec3<u32>) {
  let r = wid.y;
  let n = n_members();
  let k = gid.x;
  if (k >= n) { return; }
  let at = prefix_at(r);
  // The row's region holds level 0's members, then level 1's, ...: level
  // l starts at the members of the levels before it.
  let total = scan[at + n];
  let starts = vec4<u32>(0u, total.x, total.x + total.y, total.x + total.y + total.z);
  let c = crowds[crowd_of(k)];
  let here = scan[at + k];
  let mine = scan[at + k + 1u] - here;
  if (any(mine != vec4<u32>(0u))) {
    let l = dot(mine, vec4<u32>(0u, 1u, 2u, 3u));
    let slot = r * n + starts[l] + here[l];
    let a = k * MEMBER_FLOATS;
    let o = slot * RECORD_FLOATS;
    for (var j = 0u; j < 12u; j++) { records[o + j] = members[a + j]; }
    if (l == u32(c.lod.y)) {
      // A card (crowd.rs `card_record`): its place among the impostor's
      // frames, signed as the member receives shadows, then its look.
      let clip = clips[c.info.w + u32(member_f32(a + 12u))];
      let row = card_row(member_f32(a + 13u), clip.info.z, c.layers.w);
      let receive = (members[a + 16u] & (1u << 24u)) == 0u;
      records[o + 12u] = bitcast<u32>(select(-1.0 - row, row, receive));
      for (var j = 1u; j < 4u; j++) { records[o + 12u + j] = members[a + 16u + j]; }
      // The unused tail fits the previous affine transform exactly. The
      // shadow vertex ignores it; only the camera writes motion.
      if (rows[r].info.x == MAIN && params.lod.w > 0.5) {
        let first = (u32(params.lod.w) - 1u + k) * 4u;
        let width = textureDimensions(palette, 0).x;
        for (var j = 0u; j < 4u; j++) {
          let at = first + j;
          let col = textureLoad(palette, vec2<u32>(at % width, at / width), 0);
          for (var h = 0u; h < 3u; h++) { records[o + 16u + j * 3u + h] = bitcast<u32>(col[h]); }
        }
      } else {
        for (var j = 0u; j < 12u; j++) { records[o + 16u + j] = members[a + j]; }
      }
    } else {
      let clip = clips[c.info.w + u32(member_f32(a + 12u))];
      let now = frame_slot(c, member_f32(a + 12u), member_f32(a + 13u));
      let then = frame_slot(c, member_f32(a + 14u), member_f32(a + 15u));
      records[o + 12u] = bitcast<u32>(now.x);
      records[o + 13u] = bitcast<u32>(f32(clip.info.y));
      records[o + 15u] = bitcast<u32>(-1.0 - now.y);
      records[o + 17u] = bitcast<u32>(-member_f32(a + 22u));
      // With no outgoing pose, reuse its two words for the previous
      // vertex frame and stride. Negative morph0.z names the current VAT.
      let vat = clip.vat[l];
      if (vat != 0u && members[a + 12u] == members[a + 14u] &&
          member_f32(a + 22u) == 0.0 && member_f32(a + 23u) == 0.0) {
        let stride = c.vertices[l];
        let frames = (vec2<u32>(vec2<f32>(now.x, then.x)) - clip.info.x) / clip.info.y;
        let offsets = vec2<f32>(vat + frames * stride);
        records[o + 14u] = bitcast<u32>(offsets.y);
        records[o + 16u] = bitcast<u32>(f32(stride));
        records[o + 18u] = bitcast<u32>(-offsets.x);
      } else {
        let source = frame_slot(c, member_f32(a + 20u), member_f32(a + 21u));
        records[o + 14u] = bitcast<u32>(source.x);
        records[o + 16u] = bitcast<u32>(source.y);
        records[o + 18u] = 0u;
      }
      records[o + 19u] = 0u;
      var previous = 0.0;
      if (params.lod.w > 0.5) { previous = params.lod.w + f32(k); }
      records[o + 20u] = bitcast<u32>(previous);
      records[o + 21u] = bitcast<u32>(then.x);
      records[o + 22u] = bitcast<u32>(then.y);
      records[o + 23u] = members[a + 23u];
      for (var j = 0u; j < 4u; j++) { records[o + 24u + j] = members[a + 16u + j]; }
    }
  }
  if (k == c.members.x) {
    // The crowd's draws: each level's members, for every part.
    let first = here;
    let last = scan[at + c.members.x + c.members.y];
    let parts = c.info.x;
    let meshes = u32(c.lod.y);
    for (var l = 0u; l < meshes; l++) {
      for (var p = 0u; p < parts; p++) {
        let d = c.members.w + l * parts + p;
        let w = (r * params.counts.w + d) * 5u;
        args[w] = draws[d];
        args[w + 1u] = last[l] - first[l];
        args[w + 2u] = 0u;
        args[w + 3u] = 0u;
        args[w + 4u] = starts[l] + first[l];
      }
    }
    if (c.layers.y > 0u) {
      // The cards: a quad each.
      let w = (r * params.counts.w + c.layers.y - 1u) * 5u;
      args[w] = 6u;
      args[w + 1u] = last[meshes] - first[meshes];
      args[w + 2u] = 0u;
      args[w + 3u] = 0u;
      args[w + 4u] = starts[meshes] + first[meshes];
    }
  }
}

// The frame's counts after `scatter`, at the words after the draws: the
// camera row's records outside its planes, occluded and the occluded ones'
// triangles, its drawn triangles, and the shadow rows' drawn records. One
// invocation: the rows' draws and the camera row's workgroup counts are
// few. Read back with GPU culling's (cull_gpu.rs `CROWD_COUNT_WORDS`).
@compute @workgroup_size(1)
fn totals() {
  var out = array<u32, 5>(0u, 0u, 0u, 0u, 0u);
  let d = params.counts.w;
  for (var r = 0u; r < params.counts.z; r++) {
    let kind = rows[r].info.x;
    if (kind == MAIN) {
      for (var b = 0u; b < params.sizes.x; b++) {
        let h = scan[hidden_at(r) + b];
        out[0] += h.x;
        out[1] += h.y;
        out[2] += h.z;
      }
    }
    for (var i = 0u; i < d; i++) {
      let count = args[(r * d + i) * 5u + 1u];
      if (kind == MAIN) { out[3] += count * (draws[i] / 3u); }
      if (kind == SHADOW) { out[4] += count; }
    }
  }
  let at = params.counts.z * d * 5u;
  for (var j = 0u; j < 5u; j++) { args[at + j] = out[j]; }
}
