// The sky's moon disc, the clear sky's light and the far cloud deck the
// clouds and the water read, and the stars' veil under a deck: what the
// sky pass (sky.wgsl) and the lit passes share of the sky. Part of the frame group's text (shader_source.rs FRAME_WGSL),
// after frame.wgsl, whose `frame` uniform it reads.

// A darker patch of the moon (a mare) at `c` of radius `r` on the disc.
fn moon_mare(q: vec2<f32>, c: vec2<f32>, r: f32) -> f32 {
  return 1.0 - smoothstep(0.2 * r, r, length(q - c));
}

// The moon in direction `d`: rgb the light it adds, a its coverage (it
// hides the stars behind it). A disc lit by its phase from the right
// (waxing) or the left (waning), darker maria, a faint earthshine on the
// dark side and, with `halo` 1, a halo (the physical sky scatters its
// own, sky_scatter.wgsl `physical_sky_lit`); set below the horizon.
fn moon_at(d: vec3<f32>, up: f32, halo_on: f32) -> vec4<f32> {
  let radius = frame.sky_moon.w;
  if (radius <= 0.0) { return vec4<f32>(0.0); }
  let m = normalize(frame.sky_moon.xyz);
  let cos_m = dot(d, m);
  if (cos_m <= 0.0) { return vec4<f32>(0.0); }
  var right = cross(m, vec3<f32>(0.0, 1.0, 0.0));
  if (dot(right, right) < 1e-6) { right = vec3<f32>(1.0, 0.0, 0.0); }
  right = normalize(right);
  let top = cross(right, m);
  // On the disc: -1..1 across its radius.
  let q = vec2<f32>(dot(d, right), dot(d, top)) / sin(radius);
  let r = length(q);
  let above = smoothstep(-0.004, 0.004, up);
  let coverage = (1.0 - smoothstep(0.92, 1.0, r)) * above;
  let theta = frame.sky_moon_look.w * 2.0 * PI;
  let lit_fraction = 0.5 - 0.5 * cos(theta);
  // The halo: a few radii of scattered moonlight, as bright as the moon is
  // full, gone with the moon below the horizon.
  let halo = exp(-max(r - 1.0, 0.0) * 1.5) * 0.012 * lit_fraction * above * smoothstep(-0.02, 0.02, m.y) * halo_on;
  if (coverage <= 0.0) { return vec4<f32>(frame.sky_moon_look.rgb * halo, 0.0); }
  // The sphere facing the viewer, lit from (sin theta, 0, -cos theta).
  let n = vec3<f32>(q, sqrt(max(1.0 - dot(q, q), 0.0)));
  let l = vec3<f32>(sin(theta), 0.0, -cos(theta));
  let lit = smoothstep(-0.05, 0.05, dot(n, l)) * (0.72 + 0.28 * n.z);
  let maria = min(0.3 * moon_mare(q, vec2<f32>(-0.32, 0.28), 0.42)
    + 0.24 * moon_mare(q, vec2<f32>(0.2, 0.14), 0.32)
    + 0.26 * moon_mare(q, vec2<f32>(0.02, -0.4), 0.34)
    + 0.18 * moon_mare(q, vec2<f32>(-0.5, -0.12), 0.22)
    + 0.16 * moon_mare(q, vec2<f32>(0.4, 0.5), 0.2), 0.42);
  let light = frame.sky_moon_look.rgb * (lit * (1.0 - maria) + 0.012);
  return vec4<f32>(light * coverage + frame.sky_moon_look.rgb * halo, coverage);
}

// Clear-sky irradiance over pi on a surface facing unit `n`. A map uses its harmonics. A procedural sky uses the
// CPU's clear-sky samples (atmosphere.rs), never its live capture, which contains the clouds themselves (lit by
// their own capture they converged several times too dark): overhead, or blended from the horizontal samples
// towards the sun's bearing, away from it and across it.
fn clear_sky_light(n: vec3<f32>) -> vec3<f32> {
  // A map's light is its rotated, blended harmonics (sky_sh.wgsl). Unlike
  // the live procedural capture it contains no clouds to feed back.
  // Undo the cover's dimming of ambient, just as the march undims the sun.
  if (frame.sky_sun_dir.w < 0.5) {
    return sky_irradiance(n) * frame.params.x / max(frame.clouds[CLOUD_ON].w, 1e-4);
  }
  let s = normalize(vec3<f32>(frame.sky_sun_dir.x, 0.0, frame.sky_sun_dir.z) + vec3<f32>(0.0, 0.0, 1e-5));
  let h = normalize(vec3<f32>(n.x, 0.0, n.z) + vec3<f32>(1e-5, 0.0, 0.0));
  let w = dot(h, s);
  let side = mix(frame.clouds[CLOUD_CLEAR + 3u].rgb, select(frame.clouds[CLOUD_CLEAR + 2u].rgb, frame.clouds[CLOUD_CLEAR + 1u].rgb, w > 0.0), abs(w));
  return mix(side, frame.clouds[CLOUD_CLEAR].rgb, clamp(n.y, 0.0, 1.0));
}

