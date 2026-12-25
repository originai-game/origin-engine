// The colours the probe GI's rays read off a textured mesh (gi_colors.rs):
// one thread a point of the grids over its triangles, writing the map's mean
// colour over the point's share of the triangle.

// Where the mesh's colours start, its triangles, their points, 0; then
// each triangle's three texture coordinates.
@group(0) @binding(0) var<storage, read> job: array<u32>;
// A word a triangle (its first point, counted from the first word, and its
// steps less one over 26 bits), then a word a point.
@group(0) @binding(1) var<storage, read_write> colors: array<u32>;
@group(0) @binding(2) var map: texture_2d<f32>;
@group(0) @binding(3) var map_sampler: sampler;

// Samples a side of a point's share.
const SIDE: u32 = 4u;

fn corner_uv(t: u32, k: u32) -> vec2f {
  let at = 4u + 6u * t + 2u * k;
  return bitcast<vec2f>(vec2u(job[at], job[at + 1u]));
}

@compute @workgroup_size(64)
fn cs_bake(@builtin(global_invocation_id) id: vec3u) {
  if (id.x >= job[2]) { return; }
  let i = job[1] + id.x;
  let first = job[0];
  // The last triangle whose points start at or before this one.
  var lo = 0u;
  var hi = job[1];
  while (hi - lo > 1u) {
    let mid = (lo + hi) / 2u;
    if ((colors[first + mid] & 0x3ffffffu) <= i) { lo = mid; } else { hi = mid; }
  }
  let head = colors[first + lo];
  let steps = (head >> 26u) + 1u;
  // Its row, each a point shorter than the one before.
  var x = i - (head & 0x3ffffffu);
  var y = 0u;
  while (x > steps - y) {
    x -= steps - y + 1u;
    y++;
  }
  let a = corner_uv(lo, 0u);
  let u = corner_uv(lo, 1u) - a;
  let v = corner_uv(lo, 2u) - a;
  let gx = u / f32(steps * SIDE);
  let gy = v / f32(steps * SIDE);
  var sum = vec3f(0.0);
  for (var k = 0u; k < SIDE * SIDE; k++) {
    let off = (vec2f(f32(k % SIDE), f32(k / SIDE)) + 0.5) / f32(SIDE) - 0.5;
    var at = clamp((vec2f(f32(x), f32(y)) + off) / f32(steps), vec2f(0.0), vec2f(1.0));
    at /= max(at.x + at.y, 1.0);
    sum += textureSampleGrad(map, map_sampler, a + u * at.x + v * at.y, gx, gy).rgb;
  }
  let color = sqrt(clamp(sum / f32(SIDE * SIDE), vec3f(0.0), vec3f(1.0)));
  colors[first + i] = pack4x8unorm(vec4f(color, 1.0));
}
