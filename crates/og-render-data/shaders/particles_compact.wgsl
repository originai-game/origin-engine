// Alive-particle compaction and indirect draw argument generation (compute):
// gathers only living, non-zero-size particles from the Mega-Pool into dense
// per-system vertex slices and writes DrawIndirect / DrawIndexedIndirect
// instance_count (word 1 of each 8-word slot). Count, scan tile counts in
// system order, then scatter: workgroup scheduling never changes blend order.
// Prepended by particle_common.wgsl.

struct CompactTile {
  src_base: u32,
  dst_base: u32,
  trail_src_base: u32,
  trail_dst_base: u32,
  slot_offset: u32,
  count: u32,
  compact_idx: u32,
  compact_idx2: u32,    // optional paired trail indirect slot (0xffffffff: none)
  first_tile: u32,
  end_tile: u32,
  live_count: u32,
  live_offset: u32,
  // Distant rain (`shows`). -1: kept for the main camera. Above 0: for
  // the views and probes, the finest of which spans a metre at depth 1 with
  // so many pixels. 0: not that rain. -2: no rain, kept for the main camera.
  rain: f32,
};

@group(0) @binding(0) var<storage, read_write> compact_tiles: array<CompactTile>;
@group(0) @binding(1) var<storage, read> particles_pool: array<Particle>;
@group(0) @binding(2) var<storage, read> trails_pool: array<vec4<f32>>;
@group(0) @binding(3) var<storage, read_write> compact_particles: array<Particle>;
@group(0) @binding(4) var<storage, read_write> compact_trails: array<vec4<f32>>;
@group(0) @binding(5) var<storage, read_write> indirect_args: array<atomic<u32>>;
@group(0) @binding(6) var<uniform> compact_info: vec4<u32>;  // x: tile_count, y: tile_dispatch_x, z: indirect_count, w: scan_dispatch_x
@group(0) @binding(7) var<uniform> view: ParticleView;  // the main camera's

const TRAIL_POINTS: u32 = 8u;
// How many pixels long a falling leaf is where none sees it any more.
const LEAF_FAINT: f32 = 1.25;

// Whether what reaches `reach` from `at` can lie in the view of rows `m`.
fn in_view(m: mat4x4<f32>, at: vec4<f32>, reach: f32) -> bool {
  let sides = array(m[3] + m[0], m[3] - m[0], m[3] + m[1], m[3] - m[1]);
  for (var i = 0u; i < 4u; i++) {
    if (dot(sides[i], at) < -reach * length(sides[i].xyz)) { return false; }
  }
  return true;
}

// Whether a particle is drawn: it lives, has a size, and as distant rain is
// one of the share drawn (`rain_kept`) with a drop that can lie in the view.
// Each such particle is ten quads, and most are beside or behind the eye.
// The other eyes look anywhere: theirs are the most any of them draws. A
// falling leaf is drawn where it can lie in the view too, and be made out.
fn shows(p: Particle, rain: f32) -> bool {
  if (p.pos_age.w >= p.vel_life.w || p.misc.x <= 0.0) { return false; }
  if (rain == 0.0) { return true; }
  if (rain > 0.0) { return rain_drawn(p, rain_kept(0.0, rain, p.misc.x)); }
  let m = transpose(view.view_proj);
  let at = vec4<f32>(p.pos_age.xyz, 1.0);
  let lens = 0.5 * view.screen.y * abs(dot(m[1].xyz, view.cam_up.xyz));
  if (rain < -1.0) {
    return p.misc.x * lens > LEAF_FAINT * dot(m[3], at)
      && in_view(m, at, p.misc.x + 0.1 * length(p.vel_life.xyz));
  }
  if (!rain_drawn(p, rain_kept(dot(m[3], at), lens, p.misc.x))) { return false; }
  // Its drops' scatter, their streaks and a tick's fall.
  let reach = 1.74 * RAIN_SCATTER + 0.1 * length(p.vel_life.xyz);
  if (distance(p.pos_age.xyz, view.cam_pos.xyz) > RAIN_FAR + reach) { return false; }
  return in_view(m, at, reach);
}

