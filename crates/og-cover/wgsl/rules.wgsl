// og-cover rules.rs: a terrain layer's presence and a rule's chance.

fn cover_weight(i: u32, x: i32, z: i32, steep: i32, altitude: i32) -> u32 {
  let l = cover_job.layers[i];
  return cover_qmul(cover_qmul(cover_share(l.control.x, x, z, COVER_ONE), cover_band(steep, l.slope)),
    cover_band(altitude, l.altitude));
}

// The layers of the mask `layers`' lead (rules.rs `presence`).
fn cover_presence(layers: u32, x: i32, z: i32, height: u32) -> u32 {
  let count = cover_job.counts.y;
  var steep = 0;
  var altitude = 0;
  if (height != COVER_NONE) {
    steep = cover_steepness(cover_gradient(height, x, z));
    altitude = cover_sample(height, x, z);
  }
  var mine = 0u;
  var other = 0u;
  var sum = 0u;
  for (var i = 0u; i < count; i++) {
    let w = cover_weight(i, x, z, steep, altitude);
    sum += w;
    if (((layers >> i) & 1u) != 0u) { mine += w; } else { other = max(other, w); }
  }
  return cover_lead(layers, mine, other, sum);
}

fn cover_lead(layers: u32, mine: u32, other: u32, sum: u32) -> u32 {
  let count = cover_job.counts.y;
  if (sum < 8u) { return select(0u, COVER_ONE, (layers & 1u) != 0u); }
  if ((layers & select(0xffffffffu, (1u << count) - 1u, count < 32u)) == 0u) { return 0u; }
  let lead = i32(mine) - i32(other) + i32(cover_mul_shr(29491u, sum, 16u));
  let span = cover_mul_shr(45875u, sum, 16u);
  if (lead <= 0) { return 0u; }
  let k = max(cover_bits(span), 15u) - 15u;
  let t = ((min(u32(lead), span) >> k) << 16u) / max(span >> k, 1u);
  return cover_smooth(t);
}

const COVER_DRY: i32 = -2147483647 - 1;

// Whether carried clearing `b` (its first word) clears a root at (x, z)
// on ground of height y (rules.rs Box::clears).
fn cover_box_clears(b: u32, x: i32, y: i32, z: i32) -> bool {
  let dx = x - i32(cover_job.data[b]);
  let dz = z - i32(cover_job.data[b + 2u]);
  let c = i32(cover_job.data[b + 3u]);
  let s = i32(cover_job.data[b + 4u]);
  let lx = cover_smul_shr(dx, c, 15u) + cover_smul_shr(dz, s, 15u);
  let lz = cover_smul_shr(dz, c, 15u) - cover_smul_shr(dx, s, 15u);
  return cover_uabs(lx) <= cover_job.data[b + 5u] && cover_uabs(lz) <= cover_job.data[b + 7u]
    && cover_uabs(y - i32(cover_job.data[b + 1u])) <= cover_job.data[b + 6u];
}

// Whether a clearing clears a root at (x, z) on ground of height y: the
// boxes listed in the bin under it (gpu.rs carry_clearings).
fn cover_cleared(x: i32, y: i32, z: i32) -> bool {
  let at = cover_job.counts.z;
  if (at == COVER_NONE) { return false; }
  let lo = vec2<i32>(i32(cover_job.data[at]), i32(cover_job.data[at + 1u]));
  if (x < lo.x || z < lo.y) { return false; }
  let shift = cover_job.data[at + 2u];
  let bx = (u32(x) - u32(lo.x)) >> shift;
  let bz = (u32(z) - u32(lo.y)) >> shift;
  let n = vec2<u32>(cover_job.data[at + 3u], cover_job.data[at + 4u]);
  if (bx >= n.x || bz >= n.y) { return false; }
  let boxes = cover_job.data[at + 5u];
  let starts = at + 6u;
  let list = starts + n.x * n.y + 1u;
  let bin = bz * n.x + bx;
  for (var i = cover_job.data[starts + bin]; i < cover_job.data[starts + bin + 1u]; i++) {
    if (cover_box_clears(boxes + cover_job.data[list + i] * 8u, x, y, z)) { return true; }
  }
  return false;
}

