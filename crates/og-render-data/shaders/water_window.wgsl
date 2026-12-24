// The surface seen from under it (water_surface.wgsl `fs`, the eye below the water).
//
// A ray leaving the water bends away from the surface's normal (Snell, 1.333), so the whole sky, horizon to horizon,
// is seen inside a cone 97 degrees wide overhead: Snell's window. Inside it the surface passes what Fresnel leaves
// at the angle the ray takes in the air; outside it the surface mirrors the water under it, the body's own light.

// The sun's disc through the surface, in the sun's light on a surface facing it: bright enough to bloom, as the sky
// pass draws it, without the disc's true radiance (tens of thousands of times the sky's), which no frame holds.
const SUN_THROUGH: f32 = 6.0;

// The light along `out`, a direction in the air over the water at `p`: the environment (the sky as drawn, its
// clouds included), and the sun where `out` meets it (`sun`: how much of it reaches the surface), spread by the
// slopes a pixel does not draw (`unseen`, their variance): a refracted ray turns a third as far as the facet it
// leaves by, and the glow dims as it widens.
fn sky_over(out: vec3<f32>, p: vec3<f32>, sun: f32, unseen: f32) -> vec3<f32> {
  let l = normalize(frame.light_dir.xyz);
  let sky = reflected_light(off_sun(out, 0.0), p, 0.0) * water.body.look.z;
  if (l.y <= 0.0) { return sky; }
  let c = dot(out, l);
  let disc = smoothstep(0.99926, 0.99985, c);
  let width = 0.0003 + 0.11 * unseen;
  let glow = 0.0003 / width * exp(-max(1.0 - c, 0.0) / width);
  return sky + frame.light_color.rgb * ((disc + glow) * sun * SUN_THROUGH);
}

// The surface from below: `light` what it passes of the sky and mirrors of the water, and how much of the pixel is
// what stands `behind` it, over the water.
struct WaterWindow {
  light: vec3<f32>,
  behind: f32,
};

// The surface from below at `world`, its normal `n` (up out of the water) and the unit vector to the eye `v`. Where
// something stands behind it along the view the window shows that; where the sky is open (`open`) it shows the sky
// along the ray as the surface bends it. `body` is the water's own light along the mirrored ray (what the surface
// mirrors outside the window). The slopes a pixel does not draw (`unseen`) soften the window's rim: some of its facets
// pass the ray and some mirror it.
fn water_window(
  world: vec3<f32>, n: vec3<f32>, v: vec3<f32>, open: bool, sun: f32, unseen: f32, body: vec3<f32>,
) -> WaterWindow {
  let nf = select(n, -n, dot(n, v) < 0.0);
  let ci = dot(nf, v);
  // The sine of the angle in the air, squared: 1 at the critical angle (about 49 degrees from the normal).
  let st2 = WATER_IOR * WATER_IOR * (1.0 - ci * ci);
  let rim = 1.75 * sqrt(unseen);
  let passed = 1.0 - smoothstep(1.0 - 2.0 * rim, 1.0 + 2.0 * rim, st2);
  let ct = sqrt(clamp(1.0 - st2 + 2.0 * rim, 0.0, 1.0));
  let window = (1.0 - WATER_F0) * (1.0 - pow(1.0 - ct, 5.0)) * select(step(st2, 1.0), passed, rim > 0.0);
  if (!open) { return WaterWindow(body, window); }
  if (window <= 0.0) { return WaterWindow(body, 0.0); }
  var out = refract(-v, nf, WATER_IOR);
  if (st2 >= 1.0) { out = normalize(nf * ci - v); }
  // (A facet tilted from the level looks under the horizon, where the reflection maps hold the ground.)
  out = normalize(vec3<f32>(out.x, max(out.y, 0.02), out.z));
  return WaterWindow(mix(body, sky_over(out, world, sun, unseen), window), 0.0);
}
