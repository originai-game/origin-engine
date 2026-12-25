// Light that spreads under a surface before it leaves (physical.rs
// `subsurface`): skin, wax, marble, jade, milk. The camera's own opaque
// surfaces leave their diffuse light on an image, which is blurred
// (`Diffused`, diffusion.wgsl). Where there is none (a blended surface, a
// frame without a depth prepass, one too far off) the light's falloff across
// the surface is blurred instead, by the surface's own curvature
// (pre-integrated subsurface scattering: Penner and Borshukov, GPU Pro 2,
// 2011), in closed form where the paper bakes a table: the lit pipelines
// have no texture slot for one.
//
// The profile is Christensen and Burley's normalised diffusion (2015): of
// the light that enters at a point, a quarter leaves within a lobe of
// scale d and three quarters within one of 3 d, d the scatter distance of
// a colour channel. Each lobe is taken as a Gaussian of the same second
// moment. On a surface that curves with radius 1 / curvature, a Gaussian of
// that width blurs the clamped cosine over the sphere, which scales its
// band l (Ramamoorthi and Hanrahan, 2001) by exp(-l (l + 1) t), t half the
// squared width in radians.

// The clamped cosine max(x, 0) blurred over the sphere by a Gaussian of
// variance 2 t. t 0: max(x, 0);
// a large t: the sphere's mean, 1/4. Its mean over x is 1/4 at every t:
// the light is moved, never made or lost.
fn scattered_cosine(x: f32, t: f32) -> f32 {
  let a = exp(-2.0 * t);
  // Narrow profiles need many bands at the terminator. Instead convolve
  // the ramp with a compact kernel 3(1-z²)/4 on [-1,1], scaled to width
  // w. This keeps its slope continuous even as a light crosses x = 0.
  // The linear band decays by a; the kernel adds w²/20 to the mean
  // before scaling by a, so w² = 5(1-a)/a while w <= 1.
  var narrow = 0.0;
  if (t < 0.09) {
    let w = sqrt(max(5.0 * (1.0 - a) / a, 0.0));
    let u = max(1.0 - abs(x) / max(w, 1e-6), 0.0);
    narrow = a * (max(x, 0.0) + w * u * u * u * (4.0 - u) / 16.0);
    if (t <= 0.07) { return narrow; }
  }

  // Switch before w exceeds one, once the omitted eighth band has
  // decayed below 1% and the six-band truncation no longer goes negative.
  let x2 = x * x;
  let p2 = 1.5 * x2 - 0.5;
  let p4 = 4.375 * x2 * x2 - 3.75 * x2 + 0.375;
  let p6 = (((231.0 * x2 - 315.0) * x2 + 105.0) * x2 - 5.0) / 16.0;
  let bands = vec3<f32>(0.3125 * p2, -0.09375 * p4, 0.05078125 * p6);
  let broad = 0.25 + 0.5 * x * a + dot(bands, exp(-t * vec3<f32>(6.0, 20.0, 42.0)));
  return mix(narrow, broad, smoothstep(0.07, 0.09, t));
}

// A light's falloff on a surface of `curvature` (1 / m) whose light
// scatters `radius` (m, per channel) under it, in place of max(x, 0):
// `x` the cosine between the normal and the light.
fn subsurface_cosine(x: f32, curvature: f32, radius: vec3<f32>) -> vec3<f32> {
  let width = radius * curvature;
  let t = 0.5 * width * width;
  let near = vec3<f32>(scattered_cosine(x, t.r), scattered_cosine(x, t.g), scattered_cosine(x, t.b));
  let far = vec3<f32>(scattered_cosine(x, 9.0 * t.r), scattered_cosine(x, 9.0 * t.g), scattered_cosine(x, 9.0 * t.b));
  return 0.25 * near + 0.75 * far;
}

// How much of the light that enters one side of a sheet `thickness` (m)
// thick leaves the other: the profile's share past that distance.
fn subsurface_through(thickness: f32, radius: vec3<f32>) -> vec3<f32> {
  let d = max(radius, vec3<f32>(1e-6));
  let transmitted = 0.25 * exp(-thickness / d) + 0.75 * exp(-thickness / (3.0 * d));
  return select(vec3<f32>(0.0), transmitted, radius > vec3<f32>(0.0));
}

// How much of the light arriving behind a surface its far side faces (the
// light that comes through it). A wrap offset would also transmit light
// from the front, already accounted for by the blurred cosine above.
fn subsurface_back(n: vec3<f32>, l: vec3<f32>) -> f32 {
  return clamp(-dot(n, l), 0.0, 1.0);
}

// Drawn for diffusion.wgsl to spread the light over the screen: the lit
// fragment leaves the light under the surface unblurred, on a target of its own.
override OG_DIFFUSED: bool = false;

// What such a fragment writes. Each is zero where no such surface is, so a
// pixel's samples average to their share of it (its alpha).
struct Diffused {
  @location(0) color: vec4<f32>,   // what does not spread
  @location(1) light: vec4<f32>,   // what does, over the surface's colour
  @location(2) albedo: vec4<f32>,  // that colour's square root
  @location(3) reach: vec4<f32>,   // the scatter distance per channel (m)
}

var<private> diffused: Diffused;

// The colour the light leaves through is put back after the blur, which so
// keeps the freckles in it. It divides as its target rounds it (ten bits).
fn diffused_of(light: vec3<f32>, albedo: vec3<f32>, scatter: vec3<f32>) -> Diffused {
  let kept = max(round(sqrt(clamp(albedo, vec3<f32>(0.0), vec3<f32>(1.0))) * 1023.0), vec3<f32>(8.0)) / 1023.0;
  var o: Diffused;
  o.light = vec4<f32>(max(light, vec3<f32>(0.0)) / (kept * kept), 1.0);
  o.albedo = vec4<f32>(kept, 1.0);
  o.reach = vec4<f32>(scatter, 1.0);
  return o;
}
