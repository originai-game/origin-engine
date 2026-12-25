// The light under a surface, spread over the screen (shading/diffusion.rs):
// the image of it the lit pass leaves (subsurface.wgsl `Diffused`), blurred by
// Christensen and Burley's profile at its size in metres.
//
// A lobe of that profile, exp(-r / a) / (2 pi a r), is exactly a mixture of
// Gaussians whose standard deviation is a |z|, z a standard normal (its
// Fourier transform, 1 / sqrt(1 + a^2 k^2), is that of a gamma mixture). So
// one ladder of Gaussian blurs, each made from the last, serves every channel
// and every distance: a pixel takes from each level the share of its own
// mixture that lies there, by the error function. Under a pixel, all of it
// is the unblurred image, and it leaves it without a step.
//
// After two blurs nothing is left that a pixel in two each way does not hold
// (0.2% of the finest wave it cannot), so the rest of the ladder and its part
// of the sum are at half the size (`HALF_FROM`).

// The first blur at half size (diffusion.rs `HALF_FROM`).
const HALF_FROM: u32 = 2u;

struct Blur {
  size: vec2<f32>,    // the screen's, in pixels
  metres: f32,        // across a pixel, at a metre of depth or (flat) any
  flat_view: f32,     // 1: the camera is orthographic
  levels: f32,        // blurs in the ladder
}

@group(0) @binding(0) var<uniform> blur: Blur;
@group(0) @binding(1) var light_tex: texture_2d<f32>;
@group(0) @binding(2) var depth_tex: texture_2d<f32>;
@group(0) @binding(3) var reach_tex: texture_2d<f32>;
@group(0) @binding(4) var light_sampler: sampler;
// For `fs_up` alone: the half-size part of the sum, and the light that made it.
@group(0) @binding(5) var half_sum_tex: texture_2d<f32>;
@group(0) @binding(6) var half_light_tex: texture_2d<f32>;

struct VsOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) @interpolate(flat) step: u32,  // twice the level, plus one down the screen
}

@vertex
fn vs(@builtin(vertex_index) i: u32, @builtin(instance_index) step: u32) -> VsOut {
  let x = f32((i << 1u) & 2u) * 2.0 - 1.0;
  let y = 1.0 - f32(i & 2u) * 2.0;
  return VsOut(vec4<f32>(x, y, 0.0, 1.0), step);
}

// Metres across a pixel at a view depth.
fn pixel_metres(depth: f32) -> f32 {
  return blur.metres * mix(depth, 1.0, blur.flat_view);
}

fn depth_at(p: vec2<i32>) -> f32 {
  return textureLoad(depth_tex, clamp(p, vec2<i32>(0), vec2<i32>(blur.size) - 1), 0).r;
}

// How the depth goes on to the next pixel along `way`, on the side it changes
// less: across an edge, along the surface `p` is on.
fn slope_at(p: vec2<i32>, way: vec2<i32>, depth: f32, px: f32) -> f32 {
  let before = depth - depth_at(p - way);
  let after = depth_at(p + way) - depth;
  return clamp(select(after, before, abs(before) < abs(after)), -4.0 * px, 4.0 * px);
}

// Full pixels a texel of a blur's images is wide. (A half-size texel has the
// depth and the reach of the first of its four.)
fn texel_of(step: u32) -> i32 { return select(1, 2, (step >> 1u) >= HALF_FROM); }

