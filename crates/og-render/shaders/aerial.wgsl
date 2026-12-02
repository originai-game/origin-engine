// The air between the eye and what it sees under the physical sky (aerial perspective, Hillaire 2020 §5.5): the
// same air the sky pass draws (sky_scatter.wgsl `air_path`: its scattering, its sun and moon, its night, its
// brightness), so a far hill fades towards the sky's horizon behind it and the two meet without a seam. Part of the
// frame group's text (FRAME_WGSL), after frame.wgsl; media.wgsl applies it with the fog (`apply_fog`), and the main
// camera's opaque surfaces take it from the volume aerial_volume.wgsl fills (aerial.rs).
//
// frame.aerial: x 0 no air (no physical sky, a diagnostic view), 1 every surface takes the air itself, 2 the main
// camera's opaque surfaces take it (and the fog) from the volume's pass, blended surfaces themselves; y the most
// samples a surface's own march takes (RenderQuality::air_step_scale). An orthographic view and the underwater view
// see no air.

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
  return frame.sky_moon_look.rgb * frame.sky_sun_dir.w;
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
  let hue = pow(c / m, vec3<f32>(1.0 + chroma * w * over));
  return mix(c, hue * rolled, w);
}

// The air along unit `d` from the eye for `t` metres (at most AIR_RANGE), in `steps` samples: rgb the light it
// scatters towards the eye, as the sky pass draws the sky's (the sun's and the sky's scattering by the sun's colour,
// the moon's, the night's floor, the brightness, rolled off as the sky is), a what it lets through of what lies
// behind (weighted by luminance: one share for every channel, so it blends). Under the clouds the air is lit as the
// sky under them is (the share of the sky's light the cover lets under it, Clouds::light), its full light again as
// the eye rises over them. A probe face takes it at the background's scale, as it takes the sky.
fn air_along(d: vec3<f32>, t: f32, steps: u32) -> vec4<f32> {
  let sun = normalize(frame.sky_sun_dir.xyz);
  let moon_light = sky_moon_light();
  let moon = select(sun, normalize(frame.sky_moon.xyz), frame.sky_moon.w > 0.0);
  let a = air_path(d, sun, moon, moon_light, sky_viewer_km(), min(t, AIR_RANGE) * 0.001, steps);
  var under = 1.0;
  if (clouds_on()) { under = mix(frame.clouds[CLOUD_ON].w, 1.0, cloud_above_factor()); }
  let night = scatter_row(5u).rgb * (vec3<f32>(1.0) - a.through);
  let light = ((a.sun + a.sky) * frame.sky_glow.yzw + a.moon) * under + night;
  let scattered = sky_rolloff(light * frame.sky_horizon.w, 0.6, 0.8) * (1.0 - frame.view_up.w);
  return vec4<f32>(scattered, luma(a.through));
}

// The air between the eye and the point `p` (frame coordinates), marched here: (light, share let through); none
// (0, 0, 0, 1) where the view sees no air.
fn air_to(p: vec3<f32>) -> vec4<f32> {
  if (!air_on()) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
  let to = p - frame.view_pos.xyz;
  let t = length(to);
  if (t < 1e-3) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
  return air_along(to / t, t, air_steps(t, frame.aerial.y));
}

// The physical sky's radiance along unit `d` as the sky pass draws it (sky.wgsl `sky_physical_look`) without the sun's
// disc, the moon, the stars and the clouds: the air's light from the eye to the top of the air or the sky's ground,
// marched in `steps` samples (the sky pass reads its Sky-View LUT, which a frame-group module does not bind), under
// the clouds' cover as `air_along` lights it, rolled off as the sky is. What a mirror (a calm water's) shows of the
// clear sky. Zero without the physical sky.
fn sky_radiance(d: vec3<f32>, steps: u32) -> vec3<f32> {
  if (!scatter_on()) { return vec3<f32>(0.0); }
  let sun = normalize(frame.sky_sun_dir.xyz);
  let moon_light = sky_moon_light();
  let moon = select(sun, normalize(frame.sky_moon.xyz), frame.sky_moon.w > 0.0);
  var under = 1.0;
  if (clouds_on()) { under = mix(frame.clouds[CLOUD_ON].w, 1.0, cloud_above_factor()); }
  let raw = physical_sky_lit(d, sun, frame.sky_glow.yzw * under, moon, moon_light * under, vec4<f32>(0.0, 0.0, 0.0, 1.0), sky_viewer_km(), steps);
  return sky_rolloff((raw + scatter_row(5u).rgb) * frame.sky_horizon.w, 0.6, 0.8) * (1.0 - frame.view_up.w);
}