// The highest water level over (x, z) (rules.rs Water::level).
fn cover_water_level(x: i32, z: i32) -> i32 {
  let sea = i32(cover_job.ground.z);
  let at = cover_job.counts.w;
  if (at == COVER_NONE) { return sea; }
  let ra = cover_job.water;
  let last = vec2<i32>(ra.size) - 1;
  let c = clamp((cover_coordinate(ra, x, 0u) >> 8u) - ra.first.x, 0, last.x);
  let r = clamp((cover_coordinate(ra, z, 1u) >> 8u) - ra.first.y, 0, last.y);
  return max(sea, i32(cover_job.data[at + u32(r) * ra.size.x + u32(c)]));
}

// How deep the water stands over ground of height `y` at (x, z)
// (rules.rs Water::depth).
fn cover_depth(x: i32, y: i32, z: i32) -> i32 {
  let level = cover_water_level(x, z);
  if (level == COVER_DRY) { return COVER_DRY; }
  return select(level - y, min(level - y, -1), (level & 1) != 0);
}

// The share of the sky standing trees shut over (x, z), Q16.
fn cover_standing(x: i32, z: i32) -> u32 {
  return cover_laid(cover_job.ground.w, cover_job.standing, x, z);
}

// The share at (x, z) of those carried from word `at` on, Q16
// (rules.rs Laid::at).
fn cover_laid(at: u32, ra: CoverRaster, x: i32, z: i32) -> u32 {
  if (at == COVER_NONE) { return 0u; }
  let p = vec2<i32>(cover_coordinate(ra, x, 0u), cover_coordinate(ra, z, 1u));
  let last = vec2<i32>(ra.size) - 1;
  let a = vec2<u32>(clamp((p >> vec2<u32>(8u)) - ra.first, vec2<i32>(0), last));
  let b = vec2<u32>(clamp((p >> vec2<u32>(8u)) + 1 - ra.first, vec2<i32>(0), last));
  let f = vec2<u32>(p & vec2<i32>(255));
  let top = cover_laid_texel(at, a.y * ra.size.x + a.x) * (256u - f.x) + cover_laid_texel(at, a.y * ra.size.x + b.x) * f.x;
  let foot = cover_laid_texel(at, b.y * ra.size.x + a.x) * (256u - f.x) + cover_laid_texel(at, b.y * ra.size.x + b.x) * f.x;
  return (((top * (256u - f.y) + foot * f.y) >> 8u) * 257u) >> 8u;
}

fn cover_laid_texel(at: u32, texel: u32) -> u32 {
  return (cover_job.data[at + (texel >> 2u)] >> ((texel & 3u) * 8u)) & 255u;
}

// Where rule `k` (its place in the job) grows whatever its site: its
// chance and edge at (x, z), Q16 both (rules.rs `grows`).
fn cover_grows(k: u32, x: i32, z: i32, height: u32) -> vec2<u32> {
  let hole = cover_job.ground.y;
  if (hole != COVER_NONE && cover_nearest(hole, x, z) != 0u) { return vec2<u32>(0u); }
  var y = 0;
  if (height != COVER_NONE) { y = cover_sample(height, x, z); }
  if (cover_cleared(x, y, z)) { return vec2<u32>(0u); }
  let flags = cover_job.rules[k].rules.w;
  var depth = COVER_DRY;
  var steep = 0;
  var road = 0u;
  if ((flags & 2u) != 0u) { depth = cover_depth(x, y, z); }
  if ((flags & 32u) != 0u && height != COVER_NONE) { steep = cover_steepness(cover_gradient(height, x, z)); }
  if ((flags & 16u) != 0u) { road = cover_laid(cover_job.damp.w, cover_job.road, x, z); }
  return cover_at_root(k, x, z, height, depth, steep, road, COVER_NONE);
}