// One way of one blur: the cubic B-spline's five taps, 2^level pixels apart,
// whose variance is that distance squared. The taps lie on the surface: closer
// on the screen where it turns away, and lighter by what stands off its plane.
fn blurred(pos: vec2<f32>, step: u32) -> vec4<f32> {
  let texel = vec2<i32>(pos);
  let here = textureLoad(light_tex, texel, 0);
  if (here.a <= 0.0) { discard; }
  let axis = select(vec2<f32>(1.0, 0.0), vec2<f32>(0.0, 1.0), (step & 1u) == 1u);
  let wide = texel_of(step);
  let p = texel * wide;
  let depth = depth_at(p);
  let px = pixel_metres(depth);
  let slope = slope_at(p, vec2<i32>(axis), depth, px);
  let apart = f32(1u << (step >> 1u));
  let tap = apart / f32(wide) / sqrt(1.0 + slope * slope / (px * px));
  let off = 1.0 / (2.0 * apart * apart * px * px);
  let size = vec2<f32>(textureDimensions(light_tex));
  var sum = here * 0.375;
  for (var i = -2; i <= 2; i++) {
    if (i == 0) { continue; }
    let at = pos + axis * (tap * f32(i));
    let q = vec2<i32>(floor(at)) * wide;
    let from_plane = depth_at(q) - depth - slope * dot(vec2<f32>(q - p), axis);
    let w = select(0.25, 0.0625, abs(i) == 2) * exp(-from_plane * from_plane * off);
    sum += w * textureSampleLevel(light_tex, light_sampler, at / size, 0.0);
  }
  return vec4<f32>(sum.rgb / max(sum.a, 1e-6), 1.0) * here.a;
}

fn erf(x: vec3<f32>) -> vec3<f32> {
  // Abramowitz and Stegun, 7.1.26.
  let t = 1.0 / (1.0 + 0.3275911 * x);
  let p = ((((1.061405429 * t - 1.453152027) * t + 1.421413741) * t - 0.284496736) * t + 0.254829592) * t;
  return 1.0 - p * exp(-x * x);
}

// Of a lobe of scale `a` (pixels), the share of its Gaussians narrower than
// variance `v`, and those Gaussians' summed variance.
struct Narrower { share: vec3<f32>, variance: vec3<f32> }
fn narrower(v: f32, a: vec3<f32>) -> Narrower {
  let u = sqrt(v) / a;
  let share = erf(u * 0.70710678);
  return Narrower(share, a * a * (share - 0.79788456 * u * exp(-0.5 * u * u)));
}

// Blur `level`'s variance in pixels squared: the sum of 4^i below it.
fn level_variance(level: f32) -> f32 { return (exp2(2.0 * level) - 1.0) / 3.0; }

// Of the Gaussians between blurs `level` and the next, what each of the two
// takes, by variance: (this one's, the next one's).
struct Shared { low: vec3<f32>, high: vec3<f32> }
fn shared_between(level: f32, a: vec3<f32>) -> Shared {
  let lo = level_variance(level);
  let hi = level_variance(level + 1.0);
  let n0 = narrower(lo, a);
  let n1 = narrower(hi, a);
  let share = n1.share - n0.share;
  let high = clamp((n1.variance - n0.variance - lo * share) / (hi - lo), vec3<f32>(0.0), share);
  return Shared(share - high, high);
}

fn lobe_weight(level: f32, a: vec3<f32>) -> vec3<f32> {
  var w = vec3<f32>(0.0);
  if (level > 0.0) { w += shared_between(level - 1.0, a).high; }
  if (level < blur.levels) {
    w += shared_between(level, a).low;
  } else {
    w += 1.0 - narrower(level_variance(level), a).share;
  }
  return w;
}

// What pixel `p` takes of blur `level` (0: the image itself): a quarter of
// the profile is a lobe of its distance, three quarters one of three times it.
fn level_weight(p: vec2<i32>, level: f32) -> vec4<f32> {
  let reach = textureLoad(reach_tex, p, 0);
  let d = max(reach.rgb / max(reach.a, 1e-6) / pixel_metres(depth_at(p)), vec3<f32>(1e-3));
  let w = 0.25 * lobe_weight(level, d) + 0.75 * lobe_weight(level, 3.0 * d);
  return vec4<f32>(w, w.g);
}

struct Summed {
  @location(0) light: vec4<f32>,
  @location(1) sum: vec4<f32>,
}

