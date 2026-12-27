// Unexposed in-scattering and spectral transmittance, from the eye outward.
struct MediaPath { light: vec3<f32>, through: vec3<f32> };
const CLEAR_AIR = vec4<f32>(0.0, 0.0, 0.0, 1.0);

// Integrated paths stored at quadratic slice ends. Before the first end,
// interpolate from a clear path at the eye; past the last, use its path.
fn volume_path(grid: texture_3d<f32>, samp: sampler, uv: vec2<f32>, depth: f32, reach: f32, slices: f32) -> vec4<f32> {
  let f = sqrt(clamp(depth / reach, 0.0, 1.0));
  let z = clamp(f - 0.5 / slices, 0.5 / slices, 1.0 - 0.5 / slices);
  let path = textureSampleLevel(grid, samp, vec3<f32>(uv, z), 0.0);
  return mix(CLEAR_AIR, path, clamp(depth * slices * slices / reach, 0.0, 1.0));
}

struct FogRay { origin: vec3<f32>, dir: vec3<f32>, d: f32 };
fn fog_ray(p: vec3<f32>) -> FogRay {
  var origin = frame.view_pos.xyz;
  if (frame.view_pos.w > 0.5) { origin = p - frame.view_forward.xyz * dot(p - origin, frame.view_forward.xyz); }
  let to = p - origin;
  let d = length(to);
  return FogRay(origin, select(frame.view_forward.xyz, to / max(d, 1e-6), d > 1e-6), d);
}

fn media_light_dir() -> vec3<f32> {
  return safe_normalize(frame.light_dir.xyz, vec3<f32>(0.0));
}

fn hg_phase(cos_t: f32, g: f32) -> f32 {
  let g2 = g * g;
  return (1.0 - g2) / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * cos_t, 1e-4), 1.5));
}

fn draine_phase(cos_t: f32, g: f32, a: f32) -> f32 {
  let g2 = g * g;
  return (1.0 - g2) * (1.0 + a * cos_t * cos_t)
    / (4.0 * PI * pow(max(1.0 + g2 - 2.0 * g * cos_t, 1e-5), 1.5) * (1.0 + a * (1.0 + 2.0 * g2) / 3.0));
}

fn media_sun(p: vec3<f32>, dir: vec3<f32>, visibility: f32) -> vec3<f32> {
  return sun_radiance_at(p) * visibility * hg_phase(dot(dir, media_light_dir()), frame.fog_sun.x);
}

// The shared light grid is independent of the eye. Fog additionally sees
// the directional bands convolved with Henyey-Greenstein (1, g, g²)
// instead of the cosine kernel used for surfaces (1, 2/3, 1/4).
struct MediaAmbient { mean: vec3f, fog: vec3f };

fn media_ambient(p: vec3f, dir: vec3f) -> MediaAmbient {
  let g = frame.fog_sun.x;
  let mean = sky_mean() * frame.params.x;
  let phase = 1.5 * g;
  let sky = max(mean + frame.params.x * (phase * sky_linear(dir) + 4.0 * g * g * sky_quadratic(dir)), vec3f(0.0));
  if (!OG_GI || probe_data.v[GI_HEADER_AT].x < 0.5) { return MediaAmbient(mean, sky); }
  let s = gi_gather(p, vec3<f32>(0.0), vec3<f32>(0.0), true);
  let even = max(vec3f(s.r.w, s.g.w, s.b.w), vec3f(0.0));
  let band = vec3f(dot(s.r.xyz, dir), dot(s.g.xyz, dir), dot(s.b.xyz, dir));
  return MediaAmbient(mix(mean, even, s.w), mix(sky, max(even + phase * band, vec3f(0.0)), s.w));
}

// The share of the sun's light scattered once in the water that the water volume draws, as shafts.
fn underwater_shafts() -> f32 {
  return frame.fog_sun.w * smoothstep(0.0, 0.15, media_light_dir().y);
}

