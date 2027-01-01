// The air between the eye and what it sees under the physical sky (aerial perspective, Hillaire 2020 §5.5): the
// same air the sky pass draws (sky_scatter.wgsl `scatter_at`: its scattering, its sun and moon, its night, its
// brightness), so a far hill fades towards the sky's horizon behind it and the two meet without a seam. Part of the
// frame group's text (FRAME_WGSL), after frame.wgsl; media.wgsl applies it with the fog (`apply_fog`), and the main
// camera's opaque surfaces take it from the volume aerial_volume.wgsl fills (aerial.rs).
//
// frame.aerial: x 0 no air (no physical sky, a diagnostic view), 1 every surface takes the air itself, 2 the main
// camera's opaque surfaces take it (and the fog) from the volume's pass, blended surfaces themselves; y the most
// samples a surface's own march takes (RenderQuality::air_step_scale); z the samples the sky's shafts take
// (`air_shafts`, RenderQuality::sky; 0: none). An orthographic view and the underwater view see no air.
//
// The sun lights the air as the clouds over it let it through (`air_sun_share`): the air in a cloud's shadow is dark,
// the air in its gaps lit, so the clouds cast shafts through it (Hillaire 2020's shadowed aerial perspective, with
// the clouds' shadow for the shadow map: kilometres of air are what shows them; the few hundred metres the shadow
// cascades cover hold too little air, and their shafts are the volumetric fog's).

// The physical sky's block (sky_scatter.wgsl) in the frame uniform.
fn scatter_row(i: u32) -> vec4<f32> {
  return frame.sky_scatter[i];
}

// How far the air reaches (m): past it, a point takes the air this far along its ray (the volume's depth, aerial.rs
// AIR_RANGE). A flat world's ground runs on to the horizon; the sky behind it holds the air beyond.
const AIR_RANGE: f32 = 128000.0;

// Whether this view sees the air.
fn air_on() -> bool {
  return frame.aerial.x > 0.5 && frame.view_pos.w < 0.5 && frame.fog_color.w < 1.5;
}

// The samples a march of `t` metres takes out of `most`: more the longer it is (by its square root, as the volume's
// slices are spaced), at least two.
fn air_steps(t: f32, most: f32) -> u32 {
  let n = max(most, 2.0);
  return u32(clamp(round(n * sqrt(min(t / AIR_RANGE, 1.0))), 2.0, n));
}

// The viewer's height for the physical sky, in km: the look's altitude plus the camera's height in the world (or the
// mirror plane's in planar reflections).
fn sky_viewer_km() -> f32 {
  return max(frame.sky_scatter[3].z + cloud_viewer() * 0.001, 0.001);
}

// The moon's light above the air that the physical sky scatters (SkyLook::moon_light): zero without a moon.
fn sky_moon_light() -> vec3<f32> {
  if (frame.sky_moon.w <= 0.0) { return vec3<f32>(0.0); }
  return frame.sky_moon_look.rgb * frame.sky_bodies.y;
}

// A strongly coloured highlight rolled off keeping its hue: past `knee` its largest channel approaches twice the knee,
// every channel scaled alike, and the weaker channels pushed down by `chroma` (the tone curve maps each channel alone
// and lifts the weaker ones of a bright colour relative to the strongest, so a sunset aureole of hue (1, 0.53, 0.14)
// read pale yellow; pre-darkened, it reads that hue), all only as far as the colour is saturated (a pale sky is left
// as it is). The sky's light and the air's alike.
fn sky_rolloff(c: vec3<f32>, knee: f32, chroma: f32) -> vec3<f32> {
  let m = max(max(c.r, c.g), c.b);
  if (m <= knee) { return c; }
  let saturation = 1.0 - min(min(c.r, c.g), c.b) / m;
  let w = smoothstep(0.3, 0.7, saturation);
  let rolled = knee + (m - knee) / (1.0 + (m - knee) / knee);
  let over = smoothstep(knee, 3.0 * knee, m);
  let hue = pow(max(c / m, vec3<f32>(0.0)), vec3<f32>(1.0 + chroma * w * over));
  return mix(c, hue * rolled, w);
}

// How far along a view the clouds' shadows shape the air's light (m): past AIR_SHADE_NEAR they fade to the cover's
// mean, which they are by AIR_SHADE_FAR, where the cloud field's period would repeat them (as the sky's ground takes
// their shadows, sky.wgsl `sky_ground_light`).
const AIR_SHADE_NEAR: f32 = 30000.0;
const AIR_SHADE_FAR: f32 = 90000.0;