// Across the screen; the first also begins the sum with the image itself.
@fragment
fn fs_first(in: VsOut) -> Summed {
  let p = vec2<i32>(in.pos.xy);
  return Summed(blurred(in.pos.xy, in.step), textureLoad(light_tex, p, 0) * level_weight(p, 0.0));
}

@fragment
fn fs_across(in: VsOut) -> @location(0) vec4<f32> {
  return blurred(in.pos.xy, in.step);
}

// Down it: the level's image, and what each pixel takes of it.
@fragment
fn fs_down(in: VsOut) -> Summed {
  let light = blurred(in.pos.xy, in.step);
  let p = vec2<i32>(in.pos.xy) * texel_of(in.step);
  return Summed(light, light * level_weight(p, f32(in.step >> 1u) + 1.0));
}

// How near the plane through `p` a pixel `q` lies, the blur after `HALF_FROM`
// blurs' measure.
struct Plane { p: vec2<i32>, depth: f32, slope: vec2<f32>, off: f32 }
fn plane_at(p: vec2<i32>) -> Plane {
  let depth = depth_at(p);
  let px = pixel_metres(depth);
  let slope = vec2<f32>(slope_at(p, vec2<i32>(1, 0), depth, px), slope_at(p, vec2<i32>(0, 1), depth, px));
  let apart = f32(1u << HALF_FROM) * px;
  return Plane(p, depth, slope, 1.0 / (2.0 * apart * apart));
}
fn near_plane(on: Plane, q: vec2<i32>) -> f32 {
  let from_plane = depth_at(q) - on.depth - dot(on.slope, vec2<f32>(q - on.p));
  return exp(-from_plane * from_plane * on.off);
}

// The light at half size: of each four, what lies on the first one's surface.
@fragment
fn fs_half(in: VsOut) -> @location(0) vec4<f32> {
  let p = vec2<i32>(in.pos.xy) * 2;
  let first = textureLoad(light_tex, p, 0);
  if (first.a <= 0.0) { discard; }
  let on = plane_at(p);
  var sum = first;
  var whole = 1.0;
  for (var i = 1; i < 4; i++) {
    let q = p + vec2<i32>(i & 1, i >> 1u);
    let light = textureLoad(light_tex, q, 0);
    let w = select(near_plane(on, q), 0.0, light.a <= 0.0);
    sum += w * light;
    whole += w;
  }
  return sum / whole;
}

// The half-size part of the sum at every pixel, from the texels round it that
// lie on its surface. Where none does (a hair of skin that the half size
// misses), the last full-size blur stands for the wider ones.
@fragment
fn fs_up(in: VsOut) -> @location(0) vec4<f32> {
  let p = vec2<i32>(in.pos.xy);
  let here = textureLoad(light_tex, p, 0);
  if (here.a <= 0.0) { discard; }
  let on = plane_at(p);
  // (A half-size texel's light is centred on its four pixels.)
  let at = in.pos.xy * 0.5 - 0.5;
  let base = vec2<i32>(floor(at));
  let f = at - floor(at);
  let last = vec2<i32>(textureDimensions(half_light_tex)) - 1;
  var sum = vec4<f32>(0.0);
  var cover = 0.0;
  for (var i = 0; i < 4; i++) {
    let step = vec2<i32>(i & 1, i >> 1u);
    let q = clamp(base + step, vec2<i32>(0), last);
    let share = select(1.0 - f, f, step == vec2<i32>(1));
    let w = share.x * share.y * near_plane(on, q * 2);
    sum += w * textureLoad(half_sum_tex, q, 0);
    cover += w * textureLoad(half_light_tex, q, 0).a;
  }
  if (cover > 1e-3) { return sum / cover * here.a; }
  var left = vec4<f32>(1.0);
  for (var level = 0u; level <= HALF_FROM; level++) { left -= level_weight(p, f32(level)); }
  return here * max(left, vec4<f32>(0.0));
}
