// og-cover fixed.rs: hashes, exact wide products and the fade curve, the
// same bits as the CPU's. 64-bit products are (lo, hi) pairs of 16-bit
// limbs' sums.

const COVER_ONE: u32 = 65536u;
const COVER_NONE: u32 = 0xffffffffu;
const COVER_HEIGHT_UNITS: f32 = 1024.0;

fn cover_hash(v: u32) -> u32 {
  var x = v;
  x ^= x >> 16u;
  x *= 0x7feb352du;
  x ^= x >> 15u;
  x *= 0x846ca68bu;
  return x ^ (x >> 16u);
}

fn cover_mix(h: u32, v: u32) -> u32 {
  return cover_hash(h ^ cover_hash(v));
}

fn cover_draw16(h: u32, k: u32) -> u32 {
  return cover_hash(h ^ (k * 0x9e3779b9u)) >> 16u;
}

fn cover_uabs(a: i32) -> u32 {
  return u32(select(a, -a, a < 0));
}

// a · b as (lo, hi).
fn cover_mul_wide(a: u32, b: u32) -> vec2<u32> {
  let a0 = a & 0xffffu;
  let a1 = a >> 16u;
  let b0 = b & 0xffffu;
  let b1 = b >> 16u;
  let p00 = a0 * b0;
  let p01 = a0 * b1;
  let p10 = a1 * b0;
  let p11 = a1 * b1;
  let mid = (p00 >> 16u) + (p01 & 0xffffu) + (p10 & 0xffffu);
  let lo = (p00 & 0xffffu) | (mid << 16u);
  let hi = p11 + (p01 >> 16u) + (p10 >> 16u) + (mid >> 16u);
  return vec2<u32>(lo, hi);
}

// The low 32 bits of v >> s (s below 64).
fn cover_shr64(v: vec2<u32>, s: u32) -> u32 {
  if (s == 0u) { return v.x; }
  if (s < 32u) { return (v.x >> s) | (v.y << (32u - s)); }
  return v.y >> (s - 32u);
}

fn cover_mul_shr(a: u32, b: u32, s: u32) -> u32 {
  return cover_shr64(cover_mul_wide(a, b), s);
}

// floor(a · b / 2^s).
fn cover_smul_shr(a: i32, b: i32, s: u32) -> i32 {
  let m = cover_mul_wide(cover_uabs(a), cover_uabs(b));
  if ((a < 0) == (b < 0) || (m.x == 0u && m.y == 0u)) { return i32(cover_shr64(m, s)); }
  // −ceil(m / 2^s) = −((m + 2^s − 1) >> s).
  var add = vec2<u32>(0u, 0u);
  if (s > 0u && s < 32u) {
    add = vec2<u32>((1u << s) - 1u, 0u);
  } else if (s >= 32u) {
    add = vec2<u32>(0xffffffffu, (1u << (s - 32u)) - 1u);
  }
  let lo = m.x + add.x;
  let carry = select(0u, 1u, lo < m.x);
  return -i32(cover_shr64(vec2<u32>(lo, m.y + add.y + carry), s));
}

fn cover_qmul(a: u32, b: u32) -> u32 {
  return cover_mul_shr(a, b, 16u);
}

fn cover_smooth(t: u32) -> u32 {
  if (t >= COVER_ONE) { return COVER_ONE; }
  let t2 = (t * t) >> 16u;
  let t3 = (t2 * t) >> 16u;
  return 3u * t2 - 2u * t3;
}

fn cover_bits(v: u32) -> u32 {
  if (v == 0u) { return 0u; }
  return firstLeadingBit(v) + 1u;
}

fn cover_linear(v: i32, e0: i32, e1: i32) -> u32 {
  if (e1 <= e0) { return select(0u, COVER_ONE, v >= e1); }
  if (v <= e0) { return 0u; }
  if (v >= e1) { return COVER_ONE; }
  let span = u32(e1 - e0);
  let num = u32(v - e0);
  let k = max(cover_bits(span), 15u) - 15u;
  let d = max(span >> k, 1u);
  return min(((num >> k) << 16u) / d, COVER_ONE);
}

fn cover_ramp(v: i32, e0: i32, e1: i32) -> u32 {
  return cover_smooth(cover_linear(v, e0, e1));
}

fn cover_band(v: i32, e: vec4<i32>) -> u32 {
  return cover_qmul(cover_ramp(v, e.x, e.y), COVER_ONE - cover_ramp(v, e.z, e.w));
}

fn cover_isqrt(v: u32) -> u32 {
  var x = v;
  var r = 0u;
  var bit = 1u << 30u;
  while (bit > x) { bit >>= 2u; }
  while (bit != 0u) {
    if (x >= r + bit) {
      x -= r + bit;
      r = (r >> 1u) + bit;
    } else {
      r >>= 1u;
    }
    bit >>= 2u;
  }
  return r;
}

fn cover_power(t0: u32, k: i32) -> u32 {
  var t = min(t0, COVER_ONE);
  if (k >= 0) {
    for (var i = 0; i < k; i++) { t = cover_qmul(t, t); }
  } else {
    for (var i = 0; i < -k; i++) {
      t = select(cover_isqrt(t << 16u), COVER_ONE, t >= COVER_ONE);
    }
  }
  return t;
}

fn cover_skewed(t: u32, skew: i32) -> u32 {
  let k = skew >> 8u;
  let f = skew & 255;
  let a = i32(cover_power(t, k));
  if (f == 0) { return u32(a); }
  let b = i32(cover_power(t, k + 1));
  return u32(a + (((b - a) * f) >> 8u));
}

fn cover_nearer(dx: i32, dz: i32, g: u32) -> bool {
  let ax = cover_uabs(dx);
  let az = cover_uabs(dz);
  if (ax >= g || az >= g) { return false; }
  return ax * ax + az * az < g * g;
}

fn cover_disc(h: u32, k: u32) -> vec2<i32> {
  for (var i = 0u; i < 8u; i++) {
    let a = i32(cover_draw16(h, k + 2u * i)) - 32768;
    let b = i32(cover_draw16(h, k + 2u * i + 1u)) - 32768;
    let d = u32(a * a) + u32(b * b);
    if (d > (1u << 16u) && d <= (1u << 30u)) { return vec2<i32>(a, b); }
  }
  return vec2<i32>(0, 32767);
}

fn cover_floor_div(a: i32, b: i32) -> i32 {
  let q = a / b;
  return select(q, q - 1, (a % b != 0) && (a < 0));
}