// The clipmap shares the root across all species. A lone dart samples its
// root in the same loop as the triangle instead (root == COVER_NONE).
fn cover_at_root(k: u32, x: i32, z: i32, height: u32, depth: i32, steep: i32, road: u32, root: u32) -> vec2<u32> {
  let rule = cover_job.rules[k];
  for (var i = 0u; i < 2u; i++) {
    let mask = select(rule.masks.xy, rule.masks.zw, i == 1u);
    if (mask.x != COVER_NONE && cover_share(mask.x, x, z, 0u) >= mask.y) { return vec2<u32>(0u); }
  }
  var shore = COVER_ONE;
  if ((rule.rules.w & 2u) != 0u) {
    if (depth < rule.depth.y || depth > rule.depth.z) {
      shore = cover_band(depth, rule.depth);
      if (shore == 0u) { return vec2<u32>(0u); }
    }
  }
  if ((rule.rules.w & 16u) != 0u) {
    shore = cover_qmul(shore, cover_band(i32(road), rule.road));
  }
  if ((rule.rules.w & 32u) != 0u) {
    shore = cover_qmul(shore, cover_band(steep, rule.slope));
  }
  if ((rule.rules.w & 64u) != 0u) {
    shore = cover_qmul(shore, cover_laid(u32(rule.shade.x), cover_job.standing, x, z));
  }
  if (shore == 0u) { return vec2<u32>(0u); }
  var edge = COVER_ONE;
  let layers = rule.rules.z;
  if (layers != 0u) {
    let width = rule.edge.y;
    let warp = cover_warp(rule.edge.x, rule.edge.z, rule.edge.w, width / 2u, x, z);
    let w = i32(clamp(width, 1u, 65536u));
    let point = vec2<i32>(x, z) + warp;
    let cell = vec2<i32>(w);
    let f = ((point % cell) + cell) % cell;
    let base = point - f;
    let mid = base + select(vec2<i32>(0, w), vec2<i32>(w, 0), f.x >= f.y);
    // A sparse cover's triangle can span an entire road. Its warped edge
    // may thin the habitat at the root but cannot extend it. Keep a single
    // call site for the layer loop, which drivers inline.
    let samples = array<vec2<i32>, 4>(vec2<i32>(x, z), base, mid, base + vec2<i32>(w));
    var p = array<i32, 4>(i32(root), 0, 0, 0);
    for (var i = u32(root != COVER_NONE); i < 4u; i++) {
      p[i] = i32(cover_presence(layers, samples[i].x, samples[i].y, height));
      if (i == 0u && p[0] == 0) { return vec2<u32>(0u); }
    }
    let a = p[1];
    let b = p[2];
    let c = p[3];
    edge = u32(clamp(a + cover_smul_shr(b - a, i32(cover_linear(max(f.x, f.y), 0, w)), 16u)
      + cover_smul_shr(c - b, i32(cover_linear(min(f.x, f.y), 0, w)), 16u), 0, p[0]));
  }
  edge = cover_qmul(edge, shore);
  if ((rule.rules.w & 1u) != 0u) {
    let n = i32(cover_fbm(cover_mix(rule.edge.x, 0x632be5abu), rule.cluster.z, rule.cluster.w, x, z));
    let t = i32(rule.cluster.x);
    let band = i32(rule.cluster.y);
    edge = cover_qmul(edge, cover_ramp(n, t - band, t + band));
  }
  return vec2<u32>(cover_qmul(edge, cover_share(rule.rules.y, x, z, COVER_ONE)), edge);
}

// rules.rs DAMP_SEED.
const COVER_DAMP_SEED: u32 = 0x6d2b79f5u;

// How damp the ground at (x, z) is under a canopy of share `canopy`, Q16
// (rules.rs `moisture`).
fn cover_moisture(x: i32, z: i32, canopy: u32, height: u32) -> u32 {
  var steep = 0;
  var y = 0;
  if (height != COVER_NONE) {
    steep = cover_steepness(cover_gradient(height, x, z));
    y = cover_sample(height, x, z);
  }
  return cover_damp(x, z, canopy, steep, cover_depth(x, y, z));
}