var<workgroup> wg_prefix: array<u32, 64>;
// A system's first and end tile, read by lane 0 and loaded uniformly by all:
// the scan loop's bound holds barriers, so it must be workgroup-uniform.
var<workgroup> wg_first: u32;
var<workgroup> wg_end: u32;

fn prefix_u32(val: u32, l: u32) -> u32 {
  // Hillis-Steele inclusive prefix sum across the 64-slot workgroup.
  wg_prefix[l] = val;
  workgroupBarrier();
  for (var stride = 1u; stride < 64u; stride = stride << 1u) {
    var add = 0u;
    if (l >= stride) { add = wg_prefix[l - stride]; }
    workgroupBarrier();
    wg_prefix[l] += add;
    workgroupBarrier();
  }
  return wg_prefix[l];
}

@compute @workgroup_size(64)
fn count(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
  let tile_idx = wid.x + wid.y * compact_info.y;
  if (tile_idx >= compact_info.x) { return; }
  let tile = compact_tiles[tile_idx];
  let slot = tile.slot_offset + lid.x;
  var alive = false;
  if (slot < tile.count) {
    alive = shows(particles_pool[tile.src_base + slot], tile.rain);
  }
  prefix_u32(select(0u, 1u, alive), lid.x);
  if (lid.x == 0u) { compact_tiles[tile_idx].live_count = wg_prefix[63]; }
}

// One 64-lane workgroup per compacted system scans its tiles in parallel
// chunks, preserving exact tile order while eliminating the single-thread stall.
@compute @workgroup_size(64)
fn scan(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
  let sys_slot = wid.x + wid.y * compact_info.w;
  if (sys_slot >= compact_info.z) { return; }
  let l = lid.x;
  if (l == 0u) {
    let first = atomicLoad(&indirect_args[sys_slot * 8u + 7u]);
    wg_first = first;
    // Paired draws share a valid first tile. Only its owner scans the range.
    wg_end = select(0u, compact_tiles[first].end_tile, compact_tiles[first].compact_idx == sys_slot);
  }
  let ft = workgroupUniformLoad(&wg_first);
  let et = workgroupUniformLoad(&wg_end);
  if (et == 0u) { return; }
  var running = 0u;
  for (var base = ft; base < et; base += 64u) {
    let idx = base + l;
    var c = 0u;
    if (idx < et) { c = compact_tiles[idx].live_count; }
    let inc = prefix_u32(c, l);
    if (idx < et) {
      compact_tiles[idx].live_offset = running + inc - c;
    }
    running += wg_prefix[63];
    workgroupBarrier();
  }
  if (l == 0u) {
    let tile = compact_tiles[ft];
    atomicStore(&indirect_args[tile.compact_idx * 8u + 1u], running);
    if (tile.compact_idx2 != 0xffffffffu) {
      atomicStore(&indirect_args[tile.compact_idx2 * 8u + 1u], running);
    }
  }
}

@compute @workgroup_size(64)
fn compact(@builtin(workgroup_id) wid: vec3<u32>, @builtin(local_invocation_id) lid: vec3<u32>) {
  let tile_idx = wid.x + wid.y * compact_info.y;
  if (tile_idx >= compact_info.x) { return; }
  let tile = compact_tiles[tile_idx];
  let l = lid.x;
  let slot = tile.slot_offset + l;
  let valid = slot < tile.count;
  var p: Particle;
  var alive = false;
  if (valid) {
    p = particles_pool[tile.src_base + slot];
    alive = shows(p, tile.rain);
  }
  let local_end = prefix_u32(select(0u, 1u, alive), l);
  if (alive) {
    let local_idx = local_end - 1u;
    let out_slot = tile.dst_base + tile.live_offset + local_idx;
    compact_particles[out_slot] = p;
    if (tile.trail_src_base != 0xffffffffu) {
      let src_t = (tile.trail_src_base + slot) * TRAIL_POINTS;
      let dst_t = (tile.trail_dst_base + tile.live_offset + local_idx) * TRAIL_POINTS;
      for (var k = 0u; k < TRAIL_POINTS; k++) {
        compact_trails[dst_t + k] = trails_pool[src_t + k];
      }
    }
  }
}
