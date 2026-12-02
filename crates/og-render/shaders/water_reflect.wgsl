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
  let l = normalize(frame.light_dir.xyz);
  let outer = select(0.99929, frame.sky_sun.x, frame.sky_zenith.w > 0.5 && frame.sky_sun.z > 0.0);
  let rough = 1.0 - sqrt(1.0 - clamp(mip / max(frame.params.y, 1.0), 0.0, 1.0));
  let edge = min(acos(clamp(outer, -1.0, 1.0)) + radians(0.7) + 2.0 * rough * rough, 1.0);
  let c = dot(r, l);
  if (c <= cos(edge)) { return r; }
  let side = r - l * c;
  let len = length(side);
  let t = select(orthonormal_basis(l)[0], side / len, len > 1e-5);
  return l * cos(edge) + t * sin(edge);
}

// The environment along `r` from `p` for a surface of `rough`, as bright as the sky is drawn (the reflection maps
// times the environment's intensity, without the twilight's adaptation, which lifts surfaces' light but not the sky
// they mirror: body.look.z), relit and occluded as every surface's reflection.
fn water_environment(r: vec3<f32>, p: vec3<f32>, rough: f32, at: ShadeAt, gi: GiSample) -> vec3<f32> {
  let mip = prefilter_lod(rough);
  let rr = off_sun(r, mip);
  let drawn = frame.params.x * water.body.look.z;
  return surface_reflected(reflected_light(rr, p, mip) * drawn, at, rr, rough, gi);
}

// The scene mirrored in this surface by the planar reflection pass (its frame flipped left to right), read where the
// waves move the mirrored point: the facet's tilt from the level (`tilt`, its slopes) times the reflected point's
// distance, over the view's distance, in the screen.
fn water_planar(uv: vec2<f32>, tilt: vec2<f32>, dist: f32) -> vec3<f32> {
  let shift = tilt * (12.0 / max(dist, 1.0)) * vec2<f32>(1.0, -1.0);
  let puv = clamp(vec2<f32>(1.0 - uv.x, uv.y) + vec2<f32>(-shift.x, shift.y), vec2<f32>(0.0), vec2<f32>(1.0));
  return textureSampleLevel(reflection_tex, water_clamp, puv, 0.0).rgb;
}

// The light reflected along `r` (after the visible facets' tilt) where the slopes along the view spread by `sigma`:
// above the horizon the environment (with the screen's reflections where traced); a ray under it meets the back of
// a wave nearby, whose light is the water's own (`deep`, what the body sends up with no floor under it) and the sky
// it mirrors in turn at the steeper angle of that face (Fresnel at the ray's incidence on a facet turned to it,
// about its depression plus the slopes' spread). The two are mixed over the share of the lobe under the horizon.
fn water_reflected(
  r: vec3<f32>, p: vec3<f32>, rough: f32, sigma: f32, deep: vec3<f32>, at: ShadeAt, gi: GiSample, frag: vec2<f32>,
) -> vec3<f32> {
  let w = 2.0 * sigma + 0.02;
  let above = normalize(vec3<f32>(r.x, max(r.y, 0.0), r.z) + vec3<f32>(0.0, 1e-4, 0.0));
  var sky = water_environment(above, p, rough, at, gi);
  if (water.body.look.y > 0.5) { sky = ssr_reflected(sky, p, frag); }
  if (r.y >= w) { return sky; }
  let up = normalize(vec3<f32>(r.x, abs(r.y), r.z));
  let back = water_fresnel(clamp(-r.y + 2.0 * sigma, 0.05, 1.0), 0.0);
  let under = (1.0 - back) * deep + back * water_environment(up, p, rough, at, gi);
  return mix(under, sky, smoothstep(-w, w, r.y));
}
