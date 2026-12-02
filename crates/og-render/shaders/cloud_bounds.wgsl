// The volumetric layers' bounds (clouds/bounds.rs): the pyramid of each
// layer's (lo, hi), the lowest base and highest top of its cloud's
// envelope, from the first level the shadow's bake writes (one column of
// the field a texel, cloud_shadow_bake.wgsl), and on the second level how
// far across the field the nearest texel with cloud stands (b, in its
// texels; a jump flood, Rong and Tan 2006). The second level spreads
// each texel's bounds over the first level's texels within
// CLOUD_BOUNDS_SPREAD of its own, so a point anywhere in a texel of it or
// of any level past it has every cloud some 200 m round it within its
// bounds: the bake read each column's envelope at its own heights, and the
// envelope between them stands up to some 100 m aside (its lean, its
// lobes). Each next level holds its two by two's. A texel with no cloud
// holds lo over hi.

@group(0) @binding(0) var bounds_in: texture_2d_array<f32>;
@group(0) @binding(1) var bounds_out: texture_storage_2d_array<rgba16float, write>;
// x: the flood's jump (texels).
@group(0) @binding(2) var<uniform> bounds_jump: vec4<u32>;

// The first level's texels each side of a texel's own two by two that the
// second level spreads it over: 210 m at the default scale.
const CLOUD_BOUNDS_SPREAD: i32 = 3;

// No cloud: lo over hi (a half float's range).
const CLOUD_BOUNDS_NONE: vec2<f32> = vec2<f32>(60000.0, -60000.0);

// The bounds over `bounds_in`'s texels `lo` to `hi` (inclusive), wrapping
// round the field.
fn cloud_bounds_over(lo: vec2<i32>, hi: vec2<i32>, layer: u32) -> vec2<f32> {
  let n = vec2<i32>(textureDimensions(bounds_in));
  var b = CLOUD_BOUNDS_NONE;
  for (var y = lo.y; y <= hi.y; y++) {
    for (var x = lo.x; x <= hi.x; x++) {
      let v = textureLoad(bounds_in, (vec2<i32>(x, y) % n + n) % n, layer, 0).rg;
      b = vec2<f32>(min(b.x, v.x), max(b.y, v.y));
    }
  }
  return b;
}

@compute @workgroup_size(8, 8, 1)
fn spread(@builtin(global_invocation_id) id: vec3<u32>) {
  if (any(id.xy >= textureDimensions(bounds_out))) { return; }
  let at = vec2<i32>(id.xy) * 2;
  let b = cloud_bounds_over(at - CLOUD_BOUNDS_SPREAD, at + 1 + CLOUD_BOUNDS_SPREAD, id.z);
  textureStore(bounds_out, id.xy, id.z, vec4<f32>(b, 0.0, 0.0));
}

@compute @workgroup_size(8, 8, 1)
fn halve(@builtin(global_invocation_id) id: vec3<u32>) {
  if (any(id.xy >= textureDimensions(bounds_out))) { return; }
  let at = vec2<i32>(id.xy) * 2;
  let b = cloud_bounds_over(at, at + 1, id.z);
  textureStore(bounds_out, id.xy, id.z, vec4<f32>(b, 0.0, 0.0));
}

// The flood's texels (the second level's size): x, y its bounds, z, w the
// nearest texel with cloud found so far (negative: none).
@compute @workgroup_size(8, 8, 1)
fn seed(@builtin(global_invocation_id) id: vec3<u32>) {
  if (any(id.xy >= textureDimensions(bounds_out))) { return; }
  let b = textureLoad(bounds_in, vec2<i32>(id.xy), id.z, 0).rg;
  let at = select(vec2<f32>(-1.0), vec2<f32>(id.xy), b.x <= b.y);
  textureStore(bounds_out, id.xy, id.z, vec4<f32>(b, at));
}

// The distance (texels) between `a` and `b` on a field of `n` that wraps.
fn cloud_bounds_apart(a: vec2<f32>, b: vec2<f32>, n: vec2<f32>) -> f32 {
  let d = abs(a - b);
  return length(min(d, n - d));
}

@compute @workgroup_size(8, 8, 1)
fn flood(@builtin(global_invocation_id) id: vec3<u32>) {
  let n = vec2<i32>(textureDimensions(bounds_out));
  if (any(vec2<i32>(id.xy) >= n)) { return; }
  let here = vec2<f32>(id.xy);
  let own = textureLoad(bounds_in, vec2<i32>(id.xy), id.z, 0);
  var best = own.zw;
  var best_d = select(1e9, cloud_bounds_apart(here, best, vec2<f32>(n)), best.x >= 0.0);
  let jump = i32(bounds_jump.x);
  for (var k = 0; k < 9; k++) {
    let q = ((vec2<i32>(id.xy) + vec2<i32>(k % 3 - 1, k / 3 - 1) * jump) % n + n) % n;
    let c = textureLoad(bounds_in, q, id.z, 0).zw;
    if (c.x < 0.0) { continue; }
    let d = cloud_bounds_apart(here, c, vec2<f32>(n));
    if (d < best_d) {
      best_d = d;
      best = c;
    }
  }
  textureStore(bounds_out, id.xy, id.z, vec4<f32>(own.xy, best));
}

@compute @workgroup_size(8, 8, 1)
fn reach(@builtin(global_invocation_id) id: vec3<u32>) {
  let n = textureDimensions(bounds_out);
  if (any(id.xy >= n)) { return; }
  let v = textureLoad(bounds_in, vec2<i32>(id.xy), id.z, 0);
  let d = select(CLOUD_BOUNDS_FAR, cloud_bounds_apart(vec2<f32>(id.xy), v.zw, vec2<f32>(n)), v.z >= 0.0);
  textureStore(bounds_out, id.xy, id.z, vec4<f32>(v.xy, d, 0.0));
}

// The reach (texels) of a layer with no cloud at all.
const CLOUD_BOUNDS_FAR: f32 = 60000.0;