fn cover_damp(x: i32, z: i32, canopy: u32, steep: i32, depth: i32) -> u32 {
  let cos = (COVER_ONE << 8u) / cover_isqrt(COVER_ONE + min(u32(steep), 1u << 28u));
  let w = cover_job.moisture;
  let damp = cover_job.damp;
  let n = cover_fbm(COVER_DAMP_SEED, damp.x, damp.y, x, z);
  let sum = i32(w.x + (w.w >> 1u) + cover_qmul(w.z, canopy))
    - i32(cover_qmul(w.y, COVER_ONE - cos)) - i32(cover_qmul(w.w, n));
  let m = u32(clamp(sum, 0, i32(COVER_ONE)));
  if (depth == COVER_DRY) { return m; }
  return m + cover_qmul(COVER_ONE - m, cover_linear(depth, -i32(damp.z), 0));
}

// How the site at (x, z) suits rule `k` under a canopy of share `canopy`,
// Q16 (rules.rs `suits`).
fn cover_suits(k: u32, x: i32, z: i32, canopy: u32) -> u32 {
  let flags = cover_job.rules[k].rules.w;
  var s = COVER_ONE;
  if ((flags & 4u) != 0u) { s = cover_band(i32(canopy), cover_job.rules[k].shade); }
  if ((flags & 8u) != 0u) {
    s = cover_qmul(s, cover_band(i32(cover_moisture(x, z, canopy, cover_job.ground.x)), cover_job.rules[k].moisture));
  }
  return s;
}

// Rule `k`'s chance and edge at (x, z) and the share of the sky over it
// standing trees and the job's first `k` rules shut, Q16 each (rules.rs
// `chance` and `canopy`); with `canopy_only` just the share. One loop calls
// cover_grows and cover_suits once each for the rule and the rules
// before it: a driver inlines every call site, and both are large.
fn cover_rule(k: u32, x: i32, z: i32, canopy_only: bool) -> vec3<u32> {
  var base = vec2<u32>(0u);
  var over = 0u;
  if (canopy_only) { over = cover_standing(x, z); }
  // Step 0 is the rule itself (its chance before any canopy is read),
  // steps 1 to k the rules before it, in order, and step k + 1 how the
  // site suits the rule under the canopy they make.
  for (var t = 0u; t <= k + 1u; t++) {
    let last = t == k + 1u;
    if (last && canopy_only) { break; }
    if (t == 0u && canopy_only) { continue; }
    let j = select(select(t - 1u, k, t == 0u), k, last);
    let share = cover_job.rules[j].place.y;
    if (t > 0u && !last && share == 0u) { continue; }
    let flags = cover_job.rules[j].rules.w & 12u;
    var c = 0u;
    if (!last) {
      let g = cover_grows(j, x, z, cover_job.ground.x);
      if (t == 0u) {
        base = g;
        if (base.x == 0u || flags == 0u) { return vec3<u32>(base, 0u); }
        over = cover_standing(x, z);
        continue;
      }
      c = g.x;
      if (c == 0u) { continue; }
    }
    // The last step's rule has flags: step 0 returned without them.
    if (flags == 0u) {
      over += cover_qmul(cover_qmul(c, share), COVER_ONE - over);
      continue;
    }
    let s = cover_suits(j, x, z, over);
    if (last) { return vec3<u32>(cover_qmul(base.x, s), cover_qmul(base.y, s), over); }
    c = cover_qmul(c, s);
    over += cover_qmul(cover_qmul(c, share), COVER_ONE - over);
  }
  return vec3<u32>(0u, 0u, over);
}

// The share of the sky over (x, z) the job's first `k` rules shut, Q16
// (rules.rs `canopy`).
fn cover_canopy(k: u32, x: i32, z: i32) -> u32 {
  return cover_rule(k, x, z, true).z;
}

// Rule `k`'s (its place in the job) chance and edge at (x, z), Q16 both
// (rules.rs `chance`).
fn cover_chance(k: u32, x: i32, z: i32) -> vec2<u32> {
  return cover_rule(k, x, z, false).xy;
}
