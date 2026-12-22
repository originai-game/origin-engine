// What the water mirrors (water_surface.wgsl `fs`), one order of sources for every body: the scene drawn again
// mirrored in this surface where it has the planar reflection this frame; else the reflection probe holding it or
// the environment (the live sky's capture: the sky and its clouds as the sky pass draws them), blurred by the slopes
// the pixel leaves out, with the screen-space reflections traced for it over them (ssr.rs: the water is a surface of
// the prepass). A ray the waves send below the horizon meets the back of another wave: that wave's own light.

// `r` moved out of the sun's disc in the environment to its edge (the sky just beside it): the water's highlight is
// its own (water_glitter.wgsl), so the disc mirrored by the environment would count the sun twice. The disc is the
// sky look's (its outer edge) or the built-in sky's (1.8°), widened by a texel of the capture's faces and the lobe of
// the level read.
fn off_sun(r: vec3<f32>, mip: f32) -> vec3<f32> {
  // Procedural/live sky captures already suppress the sun disc; only mask
  // baked sun discs in cooked HDRI environment maps.
  if (frame.sky_sun_dir.w > 0.5) { return r; }
  let l = normalize(frame.light_dir.xyz);
  let outer = select(0.99929, cos(1.2 * frame.sky_sun.w), frame.sky_sun_dir.w > 0.5 && frame.sky_sun.w > 0.0);
  let rough = lod_roughness(mip);
  let edge = min(acos(clamp(outer, -1.0, 1.0)) + radians(0.7) + 2.0 * rough * rough, 1.0);
  let c = dot(r, l);
  if (c <= cos(edge)) { return r; }
  let side = r - l * c;
  let len = length(side);
  let t = select(orthonormal_basis(l)[0], side / len, len > 1e-5);
  return l * cos(edge) + t * sin(edge);
}

// The environment along `r` from `p` for a surface of `rough`, as bright as the sky is drawn (the reflection atlas:
// the probes holding `p` and the sky), the sky as far as it is open (`water_open_sky`) and for the rest the field's own
// light along `r`, from its gather `gi` there.
fn water_environment(r: vec3<f32>, p: vec3<f32>, rough: f32, gi: GiSample) -> vec3<f32> {
  let mip = prefilter_lod(rough);
  let o = reflection_at(off_sun(r, mip), p, mip);
  return o.probes + mix(gi_eval(gi, r) * o.left, o.sky, water_open_sky(r, gi));
}

// How much of the sky towards `r` stands open over the water: the field's light that way over the sky's. The field's
// harmonics cannot tell the low sky, which water mirrors most, from the water under it, where nothing they trace
// stands (so not surface_shade.wgsl `surface_reflection`): they are read 45° up at least, and against the share of a
// cosine lobe tilted so that lies over the horizon, which is all an open sea sees. Without it a pool under a cliff
// mirrors the sky behind the rock, a pale line along its far edge.
fn water_open_sky(r: vec3<f32>, gi: GiSample) -> f32 {
  if (gi.w <= 0.0) { return 1.0; }
  let side = safe_normalize2(r.xz, vec2<f32>(1.0, 0.0));
  let up = max(r.y, 0.70711);
  let d = vec3<f32>(side * sqrt(max(1.0 - up * up, 0.0)), up).xzy;
  let sky = 0.5 * (1.0 + up) * dot(sky_irradiance(d), LUMA) * frame.params.x;
  return mix(1.0, saturate(dot(gi_eval(gi, d), LUMA) / max(sky, 1e-20)), gi.w);
}

// The scene mirrored in this surface by the planar reflection pass (its frame flipped left to right), read where the
// waves move the mirrored point: the facet's tilt from the level (`tilt`, its slopes) times the reflected point's
// distance, over the view's distance, in the screen.
fn planar_uv(uv: vec2<f32>, tilt: vec2<f32>, dist: f32) -> vec2<f32> {
  let shift = tilt * (12.0 / max(dist, 1.0));
  // A planar capture cannot see around an obstacle. Bound the excursion
  // smoothly instead of stretching a clamped edge across a steep crest.
  return vec2<f32>(1.0 - uv.x, uv.y) - shift * inverseSqrt(1.0 + 100.0 * dot(shift, shift));
}

// The mirrored target has one level. Integrate the distorted pixel's
// footprint with a rotated four-point pattern instead of a single tap.
fn water_planar(base: vec2f, uv: vec2f, dx: vec2f, dy: vec2f) -> vec3f {
  let a = (3.0 * dx + dy) * 0.125;
  let b = (dx - 3.0 * dy) * 0.125;
  let value = textureSampleLevel(reflection_tex, water_clamp, water_capture_uv(base, uv + a), 0.0)
    + textureSampleLevel(reflection_tex, water_clamp, water_capture_uv(base, uv - a), 0.0)
    + textureSampleLevel(reflection_tex, water_clamp, water_capture_uv(base, uv + b), 0.0)
    + textureSampleLevel(reflection_tex, water_clamp, water_capture_uv(base, uv - b), 0.0);
  return unexposed(value.rgb * 0.25);
}

