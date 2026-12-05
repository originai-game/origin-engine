// og-cover noise.rs: integer value noise.

const COVER_TURN_C: i32 = 109801;
const COVER_TURN_S: i32 = 75119;

fn cover_lattice(seed: u32, qx: i32, qz: i32) -> u32 {
  let ix = qx >> 8u;
  let iz = qz >> 8u;
  let ux = cover_smooth(u32(qx & 255) << 8u);
  let uz = cover_smooth(u32(qz & 255) << 8u);
  let v00 = i32(cover_mix(cover_mix(seed, u32(ix)), u32(iz)) >> 16u);
  let v10 = i32(cover_mix(cover_mix(seed, u32(ix + 1)), u32(iz)) >> 16u);
  let v01 = i32(cover_mix(cover_mix(seed, u32(ix)), u32(iz + 1)) >> 16u);
  let v11 = i32(cover_mix(cover_mix(seed, u32(ix + 1)), u32(iz + 1)) >> 16u);
  let a = v00 + cover_smul_shr(v10 - v00, i32(ux), 16u);
  let b = v01 + cover_smul_shr(v11 - v01, i32(ux), 16u);
  return u32(a + cover_smul_shr(b - a, i32(uz), 16u));
}

// Three octaves of `size` patches (inv, shift: noise.rs Reciprocal), Q16.
fn cover_fbm(seed: u32, inv: u32, shift: u32, x: i32, z: i32) -> u32 {
  var qx = cover_smul_shr(x, i32(inv), shift);
  var qz = cover_smul_shr(z, i32(inv), shift);
  var sum = 0u;
  for (var octave = 0u; octave < 3u; octave++) {
    sum += (4u >> octave) * cover_lattice(cover_mix(seed, octave), qx, qz);
    let tx = cover_smul_shr(qx, COVER_TURN_C, 16u) - cover_smul_shr(qz, COVER_TURN_S, 16u);
    let tz = cover_smul_shr(qx, COVER_TURN_S, 16u) + cover_smul_shr(qz, COVER_TURN_C, 16u);
    qx = tx;
    qz = tz;
  }
  return min(sum / 7u, COVER_ONE - 1u);
}

fn cover_warp(seed: u32, inv: u32, shift: u32, width: u32, x: i32, z: i32) -> vec2<i32> {
  let w = i32(min(width, 1u << 16u));
  // Both axes' noise from one call site: a driver inlines every call.
  let salts = vec2<u32>(0x2545f491u, 0x7f4a7c15u);
  var n = vec2<i32>(0, 0);
  for (var i = 0u; i < 2u; i++) { n[i] = i32(cover_fbm(cover_hash(seed ^ salts[i]), inv, shift, x, z)); }
  return vec2<i32>(((n.x - 32768) * w) >> 15u, ((n.y - 32768) * w) >> 15u);
}