// The share of the sun's light above the clouds that lights the air at `p` (frame coordinates) `t` metres along the
// view: as the cover dims the scene's sun (CLOUD_ON.z, whole again over the lowest layer's tops: sun_cloud_restore)
// and as the clouds over `p` let its beam through (frame.wgsl `cloud_shadow`), the same light the surfaces there take;
// `mean` (the cover's mean share) past AIR_SHADE_NEAR..AIR_SHADE_FAR. 1 without clouds.
fn air_sun_share(p: vec3<f32>, t: f32, mean: f32) -> f32 {
  if (!clouds_on()) { return 1.0; }
  let near = frame.clouds[CLOUD_ON].z * sun_cloud_restore(p) * cloud_shadow(p);
  return mix(near, mean, smoothstep(AIR_SHADE_NEAR, AIR_SHADE_FAR, t));
}

// The air along unit `d` from the eye for `t` metres (at most AIR_RANGE), in `steps` samples (sky_scatter.wgsl's
// `air_path`, the sun's share of it taken at each: `air_sun_share`): rgb the light it scatters towards the eye, as
// the sky pass draws the sky's (the sun's and the sky's scattering by the sun's colour, the moon's, the night's floor,
// the brightness, rolled off as the sky is), a what it lets through of what lies behind (weighted by luminance: one
// share for every channel, so it blends). Under the clouds the sky's light and the moon's reach the air as the cover
// lets them under (Clouds::light), whole again as the eye rises over them; the sun's as `air_sun_share`. A probe face
// takes it at the background's scale, as it takes the sky.
fn air_along(d: vec3<f32>, t: f32, steps: u32) -> vec4<f32> {
  let sun = safe_normalize(frame.sky_sun_dir.xyz, vec3<f32>(0.0, 1.0, 0.0));
  let moon_light = sky_moon_light();
  let moonlit = max(moon_light.r, max(moon_light.g, moon_light.b)) > 0.0;
  let moon = safe_normalize(frame.sky_moon.xyz, sun);
  var under = 1.0;
  if (clouds_on()) { under = mix(frame.clouds[CLOUD_ON].w, 1.0, cloud_above_factor()); }
  let o = vec3<f32>(0.0, scatter_row(3u).x + sky_viewer_km(), 0.0);
  let phases = scatter_phases(dot(d, sun));
  let moon_phases = scatter_phases(dot(d, moon));
  let dt = min(t, AIR_RANGE) * 0.001 / f32(steps);
  var sun_light = vec3<f32>(0.0);
  var sky_light = vec3<f32>(0.0);
  var moon_scattered = vec3<f32>(0.0);
  var through = vec3<f32>(1.0);
  for (var i = 0u; i < steps; i++) {
    let s = dt * (f32(i) + 0.5);
    let x = scatter_at(o + d * s, sun, phases);
    let seg = exp(-x.ext * dt);
    let k = through * (vec3<f32>(1.0) - seg) / x.ext;
    sun_light += k * x.sun * air_sun_share(frame.view_pos.xyz + d * (s * 1000.0), s * 1000.0, under);
    sky_light += k * x.sky;
    if (moonlit) {
      let y = scatter_at(o + d * s, moon, moon_phases);
      moon_scattered += k * (y.sun + y.sky);
    }
    through *= seg;
  }
  let scale = scatter_row(3u).w;
  let night = scatter_row(5u).rgb * (vec3<f32>(1.0) - through);
  let light = ((sun_light + sky_light * under) * frame.sky_sun.rgb + moon_scattered * moon_light * under) * scale + night;
  let scattered = sky_rolloff(light, 0.6, 0.8) * (1.0 - frame.view_up.w);
  return vec4<f32>(scattered, luma(through));
}

