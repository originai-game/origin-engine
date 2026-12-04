// og-cover rules.rs: a terrain layer's presence and a rule's chance.

// The layers of the mask `layers`' lead (rules.rs `presence`).
fn cover_presence(layers: u32, x: i32, z: i32) -> u32 {
  let count = cover_job.counts.y;
  var steep = 0;
  var altitude = 0;
  let height = cover_job.ground.x;
  if (height != COVER_NONE) {
    steep = cover_steepness(cover_gradient(height, x, z));
    altitude = cover_sample(height, x, z);
  }
  var mine = 0u;
  var other = 0u;
  var sum = 0u;
  for (var i = 0u; i < count; i++) {
    let l = cover_job.layers[i];
    let w = cover_qmul(cover_qmul(cover_share(l.control.x, x, z, COVER_ONE), cover_band(steep, l.slope)),
      cover_band(altitude, l.altitude));
    sum += w;
    if (((layers >> i) & 1u) != 0u) { mine += w; } else { other = max(other, w); }
  }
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

// Rule `k`'s (its place in the job) chance and edge at (x, z), Q16 both;
fn cover_chance(k: u32, x: i32, z: i32) -> vec2<u32> {
  let rule = cover_job.rules[k];
  let hole = cover_job.ground.y;
  if (hole != COVER_NONE && cover_nearest(hole, x, z) != 0u) { return vec2<u32>(0u); }
  if (rule.masks.x != COVER_NONE && cover_share(rule.masks.x, x, z, 0u) >= rule.masks.y) { return vec2<u32>(0u); }
  if (rule.masks.z != COVER_NONE && cover_share(rule.masks.z, x, z, 0u) >= rule.masks.w) { return vec2<u32>(0u); }
  var y = 0;
  if (cover_job.ground.x != COVER_NONE) { y = cover_sample(cover_job.ground.x, x, z); }
  if (cover_cleared(x, y, z)) { return vec2<u32>(0u); }
  if ((rule.rules.w & 2u) != 0u) {
    let level = cover_water_level(x, z);
    var depth = COVER_DRY;
    if (level != COVER_DRY) { depth = level - y; }
    if (depth < rule.depth.x || depth > rule.depth.y) { return vec2<u32>(0u); }
  }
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
    let a = i32(cover_presence(layers, base.x, base.y));
    let b = i32(cover_presence(layers, mid.x, mid.y));
    let c = i32(cover_presence(layers, base.x + w, base.y + w));
    edge = u32(max(a + cover_smul_shr(b - a, i32(cover_linear(max(f.x, f.y), 0, w)), 16u)
      + cover_smul_shr(c - b, i32(cover_linear(min(f.x, f.y), 0, w)), 16u), 0));
  }
  if ((rule.rules.w & 1u) != 0u) {
    let n = i32(cover_fbm(cover_mix(rule.edge.x, 0x632be5abu), rule.cluster.z, rule.cluster.w, x, z));
    let t = i32(rule.cluster.x);
    let band = i32(rule.cluster.y);
    edge = cover_qmul(edge, cover_ramp(n, t - band, t + band));
  }
  return vec2<u32>(cover_qmul(edge, cover_share(rule.rules.y, x, z, COVER_ONE)), edge);
}