// The low sky's light towards unit horizontal `n`: the sky over the
// horizon there alone. Half of what falls on an upright face
// (clear_sky_light) comes from under the horizon, and what falls on a face
// turned down is all from there, so twice the upright's less the
// downward's is the sky's own. What is under the horizon is no sky: a
// map's lower half is the horizon drawn down or a photograph's foreground
// (with it, an afternoon map's pink ground lit every base pink, as bright
// as the sky over it), and a procedural sky's is its ground, which the
// clouds take their light from apart (sky.wgsl cloud_ground; with it, a
// sunset's dark land halved the glow along the horizon that lights the
// bases). The downward light: a map's from its cube, a procedural sky's
// from the w of the three horizontal rows (atmosphere.rs).
fn low_sky_light(n: vec3<f32>) -> vec3<f32> {
  let side = clear_sky_light(n);
  var under = vec3<f32>(frame.clouds[CLOUD_CLEAR + 1u].w, frame.clouds[CLOUD_CLEAR + 2u].w, frame.clouds[CLOUD_CLEAR + 3u].w);
  if (frame.sky_sun_dir.w < 0.5) { under = clear_sky_light(vec3<f32>(0.0, -1.0, 0.0)); }
  return max(2.0 * side - under, 0.25 * side);
}

// An overcast deck's base seen far off along `d`, as the sky's march lights a base (sky.wgsl clouds_over): its grey
// ambient from the clear sky's low light (clear_sky_light) and a little of the sun through it. a: how much of the sky
// the deck closes (none under a broken sky), the weight the distant sky, what lies under the horizon and a mirror of
// the sky take it by.
fn cloud_deck(d: vec3<f32>) -> vec4<f32> {
  if (!cloud_layer_active()) { return vec4<f32>(0.0); }
  let low = cloud_row(cloud_lowest(), 0u);
  // The uniform far-base strip belongs below a deck and fades smoothly out as
  // the viewer rises into and above the cloud layer.
  let below_w = 1.0 - cloud_above_factor();
  if (below_w <= 0.0) { return vec4<f32>(0.0); }
  var to_light = normalize(frame.light_dir.xyz);
  var key_light = frame.light_color.rgb / max(frame.clouds[CLOUD_ON].z, 9.1e-4);
  if (frame.sky_sun_dir.w > 0.5) {
    let sun = normalize(frame.sky_sun_dir.xyz);
    let sun_above = frame.sky_scatter[3].w * frame.sky_sun.rgb * smoothstep(-0.04, 0.22, sun.y);
    var moon_above = vec3<f32>(0.0);
    if (frame.sky_moon.w > 0.0) {
      let moon = normalize(frame.sky_moon.xyz);
      moon_above = frame.sky_scatter[3].w * sky_moon_light() * smoothstep(-0.04, 0.22, moon.y);
      if (dot(moon_above, LUMA) > dot(sun_above, LUMA)) {
        to_light = moon;
        key_light = moon_above;
      } else {
        to_light = sun;
        key_light = sun_above;
      }
    } else {
      to_light = sun;
      key_light = sun_above;
    }
  }
  let sun_side = low_sky_light(normalize(vec3<f32>(to_light.x, 0.0, to_light.z) + vec3<f32>(0.0, 1e-3, 0.0)));
  let view_side = low_sky_light(normalize(vec3<f32>(d.x, 0.0, d.z) + vec3<f32>(0.0, 1e-3, 0.0)));
  let lit = (mix(view_side, sun_side, 0.5) * 0.24 + key_light * 0.018) * frame.clouds[CLOUD_LOOK].rgb * 2.0;
  let grey = mix(lit, vec3<f32>(dot(lit, LUMA)), 0.35 * smoothstep(0.65, 1.0, low.x));
  return vec4<f32>(grey, smoothstep(0.6, 0.95, low.x) * below_w);
}

// How much of the stars a cloud deck leaves (clouds.rs): none through an overcast
// from below, all of them under a broken sky or once the viewer climbs above
// the cloud top.
fn star_veil() -> f32 {
  if (!cloud_layer_active()) { return 1.0; }
  let cover_veil = 1.0 - smoothstep(0.5, 0.9, cloud_cover());
  return mix(cover_veil, 1.0, cloud_over_top_factor(cloud_viewer()));
}