// The shafts the clouds cast through the air under them, seen against the sky along unit `d` (over the horizon) at
// pixel `pixel`: what the sky's light (sky.wgsl `sky_physical_look`, whose air under the clouds is lit by the cover's
// mean share `mean`, sky_air_light) gains where the sun's beam lights that air as the clouds over it let it through
// (`air_sun_share`) rather than by the mean: light in the clouds' gaps, dark in their shadows, fanning out from the
// sun. The sun's single scattering, marched from the eye to the lowest layer's base (AIR_SHADE_FAR at most) in
// frame.aerial.z samples (0: none), spaced quadratically and dithered across the pixels and the frames (common.wgsl
// `ign`, turned as `dither_cut` turns it) for a temporal resolve to average. None in a cube face (a capture, a probe),
// without the clouds' shadow, or with the eye over the clouds.
fn air_shafts(d: vec3<f32>, pixel: vec2<f32>, mean: f32) -> vec3<f32> {
  let steps = u32(frame.aerial.z);
  if (steps == 0u || d.y <= 0.0 || !air_on() || frame.drawn.z == 1u || !cloud_layer_active()
      || frame.clouds[CLOUD_SHADOW].z < 0.5) {
    return vec3<f32>(0.0);
  }
  let rise = cloud_row(cloud_lowest(), 0u).z - cloud_viewer();
  if (rise <= 0.0) { return vec3<f32>(0.0); }
  let reach = min(rise / d.y, AIR_SHADE_FAR);
  let sun = safe_normalize(frame.sky_sun_dir.xyz, vec3<f32>(0.0, 1.0, 0.0));
  let o = vec3<f32>(0.0, scatter_row(3u).x + sky_viewer_km(), 0.0);
  let phases = scatter_phases(dot(d, sun));
  let jitter = ign(floor(pixel) + IGN_FRAME_SHIFT * f32(frame.drawn.w % 64u));
  let n = f32(steps);
  var gained = vec3<f32>(0.0);
  var through = vec3<f32>(1.0);
  for (var i = 0u; i < steps; i++) {
    let a = f32(i) / n;
    let b = f32(i + 1u) / n;
    let u = (f32(i) + jitter) / n;
    let s = u * u * reach;
    let dt = (b * b - a * a) * reach * 0.001;
    let x = scatter_at(o + d * (s * 0.001), sun, phases);
    let seg = exp(-x.ext * dt);
    let k = through * (vec3<f32>(1.0) - seg) / x.ext;
    gained += k * x.sun * (air_sun_share(frame.view_pos.xyz + d * s, s, mean) - mean);
    through *= seg;
  }
  return gained * scatter_row(3u).w * frame.sky_sun.rgb;
}

// The air round the eye that a roof over it shades (m): a building or a cave is less, and past it a view has left either.
const AIR_ROUND: f32 = 128.0;

// How open the sky stands over the eye, by the irradiance field; 1 where it does not reach.
fn air_open() -> f32 {
  if (!OG_GI) { return 1.0; }
  if (probe_data.v[GI_HEADER_AT].x < 0.5) { return 1.0; }
  let s = gi_gather(frame.view_pos.xyz, vec3<f32>(0.0), vec3<f32>(0.0), 0.0, true);
  return mix(1.0, gi_open_sky(s), s.w);
}

// The light the first `near` metres along unit `d` lack for the roof over the eye.
fn air_roofed(d: vec3<f32>, near: f32) -> vec3<f32> {
  let hidden = 1.0 - air_open();
  if (hidden <= 0.0) { return vec3<f32>(0.0); }
  return hidden * air_along(d, near, 2u).rgb;
}

// The air between the eye and the point `p` (frame coordinates), marched here: (light, share let through), as dark
// round an eye under a roof as in the volume; none (0, 0, 0, 1) where the view sees no air.
fn air_to(p: vec3<f32>) -> vec4<f32> {
  if (!air_on()) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
  let to = p - frame.view_pos.xyz;
  let t = length(to);
  if (t < 1e-3) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
  let air = air_along(to / t, t, air_steps(t, frame.aerial.y));
  return vec4<f32>(max(air.rgb - air_roofed(to / t, min(t, AIR_ROUND)), vec3<f32>(0.0)), air.a);
}

// The physical sky's radiance along unit `d` as the sky pass draws it (sky.wgsl `sky_physical_look`) without the sun's
// disc, the moon, the stars and the clouds: the air's light from the eye to the top of the air or the sky's ground,
// marched in `steps` samples (the sky pass reads its Sky-View LUT, which a frame-group module does not bind), under
// the clouds' cover as `air_along` lights it, rolled off as the sky is. What a mirror (a calm water's) shows of the
// clear sky. Zero without the physical sky.
fn sky_radiance(d: vec3<f32>, steps: u32) -> vec3<f32> {
  if (!scatter_on()) { return vec3<f32>(0.0); }
  let sun = safe_normalize(frame.sky_sun_dir.xyz, vec3<f32>(0.0, 1.0, 0.0));
  let moon_light = sky_moon_light();
  let moon = safe_normalize(frame.sky_moon.xyz, sun);
  var under = 1.0;
  if (clouds_on()) { under = mix(frame.clouds[CLOUD_ON].w, 1.0, cloud_above_factor()); }
  let raw = physical_sky_lit(d, sun, frame.sky_sun.rgb * under, moon, moon_light * under, vec4<f32>(0.0, 0.0, 0.0, 1.0), sky_viewer_km(), steps);
  return sky_rolloff(raw + scatter_row(5u).rgb, 0.6, 0.8) * (1.0 - frame.view_up.w);
}
