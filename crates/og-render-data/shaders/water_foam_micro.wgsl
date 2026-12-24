// The foam's micro-structure (foam/micro.rs): two tiles drawn once into the foam field's last layers and mipped, which
// the surface lays over the world (water_foam.wgsl foam_look). Each repeats over its tile (periodic noise, its lattice
// whole cells a tile):
//
// - the clumps (layer 0): r the relief of the foam's mass, domain-warped gradient noise mapped through the normal's
//   distribution so it spreads evenly over 0..1 (where the relief stands over 1 - cover, about a cover's share of the
//   tile is foam); gb its slope over the tile's uv; a the bubbles that open an old foam's mass (1 in the foam, 0 in a
//   bubble), of three sizes, the small ones many and the large ones few;
// - the web (layer 1): r and g the threads between the holes of two sizes of bubble, wide where three holes meet and
//   of uneven width, b the low noise that breaks the web up as it thins.
//
// The halving pass makes each mip the box mean of the one above. Prepended by the library.

struct FoamMicro {
  // x: the texels along the target's edge, y: the layer drawn (0 the clumps, 1 the web), zw unused.
  head: vec4<f32>,
};

@group(0) @binding(0) var<uniform> micro: FoamMicro;
// The mip above the one drawn (the halving pass's source).
@group(0) @binding(1) var micro_above: texture_2d_array<f32>;

@vertex
fn vs_micro(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  return fullscreen_clip(i);
}

// Gradient noise summed over `octaves` octaves from `period` lattice cells a tile, each twice as fine and half as strong.
fn foam_fbm(uv: vec2<f32>, period: i32, octaves: i32, seed: u32) -> f32 {
  var s = 0.0;
  var a = 0.5;
  var per = period;
  for (var o = 0; o < octaves; o++) {
    s += a * grad_noise2_periodic(uv * f32(per), vec2<i32>(per), seed + u32(o));
    per *= 2;
    a *= 0.5;
  }
  return s;
}

// A point of each of the `period`² cells of the tile, jittered (0..1 in its cell), and a radius share (0..1).
fn foam_cell(c: vec2<i32>, period: i32, seed: u32) -> vec3<f32> {
  let w = ((c % period) + period) % period;
  let h = pcg((bitcast<u32>(w.x) * 73856093u) ^ (bitcast<u32>(w.y) * 19349663u) ^ (seed * 0x9e3779b9u));
  let k = pcg(h ^ 0x2545f491u);
  return vec3<f32>(hash_to_unit(h), hash_to_unit(k), hash_to_unit(pcg(k)));
}

// The tile's cells at `uv`: the distances to the three nearest points (in cells), and the least of a point's distance
// over its own radius, a bubble's (up to half a cell; the higher `rare`, the fewer are large).
fn foam_voronoi(uv: vec2<f32>, period: i32, seed: u32, rare: f32) -> vec4<f32> {
  let p = uv * f32(period);
  let i = vec2<i32>(floor(p));
  let f = p - floor(p);
  var d1 = 9.0;
  var d2 = 9.0;
  var d3 = 9.0;
  var r1 = 9.0;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let o = vec2<i32>(x, y);
      let c = foam_cell(i + o, period, seed);
      let d = length(vec2<f32>(o) + 0.05 + 0.9 * c.xy - f);
      if (d < d1) {
        d3 = d2;
        d2 = d1;
        d1 = d;
      } else if (d < d2) {
        d3 = d2;
        d2 = d;
      } else if (d < d3) {
        d3 = d;
      }
      r1 = min(r1, d / mix(0.05, 0.47, pow(c.z, rare)));
    }
  }
  return vec4<f32>(d1, d2, d3, r1);
}

// The relief of the foam's mass at `uv`: noise some seven clumps a tile, warped by a coarser noise so its clumps run
// ragged, spread evenly over 0..1.
fn foam_relief(uv: vec2<f32>) -> f32 {
  let w = vec2<f32>(foam_fbm(uv, 3, 3, 11u), foam_fbm(uv + vec2<f32>(0.31, 0.67), 3, 3, 17u));
  let h = foam_fbm(uv + w * 0.12, 7, 5, 23u);
  return normal_share(h / 0.2);
}

// Bubbles: 1 in the foam, 0 inside a bubble.
fn foam_bubbles(uv: vec2<f32>, period: i32, seed: u32, rare: f32) -> f32 {
  return smoothstep(0.8, 1.2, foam_voronoi(uv, period, seed, rare).w);
}

// The threads between the cells at `uv`, `width` of a cell wide: 1 on a thread, 0 in a hole. The third point rounds the
// holes' corners and fills the places where threads meet, as a liquid film draws in there.
fn foam_threads(uv: vec2<f32>, period: i32, seed: u32, width: f32) -> f32 {
  let v = foam_voronoi(uv, period, seed, 1.0);
  let gaps = max(v.yz - v.x, vec2<f32>(1e-4));
  return 1.0 - smoothstep(0.0, width, gaps.x * gaps.y / (gaps.x + gaps.y));
}

// `uv` moved about by up to some `reach` of the tile, by noise from `period` cells a tile: no hole is round, no thread
// straight.
fn foam_warp(uv: vec2<f32>, period: i32, reach: f32, seed: u32) -> vec2<f32> {
  return uv + reach * vec2<f32>(foam_fbm(uv, period, 3, seed), foam_fbm(uv, period, 3, seed + 6u));
}

@fragment
fn fs_micro(@builtin(position) px: vec4<f32>) -> @location(0) vec4<f32> {
  let n = micro.head.x;
  let uv = px.xy / n;
  if (micro.head.y < 0.5) {
    let e = 1.0 / n;
    let h = foam_relief(uv);
    let du = (foam_relief(uv + vec2<f32>(e, 0.0)) - foam_relief(uv - vec2<f32>(e, 0.0))) / (2.0 * e);
    let dv = (foam_relief(uv + vec2<f32>(0.0, e)) - foam_relief(uv - vec2<f32>(0.0, e))) / (2.0 * e);
    let q = foam_warp(uv, 23, 0.012, 61u);
    let b = foam_bubbles(q, 41, 37u, 2.5) * mix(0.25, 1.0, foam_bubbles(q, 97, 53u, 1.5));
    return vec4<f32>(h, du, dv, b * mix(0.55, 1.0, foam_bubbles(uv, 193, 71u, 1.0)));
  }
  let q = foam_warp(uv, 11, 0.03, 73u);
  let uneven = foam_fbm(uv + vec2<f32>(0.5, 0.0), 7, 3, 83u);
  let threads = foam_threads(q, 23, 41u, 0.2 + 0.25 * uneven);
  let fine = foam_threads(q, 61, 43u, 0.3);
  let whole = foam_fbm(uv, 3, 4, 47u) * 1.4 + 0.5;
  return vec4<f32>(threads, fine, clamp(whole, 0.0, 1.0), 0.0);
}

// The mip below `micro_above`'s: each texel the mean of the four above it.
@fragment
fn fs_halve(@builtin(position) px: vec4<f32>) -> @location(0) vec4<f32> {
  let p = vec2<i32>(px.xy) * 2;
  let l = i32(micro.head.y);
  return 0.25 * (textureLoad(micro_above, p, l, 0) + textureLoad(micro_above, p + vec2<i32>(1, 0), l, 0)
    + textureLoad(micro_above, p + vec2<i32>(0, 1), l, 0) + textureLoad(micro_above, p + vec2<i32>(1, 1), l, 0));
}