// The standard normal's density and distribution (Abramowitz and Stegun 7.1.26 for erf, within 1.5e-7).
fn std_normal_pdf(x: f32) -> f32 {
  return 0.39894228 * exp(-0.5 * x * x);
}

fn std_normal_cdf(x: f32) -> f32 {
  let z = abs(x) * 0.70710678;
  let t = 1.0 / (1.0 + 0.3275911 * z);
  let erf = 1.0 - t * (0.254829592 + t * (-0.284496736 + t * (1.421413741 + t * (-1.453152027 + t * 1.061405429))))
    * exp(-z * z);
  return 0.5 + 0.5 * sign(x) * erf;
}

// The share of the facets the eye sees at elevation `a` over the mean surface (sin of it) whose reflection runs
// under the horizon, their slopes along the view Gaussian of deviation `sigma`. A facet tilted by s along the view
// is seen where a + s > 0, in proportion to its projected area a + s, and mirrors the view to elevation a + 2s: under
// the horizon for -a < s < -a/2. So no facet seen at grazing (a → 0) sends its ray down, and a steep view none
// either; the share peaks, at a few per cent, where the view's elevation is about the slopes' spread.
fn under_horizon(a: f32, sigma: f32) -> f32 {
  let sg = max(sigma, 1e-4);
  let lo = -a / sg;
  let hi = -0.5 * a / sg;
  let part = a * (std_normal_cdf(hi) - std_normal_cdf(lo)) + sg * (std_normal_pdf(lo) - std_normal_pdf(hi));
  let all = a * (1.0 - std_normal_cdf(lo)) + sg * std_normal_pdf(lo);
  return clamp(part / max(all, 1e-6), 0.0, 1.0);
}

// The sky the visible facets mirror about `r` for a surface of `rough` whose slopes along the view spread by `sigma`:
// their reflections spread twice as far in elevation as the slopes, but none of the facets the eye sees sends its ray
// under the horizon (those are `under_horizon`'s), so the lobe is read above it in three taps along the elevation
// (the middle one and one either side, a binomial filter), each at most of roughness 0.25. A single read prefiltered
// over the whole lobe would average the ground under the horizon into a grazing view's mirror and darken the far
// water against the sky over it.
fn water_sky(r: vec3<f32>, p: vec3<f32>, rough: f32, sigma: f32, gi: GiSample) -> vec3<f32> {
  let h = safe_normalize2(vec2<f32>(r.x, r.z), vec2<f32>(1.0, 0.0));
  let el = asin(clamp(r.y, -1.0, 1.0));
  let spread = 1.6 * sigma;
  let sharp = min(rough, 0.25);
  var sum = vec3<f32>(0.0);
  for (var k = -1; k <= 1; k++) {
    let e = clamp(el + f32(k) * spread, 0.02, 1.55);
    let d = vec3<f32>(h.x * cos(e), sin(e), h.y * cos(e));
    sum += water_environment(d, p, sharp, gi) * select(0.25, 0.5, k == 0);
  }
  return sum;
}

// The light reflected along `r` (the visible facets' mean reflection) where the slopes along the view spread by
// `sigma`: the environment above the horizon (with the screen's reflections where traced), and for the share of the
// facets that mirror the view under it (`under_horizon`), the back of a wave nearby: its own light (`deep`, what the
// body sends up with no floor under it) and the sky it mirrors in turn at the steeper angle of that face (Fresnel at
// the ray's incidence on a facet turned to it, about its depression plus the slopes' spread).
fn water_reflected(
  r: vec3<f32>, p: vec3<f32>, rough: f32, sigma: f32, deep: vec3<f32>, at: ShadeAt, frag: vec2<f32>,
  gi: GiSample,
) -> vec3<f32> {
  var sky = water_sky(r, p, rough, sigma, gi);
  if (water.body.look.y > 0.5) { sky = ssr_reflected(sky, p, frag); }
  let share = under_horizon(max(dot(at.n, at.v), 0.0), sigma);
  if (share <= 1e-4) { return sky; }
  let up = normalize(vec3<f32>(r.x, abs(r.y), r.z));
  let back = water_fresnel(clamp(-r.y + 2.0 * sigma, 0.05, 1.0), 0.0);
  let under = (1.0 - back) * deep + back * water_environment(up, p, rough, gi);
  return mix(sky, under, share);
}