// The view in water whose surface lies at `level`, which scatters `b` and takes out `c` per metre (water_light.wgsl),
// less the share `shafts` of what it scatters of the sun's light once over its first `drawn` metres, which the volume
// draws. The near-plane waterline and a submerged eye evaluate the same integral. What is seen through it is dimmed by the water over it too.
fn water_path(ray: FogRay, level: f32, b: vec3<f32>, c: vec3<f32>, shafts: f32, drawn: f32) -> MediaPath {
  let m = water_light(c - b, b);
  let depth = max(level - ray.origin.y, 0.0);
  var d = ray.d;
  if (ray.dir.y > 0.0) { d = min(d, depth / max(ray.dir.y, 1e-20)); }
  var light = water_sky_within(m, depth, ray.dir.y, d) * (sky_irradiance(vec3<f32>(0.0, 1.0, 0.0)) * frame.params.x);
  let l = media_light_dir();
  if (l.y > 0.0) {
    let sun = water_bent(l);
    let r = water_within(m, depth, ray.dir.y, d, sun.y);
    var once = r.once;
    if (shafts > 0.0) { once -= shafts * water_within(m, depth, ray.dir.y, min(d, drawn), sun.y).once; }
    let phase = water_phase_after(m, dot(ray.dir, sun), water_way(m, depth, ray.dir.y, d, sun.y));
    light += (once * phase + r.more) * water_entering(l.y, sun.y) * frame.light_color.rgb;
  }
  return MediaPath(light, exp(-c * d - m.taken * (max(depth - ray.dir.y * d, 0.0) / WATER_SKY_COS)));
}

fn global_depth(y: f32, dy: f32, t: f32) -> f32 {
  return fog_depth(frame.fog_distance, frame.fog_height, y, dy, t);
}

// The main-view volume replaces only this prefix of the analytic fog.
fn volume_end(dir: vec3<f32>) -> f32 {
  return frame.aerial.w / max(dot(dir, frame.view_forward.xyz), 1e-3);
}

// Where on [start, end] a fog of optical depth `tau` there, `before` at
// `start`, scatters the light it sends to the eye: the mean of the light's
// own weight, exp(-tau(t)) dtau, over a slab as dense as the fog is at
// `start`. A thin fog's is its middle; a dense one's, or one the ray rises
// out of, is near, so it stands in the light (the clouds' shadow) of the
// air the eye sees, not of a point far along the ray.
fn scattered_at(ray: FogRay, start: f32, before: f32, tau: f32) -> f32 {
  let near = clamp(select(start, max(start, frame.fog_distance.y), frame.fog_height.z <= 0.0), start, ray.d);
  let rate = global_depth(ray.origin.y, ray.dir.y, near + 1.0) - before;
  let span = min(ray.d - near, tau / max(rate, 1e-9));
  var mean = 0.5 - tau / 12.0;
  if (tau > 0.1) { mean = 1.0 / tau - 1.0 / (exp(tau) - 1.0); }
  return near + span * mean;
}

// Scene fog on [start, ray.d], over the physical air supplied by the caller
// (marched or cached). A sky ray covers only `share` of the background;
// condition the tail on what was transmitted by its prefix, not a second
// independent application of the sky weight. No reciprocal elevation.
fn media_between(ray: FogRay, start: f32, share: f32, air: vec4<f32>) -> MediaPath {
  if (frame.fog_color.w > 1.5) {
    return water_path(ray, frame.fog_height.x, frame.fog_color.rgb, max(frame.fog_sun.rgb, vec3<f32>(1e-5)), underwater_shafts(), volume_end(ray.dir));
  }
  var m = MediaPath(air.rgb, vec3<f32>(air.a));
  if (frame.fog_color.w < 0.5 || ray.d <= start || share <= 0.0) { return m; }
  var before = 0.0;
  if (start > 0.0) { before = global_depth(ray.origin.y, ray.dir.y, start); }
  let tau = max(global_depth(ray.origin.y, ray.dir.y, ray.d) - before, 0.0);
  let passed = exp(-before);
  let hidden = (1.0 - exp(-tau)) * share * passed / max((1.0 - share) + share * passed, 1e-20);
  if (hidden > 0.0) {
    let p = ray.origin + ray.dir * scattered_at(ray, start, before, tau);
    let light = frame.fog_color.rgb * (media_sun(p, ray.dir, cloud_shadow(p)) + media_ambient(p, ray.dir).fog);
    m = MediaPath(mix(m.light, light, hidden), m.through * (1.0 - hidden));
  }
  return m;
}

