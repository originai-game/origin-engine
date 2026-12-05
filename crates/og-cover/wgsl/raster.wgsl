// og-cover raster.rs: a raster's texels around a position, bilinear
// samples and the height field's slope. The host's cover_texel(raster,
// c, r) returns texel (c, r) of the raster's data.

const COVER_FORMAT_HEIGHT: u32 = 1u;
const COVER_FORMAT_BYTE: u32 = 2u;
const COVER_STEEPEST: i32 = 45056;

struct CoverCorners {
  c: vec2<u32>,
  r: vec2<u32>,
  f: vec2<i32>,
};

fn cover_coordinate(ra: CoverRaster, x: i32, axis: u32) -> i32 {
  return cover_smul_shr(x, i32(ra.inv[axis]), ra.shift) + ra.bias[axis];
}

fn cover_corners(id: u32, x: i32, z: i32) -> CoverCorners {
  let ra = cover_job.rasters[id];
  var k: CoverCorners;
  let tx = cover_coordinate(ra, x, 0u);
  let tz = cover_coordinate(ra, z, 1u);
  let ix = (tx >> 8u) - ra.first.x;
  let iz = (tz >> 8u) - ra.first.y;
  let last = vec2<i32>(ra.size) - 1;
  k.c = vec2<u32>(u32(clamp(ix, 0, last.x)), u32(clamp(ix + 1, 0, last.x)));
  k.r = vec2<u32>(u32(clamp(iz, 0, last.y)), u32(clamp(iz + 1, 0, last.y)));
  k.f = vec2<i32>(tx & 255, tz & 255);
  return k;
}

fn cover_read(id: u32, c: u32, r: u32) -> i32 {
  let v = cover_texel(id, c, r);
  if (cover_job.rasters[id].format == COVER_FORMAT_BYTE) { return i32(v * 257u + (v >> 7u)); }
  return i32(v);
}

fn cover_lerp(a: i32, b: i32, f: i32) -> i32 {
  return a + (((b - a) * f) >> 8u);
}

// The host's cover_texel is large (a terrain's height reads its resident
// pages) and a driver inlines every call site, so each function here reads
// texels from one site, in a loop over the texels it needs.
fn cover_sample(id: u32, x: i32, z: i32) -> i32 {
  let k = cover_corners(id, x, z);
  var v = array<i32, 4>(0, 0, 0, 0);
  for (var i = 0u; i < 4u; i++) { v[i] = cover_read(id, k.c[i & 1u], k.r[i >> 1u]); }
  let lo = cover_lerp(v[0], v[1], k.f.x);
  let hi = cover_lerp(v[2], v[3], k.f.x);
  return cover_lerp(lo, hi, k.f.y);
}

fn cover_share(id: u32, x: i32, z: i32, missing: u32) -> u32 {
  if (id == COVER_NONE) { return missing; }
  return u32(clamp(cover_sample(id, x, z), 0, i32(COVER_ONE)));
}

fn cover_nearest(id: u32, x: i32, z: i32) -> u32 {
  let k = cover_corners(id, x, z);
  return cover_texel(id, k.c.x, k.r.x);
}

fn cover_node_slope(id: u32, c: u32, r: u32, axis: u32) -> i32 {
  let ra = cover_job.rasters[id];
  let last = ra.size - 1u;
  var lo = c;
  var hi = c;
  if (axis == 0u) {
    lo = select(c - 1u, 0u, c == 0u);
    hi = min(c + 1u, last.x);
  } else {
    lo = select(r - 1u, 0u, r == 0u);
    hi = min(r + 1u, last.y);
  }
  let n = i32(hi) - i32(lo);
  if (n == 0) { return 0; }
  var v = array<i32, 2>(0, 0);
  for (var i = 0u; i < 2u; i++) {
    let at = select(lo, hi, i == 1u);
    v[i] = cover_read(id, select(c, at, axis == 0u), select(at, r, axis == 0u));
  }
  let dh = clamp(v[1] - v[0], -(1 << 21u) + 1, (1 << 21u) - 1);
  return clamp(dh * 1024 / (n * i32(ra.step[axis])), -COVER_STEEPEST, COVER_STEEPEST);
}

fn cover_gradient(id: u32, x: i32, z: i32) -> vec2<i32> {
  let k = cover_corners(id, x, z);
  // Each axis' slope at the four corners, from one call site: i's low
  // bits the corner, its high bit the axis.
  var s = array<i32, 8>(0, 0, 0, 0, 0, 0, 0, 0);
  for (var i = 0u; i < 8u; i++) { s[i] = cover_node_slope(id, k.c[i & 1u], k.r[(i >> 1u) & 1u], i >> 2u); }
  var g = vec2<i32>(0, 0);
  for (var a = 0u; a < 2u; a++) {
    let lo = cover_lerp(s[a * 4u], s[a * 4u + 1u], k.f.x);
    let hi = cover_lerp(s[a * 4u + 2u], s[a * 4u + 3u], k.f.x);
    g[a] = cover_lerp(lo, hi, k.f.y);
  }
  return g;
}

fn cover_steepness(g: vec2<i32>) -> i32 {
  return i32((u32(g.x * g.x) + u32(g.y * g.y)) >> 8u);
}
