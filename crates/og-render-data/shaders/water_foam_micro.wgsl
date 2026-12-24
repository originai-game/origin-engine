// The foam's micro-structure (foam/micro.rs): two tiles drawn once into the foam field's last layers and mipped, which
// the surface lays over the world (water_foam.wgsl foam_look). Each repeats over its tile (periodic noise, its lattice
// whole cells a tile):
//
// - the clumps (layer 0): r the relief of the foam's mass, domain-warped gradient noise mapped through the normal's
//   distribution so it spreads evenly over 0..1 (where the relief stands over 1 - cover, about a cover's share of the
//   tile is foam); gb its slope over the tile's uv; a the bubbles that open an old foam's mass (1 in the foam, 0 in a
//   bubble of its cell's own radius: "Swiss cheese");
// - the film (layer 1): r how late the holes that open in it reach a place, spread evenly over 0..1 (where it stands
//   over 1 - cover, about a cover's share of the tile is still film), b the low noise that thins it in patches; g the
//   rims of the bubbles packed in it and a their thin tops, a fiftieth of a tile across.
//
// The halving pass makes each mip the box mean of the one above. Prepended by the library.

struct FoamMicro {
  // x: the texels along the target's edge, y: the layer drawn (0 the clumps, 1 the film), zw unused.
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

// How far `uv` is from the nearest of the tile's bubbles, over that one's radius: between `small` and `large` of a cell,
// the larger the rarer by the power `rare`.
fn foam_round(uv: vec2<f32>, period: i32, seed: u32, small: f32, large: f32, rare: f32) -> f32 {
  let p = uv * f32(period);
  let i = vec2<i32>(floor(p));
  let f = p - floor(p);
  var r = 9.0;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let o = vec2<i32>(x, y);
      let c = foam_cell(i + o, period, seed);
      let d = length(vec2<f32>(o) + 0.05 + 0.9 * c.xy - f);
      r = min(r, d / mix(small, large, pow(c.z, rare)));
    }
  }
  return r;
}

// The relief of the foam's mass at `uv`: noise some seven clumps a tile, warped by a coarser noise so its clumps run
// ragged, spread evenly over 0..1.
fn foam_relief(uv: vec2<f32>) -> f32 {
  let w = vec2<f32>(foam_fbm(uv, 3, 3, 11u), foam_fbm(uv + vec2<f32>(0.31, 0.67), 3, 3, 17u));
  let h = foam_fbm(uv + w * 0.12, 7, 5, 23u);
  return normal_share(h / 0.2);
}

// Bubbles: 1 in the foam, 0 inside a bubble.
fn foam_bubbles(uv: vec2<f32>, period: i32, seed: u32) -> f32 {
  return smoothstep(0.8, 1.2, foam_round(uv, period, seed, 0.06, 0.45, 1.0));
}

// How late the holes that open in the film reach `uv`. A film of bubbles thins by its bubbles bursting: round holes of
// every size open and widen until they meet, the wide ones faster. What is left between them are bands with curved
// edges, wide where three holes stand apart and thin where two near each other; they part there, into shards. The
// distances' spread is the normal's once raised to 0.8 (fitted over the tile), and is mapped even by it.
fn foam_film(uv: vec2<f32>) -> f32 {
  let w = vec2<f32>(foam_fbm(uv, 5, 3, 11u), foam_fbm(uv, 5, 3, 17u));
  let at = uv + 0.03 * w;
  var h = foam_round(at, 7, 73u, 0.12, 0.62, 0.9);
  h = min(h, 1.12 * foam_round(at, 17, 79u, 0.12, 0.55, 1.3));
  h = min(h, 1.35 * foam_round(at, 43, 83u, 0.08, 0.5, 2.0));
  return normal_share((pow(h, 0.8) - 0.836) / 0.333);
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
    let b = min(foam_bubbles(uv, 29, 37u), 0.4 + 0.6 * foam_bubbles(uv, 61, 53u));
    return vec4<f32>(h, du, dv, b);
  }
  let whole = foam_fbm(uv, 3, 4, 47u) * 1.4 + 0.5;
  let bubble = foam_round(uv, 89, 59u, 0.2, 0.62, 1.0);
  let rim = (bubble - 1.0) / 0.22;
  return vec4<f32>(foam_film(uv), exp(-rim * rim), clamp(whole, 0.0, 1.0), 1.0 - smoothstep(0.75, 1.0, bubble));
}

// The mip below `micro_above`'s: each texel the mean of the four above it.
@fragment
fn fs_halve(@builtin(position) px: vec4<f32>) -> @location(0) vec4<f32> {
  let p = vec2<i32>(px.xy) * 2;
  let l = i32(micro.head.y);
  return 0.25 * (textureLoad(micro_above, p, l, 0) + textureLoad(micro_above, p + vec2<i32>(1, 0), l, 0)
    + textureLoad(micro_above, p + vec2<i32>(0, 1), l, 0) + textureLoad(micro_above, p + vec2<i32>(1, 1), l, 0));
}
