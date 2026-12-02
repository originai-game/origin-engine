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

fn cover_box_local(b: CoverBox, x: i32, z: i32) -> vec2<i32> {
  let dx = x - b.centre.x;
  let dz = z - b.centre.z;
  let c = b.turn.x;
  let s = b.turn.y;
  return vec2<i32>(cover_smul_shr(dx, c, 15u) + cover_smul_shr(dz, s, 15u),
    cover_smul_shr(dz, c, 15u) - cover_smul_shr(dx, s, 15u));
}

fn cover_box_covers(b: CoverBox, x: i32, z: i32) -> bool {
  let l = cover_box_local(b, x, z);
  return cover_uabs(l.x) <= u32(b.half.x) && cover_uabs(l.y) <= u32(b.half.z);
}

// Rule `k`'s (its place in the job) chance and edge at (x, z), Q16 both;
// `h` the copy's own hash.
fn cover_chance(k: u32, x: i32, z: i32, h: u32) -> vec2<u32> {
  let rule = cover_job.rules[k];
  let hole = cover_job.ground.y;
  if (hole != COVER_NONE && cover_nearest(hole, x, z) != 0u) { return vec2<u32>(0u); }
  if (rule.masks.x != COVER_NONE && cover_share(rule.masks.x, x, z, 0u) >= rule.masks.y) { return vec2<u32>(0u); }
  if (rule.masks.z != COVER_NONE && cover_share(rule.masks.z, x, z, 0u) >= rule.masks.w) { return vec2<u32>(0u); }
  var y = 0;
  if (cover_job.ground.x != COVER_NONE) { y = cover_sample(cover_job.ground.x, x, z); }
  for (var i = 0u; i < cover_job.counts.z; i++) {
    let b = cover_job.clearings[i];
    if (cover_box_covers(b, x, z) && cover_uabs(y - b.centre.y) <= u32(b.half.y)) { return vec2<u32>(0u); }
  }
  if ((rule.rules.w & 2u) != 0u) {
    let avoid = i32(rule.place.y);
    for (var i = 0u; i < cover_job.counts.w; i++) {
      let b = cover_job.waters[i];
      if (cover_box_covers(b, x, z) && y < b.centre.y + avoid) { return vec2<u32>(0u); }
    }
  }
  var edge = COVER_ONE;
  let layers = rule.rules.z;
  if (layers != 0u) {
    let width = rule.edge.y;
    let warp = cover_warp(rule.edge.x, rule.edge.z, rule.edge.w, width, x, z);
    let half = i32(min(width / 2u, 1u << 15u));
    let ox = ((i32(cover_draw16(h, 11u)) - 32768) * half) >> 15u;
    let oz = ((i32(cover_draw16(h, 12u)) - 32768) * half) >> 15u;
    let cx = x + warp.x;
    let cz = z + warp.y;
    let a = cover_presence(layers, cx + ox, cz + oz);
    let b = cover_presence(layers, cx - ox, cz - oz);
    edge = (a + b) >> 1u;
  }
  if ((rule.rules.w & 1u) != 0u) {
    let n = i32(cover_fbm(cover_mix(rule.edge.x, 0x632be5abu), rule.cluster.z, rule.cluster.w, x, z));
    let t = i32(rule.cluster.x);
    let band = i32(rule.cluster.y);
    edge = cover_qmul(edge, cover_ramp(n, t - band, t + band));
  }
  return vec2<u32>(cover_qmul(edge, cover_share(rule.rules.y, x, z, COVER_ONE)), edge);
}