// What the fog hides of the sky: its own share high up, all of it on the horizon and under it, where a ray runs
// through as much fog as one to the farthest land or sea and must meet that in one tone. A fog of no share leaves
// the sky above the horizon clear; over a cloud sea it keeps its share. A map's lower half shows a ground of its own,
// which clears again below the horizon as its sky does above.
fn sky_share(dir: vec3<f32>) -> f32 {
  let share = frame.fog_height.w;
  if (frame.drawn.z == 1u) { return share; }
  let map = frame.sky_sun_dir.w <= 0.5;
  let rise = select(dir.y, abs(dir.y), map);
  let low = select(0.0, pow(max(share, 1e-6), clamp(rise / 0.25, 0.0, 1.0)), share > 0.0);
  if (map) { return mix(low, share, cloud_above_factor()); }
  let level = max(low, mix(share, 1.0, smoothstep(0.0, 0.05, -dir.y)));
  return mix(level, share, cloud_above_factor());
}
fn sky_media(dir: vec3<f32>, distance: f32, air: vec4<f32>) -> MediaPath {
  return media_between(FogRay(frame.view_pos.xyz, dir, min(distance, SKY_FOG_DISTANCE)), volume_end(dir), sky_share(dir), air);
}
// `far`, a path through clear air (`CLEAR_AIR`), with the air `air` instead: water has none.
fn media_in_air(far: MediaPath, air: vec4<f32>) -> MediaPath {
  if (frame.fog_color.w > 1.5) { return far; }
  return MediaPath(air.rgb * far.through + far.light, air.a * far.through);
}
// What the main view's volume leaves of the sky it is drawn over later (volumetric.wgsl `volume_result`), by the
// analytic fog it stands for.
fn sky_volume_through(dir: vec3<f32>) -> f32 {
  let end = volume_end(dir);
  if (end <= 0.0 || frame.fog_color.w < 0.5 || frame.fog_color.w > 1.5) { return 1.0; }
  return mix(1.0, exp(-global_depth(frame.view_pos.y, dir.y, end)), sky_share(dir));
}
fn transmitted(color: vec3<f32>, m: MediaPath) -> vec3<f32> {
  return color * m.through + m.light;
}
fn apply_fog_as(color: vec3<f32>, p: vec3<f32>, over: bool) -> vec3<f32> {
  if (!over && frame.aerial.x > 1.5) { return exposed(color); }
  let ray = fog_ray(p);
  return exposed(transmitted(color, media_between(ray, select(volume_end(ray.dir), 0.0, over), 1.0, air_to(p))));
}
fn apply_fog(color: vec3<f32>, p: vec3<f32>) -> vec3<f32> { return apply_fog_as(color, p, false); }
// Over a surface the scene is seen through: `color` its own light, `behind` what it passes of a scene that has all its
// air and fog already, `passed` the share it passes, and so of the light the fog before the surface sends.
fn apply_fog_through(color: vec3<f32>, p: vec3<f32>, behind: vec3<f32>, passed: vec3<f32>) -> vec3<f32> {
  let m = media_between(fog_ray(p), 0.0, 1.0, air_to(p));
  return exposed(color * m.through + m.light * (vec3<f32>(1.0) - passed) + behind);
}
fn apply_fog_over(color: vec3<f32>, p: vec3<f32>) -> vec3<f32> { return apply_fog_as(color, p, true); }
