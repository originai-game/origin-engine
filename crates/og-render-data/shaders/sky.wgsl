// Sky pass: the environment's sky cubemap drawn as the background. A
// fullscreen triangle at the far plane (depth 1, LessEqual, no depth write)
// after the opaque batches, so it only shades pixels no geometry covered.
// Prepended by frame.wgsl, the physical sky and the clouds' files
// (clouds_*.wgsl, media/sky.rs), which the sky draws over itself; the sky
// cube is the sky pass's own group (it would cost every lit pipeline a
// texture slot in the frame group).
@group(1) @binding(0) var sky_map: texture_cube<f32>;
// The background's look (SkyParams in scene/environment.rs).
struct SkyParams {
  look: vec4<f32>,  // x: 1 when an environment map is drawn from map_cube, y: with a map the blurriness's prefiltered level of its cube, without one the blurriness itself (0: sharp), z: the map's scale, w: the blended map's weight
  turn: vec4<f32>,  // xy: (cos, sin) of the map's turn about +y
  authored: vec4<f32>, // xy: box-mip blur biases, zw: authored flags, for map and blend
  lut: vec4<f32>, // x: baked altitude (km), y: the frame tick it holds (the main view's; a cube face of the frame reads it too)
};
@group(1) @binding(3) var<uniform> sky_params: SkyParams;
// An environment map behind the scene, drawn from its own cube at its full
// size (the sky cube is SKY_SIZE, which would cap a large map), and the map
// it blends towards; the sky cube again without a map.
@group(1) @binding(4) var map_cube: texture_cube<f32>;
@group(1) @binding(5) var blend_cube: texture_cube<f32>;
// The aurora's curtains, deposition table and strip (aurora/map.rs): a
// 1×1 placeholder until a frame has an aurora.
@group(1) @binding(6) var aurora_map: texture_2d<f32>;
// Hillaire 2020 192x108 Sky-View LUT (media/sky_lut.rs), read with ibl_sampler.
@group(1) @binding(10) var sky_view_lut: texture_2d<f32>;
struct SkyOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) ndc: vec2<f32>,
};
fn sky_triangle(i: u32) -> SkyOut {
  var o: SkyOut;
  o.ndc = fullscreen_clip(i).xy;
  o.pos = vec4<f32>(o.ndc, 0.0, 1.0);
  return o;
}
@vertex
fn vs_sky(@builtin(vertex_index) i: u32) -> SkyOut {
  return sky_triangle(i);
}
@fragment
fn fs_sky(in: SkyOut) -> @location(0) vec4<f32> {
  // A colour background (Camera.background), as it is everywhere: no fog over it.
  if (sky_params.look.x < 0.0) { return sky_stored(sky_params.turn.rgb); }
  if (frame.light_color.w > 0.5) { return debug_unsupported(in.pos.xy); }
  // The view ray through the pixel: from its near point (perspective and orthographic).
  let near = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
  let eye = near.xyz / near.w;
  let dir = pixel_ray(in.ndc);
  let held = sky_held(sky_background(eye, dir) * (1.0 - frame.view_up.w), dir, sky_media(dir, SKY_FOG_DISTANCE, CLEAR_AIR));
  return vec4<f32>(held.rgb, sky_stored_alpha(held.a));
}
// A background's colour behind the fog as the HDR target holds it, and its
// tone-mapped share (a): that share in the frame's exposure (frame.wgsl
// `exposed`), the rest (an authored LDR sky's) as given. The fog over it is
// the scene's light, exposed and tone mapped as over the land and the sea; the
// volume's near part, blended over this later, keeps the alpha it finds.
// `m`: the fog along `dir` (`sky_media`).
fn sky_held(color: vec3<f32>, dir: vec3<f32>, m: MediaPath) -> vec4<f32> {
  let tone = sky_tone_fraction();
  let own = mix(color, exposed(color), tone) * m.through;
  return vec4<f32>(own + exposed(m.light), 1.0 - (1.0 - tone) * dot(m.through, vec3<f32>(1.0 / 3.0)) * sky_volume_through(dir));
}
// The HDR target's alpha already carries the tone-mapped share for camera
// plates and untonemapped sprites. An authored LDR sky uses that same path.
fn sky_tone_fraction() -> f32 {
  return select(1.0, sky_params.turn.z, sky_params.look.x > 0.5);
}
// The background along a view ray (through the grounded dome when there
// is one, frame.wgsl dome_lookup). HDR uses its GGX blur level. Authored
// LDR colours use ordinary minification and a blur bias on their own box
// mips. Each blended map has its own size and range.
fn sky_background(eye: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
  if (sky_params.look.x < 0.0) { return sky_params.turn.rgb; }
  let d = dome_lookup(eye, dir);
  if (sky_params.look.x > 0.5) {
    let c = sky_params.turn.x;
    let s = sky_params.turn.y;
    let m = vec3<f32>(c * d.x - s * d.z, d.y, s * d.x + c * d.z);
    var col: vec3<f32>;
    if (sky_params.authored.z > 0.5) {
      col = textureSampleBias(map_cube, ibl_sampler, m, sky_params.authored.x).rgb;
    } else {
      col = textureSampleLevel(map_cube, ibl_sampler, m, sky_params.look.y).rgb;
    }
    if (sky_params.look.w > 0.0) {
      var other: vec3<f32>;
      if (sky_params.authored.w > 0.5) {
        other = textureSampleBias(blend_cube, ibl_sampler, m, sky_params.authored.y).rgb;
      } else {
        other = textureSampleLevel(blend_cube, ibl_sampler, m, sky_params.look.y).rgb;
      }
      col = mix(col, other, sky_params.look.w);
    }
    return col * sky_params.look.z;
  }
  // The procedural sky blurred: the environment's layer of the reflection
  // atlas at the blurriness's roughness (reflect.wgsl).
  if (sky_params.look.y > 0.0) {
    return atlas_read(d, 0u, prefilter_lod(sky_params.look.y));
  }
  return textureSampleLevel(sky_map, ibl_sampler, d, 0.0).rgb;
}
// Hillaire 2020 §5.3 1-tap Sky-View LUT lookup matching sky_lut.wgsl's
// continuous non-linear horizon-focused mapping, including its filter footprint.
fn sky_view_lut_sample(d: vec3<f32>, h0: f32) -> vec3<f32> {
  let dims = vec2<f32>(textureDimensions(sky_view_lut));
  let phi = atan2(d.z, d.x);
  let u = ((phi / (2.0 * PI) + 0.5) * (dims.x - 1.0) + 0.5) / dims.x;
  let bottom = frame.sky_scatter[3].x;
  let horizon = -atan2(sqrt(h0 * (2.0 * bottom + h0)), bottom);
  let beta = asin(clamp(d.y, -1.0, 1.0));
  let extent = select(-0.5 * PI - horizon, 0.5 * PI - horizon, beta >= horizon);
  let adj = sign(beta - horizon) * sqrt(clamp((beta - horizon) / extent, 0.0, 1.0));
  let y = (adj * 0.5 + 0.5) * (dims.y - 1.0);
  let v = (y + 0.5) / dims.y;
  // Its radiance in the sky's stored scale, the scale's inverse square root in the alpha (sky_lut.wgsl).
  let t = textureSampleLevel(sky_view_lut, ibl_sampler, vec2<f32>(u, v), 0.0);
  return t.rgb * (t.a * t.a);
}
// How much of the sky's light reaches the air under a cloud layer the viewer is under (cloud_under: the gaps, and
// what a slab of the layer lets through), smoothly transitioning to 1 as the viewer rises above the cloud base.
fn sky_air_light() -> f32 {
  if (!clouds_on()) { return 1.0; }
  return mix(cloud_under(), 1.0, cloud_above_factor());
}
// The share of the light the air scatters along unit `d` that it scatters under the cloud layer: a ray over the
// horizon runs (base - eye) / sin(elevation) under it, of a clear day's horizontal in-scatter, which the air gathers
// over some 50 km (its extinction near the ground: Rayleigh's green and a clear day's aerosols, about 0.02 per km);
// a ray under the horizon runs under it to the ground. Low rays are lit as the air under the cover is, the zenith's
// as the open air over it, with no step at the horizon between the sky and the ground beyond the land.
fn sky_air_under(d: vec3<f32>) -> f32 {
  let rise = max(cloud_low_base() - cloud_viewer(), 0.0);
  return 1.0 - exp(-rise / (max(d.y, 1e-4) * 50000.0));
}
// The sun's or the moon's light that the clouds spread onto the ground under them (irradiance over pi): what falls on
// their tops times the share of cloud_under that comes through cloud and not through its gaps. (Lit by the clear sky's
// light alone, the ground a deck's capture saw was the blue of the sky over it, a twelfth as bright: a metal ball in the
// rain mirrored a dark blue land.)
fn cloud_diffused() -> vec3<f32> {
  var gaps = 1.0;
  for (var l = 0u; l < 2u; l++) {
    if (cloud_layer_on(l)) { gaps *= 1.0 - cloud_row(l, 0u).x; }
  }
  let share = max(sky_air_light() - mix(gaps, 1.0, cloud_above_factor()), 0.0);
  let key = cloud_key();
  let base = cloud_low_base();
  let sun = cloud_sun(vec3<f32>(0.0, cloud_radius() + base, 0.0), base, key.dir, key.light, true);
  return sun * (max(key.dir.y, 0.0) / PI * share);
}
// The light on the physical sky's ground (sky_scatter.wgsl physical_sky_lit `ground`) where unit `d` meets it `t` km
// out, as the world's own ground takes it, times what the land there does to its albedo (`sky_land`): the drawn sky's
// light from overhead, clouds and all (sky_sh.wgsl, the image-based light's harmonics; in the sky's units before its
// brightness), and the sun's share: under clouds as the cover dims it (CLOUD_ON.z, Clouds::light) and as the clouds over
// that point let it through where they cast shadows: their beam and what their depth diffuses onto it,
// 1 / (1 + CLOUD_DIFFUSION τ) as a cloud's base takes the light from over it (a heap's shadow keeps a fifth of the
// sun, in the sun's hue), their mean (cloud_under) past some tens of kilometres, where the field's period would
// repeat them. The sun's share is over the air's (sky_air_light), by which the sun and the moon passed in are dimmed.
// (With the sun alone, the land below the horizon was a flat wall of one colour, lit as no ground under a sky is.)
fn sky_ground_light(air: f32, d: vec3<f32>, t: f32) -> vec4<f32> {
  let up = vec3<f32>(0.0, 1.0, 0.0);
  var sky: vec3<f32>;
  // The atlas being replaced is not an input to its own illumination.
  // At capture time use the current sky over the cloud deck and its
  // transmittance, and the sun the clouds spread; the main view then has
  // the new, measured harmonics.
  if (frame.drawn.y == 2u) {
    sky = frame.clouds[CLOUD_CLEAR].rgb * air + cloud_diffused();
  } else {
    sky = sky_irradiance(up);
  }
  let land = sky_land(d, t);
  if (!clouds_on()) { return vec4<f32>(sky, 1.0) * land; }
  var shade = 1.0;
  if (frame.clouds[CLOUD_SHADOW].z > 0.0) {
    let strength = frame.clouds[CLOUD_SHADOW].w;
    let mean = 1.0 - strength * (1.0 - cloud_under());
    let m = cloud_sphere_h(cloud_viewer(), d, -cloud_sea(), cloud_radius()).x;
    let p = vec3<f32>(frame.view_pos.x + d.x * m, -cloud_sea() - frame.origin.y, frame.view_pos.z + d.z * m);
    let beam = 1.0 - (1.0 - cloud_shadow(p)) / max(strength, 1e-4);
    let lit = 1.0 - strength * (1.0 - 1.0 / (1.0 + CLOUD_DIFFUSION * -log(max(beam, 1e-6))));
    shade = mix(lit, mean, smoothstep(30000.0, 90000.0, m));
  }
  return vec4<f32>(sky, frame.clouds[CLOUD_ON].z * shade / max(air, 1e-4)) * land;
}
// The light the sky's ground sends along unit `d` (under the horizon) to an eye `h0` km up, through the air between:
// its albedo (sky_scatter row 4, `sky_land`'s patches) of the sun's and the moon's light through the air to it, the
// cover's share of them (`sky_ground_light`), and of the sky's light over it, times what the air lets through to the
// eye, which is the ratio of the two points' transmittances to space back along the ray (sky_scatter.wgsl's closed
// form, as the sun's light through the air is taken). Physical_sky_lit's ground term, per pixel without its march.
fn sky_ground(air: f32, d: vec3<f32>, h0: f32, sun: vec3<f32>, light: vec3<f32>, moon: vec3<f32>, moon_light: vec3<f32>) -> vec3<f32> {
  let bottom = scatter_row(3).x;
  let t = scatter_sphere(h0, d, bottom).x;
  let p = vec3<f32>(0.0, bottom + max(h0, 0.001), 0.0) + d * t;
  let up = p / length(p);
  let through = scatter_sun_lines(bottom, dot(up, -d))
    / max(scatter_sun_lines(bottom + max(h0, 0.001), -d.y), vec3<f32>(1e-6));
  let ground = sky_ground_light(air, d, t);
  let mu = dot(up, sun);
  var lit = scatter_sun_transmittance(bottom, mu) * max(mu, 0.0) * light;
  let mu_moon = dot(up, moon);
  lit += scatter_sun_transmittance(bottom, mu_moon) * max(mu_moon, 0.0) * moon_light;
  return min(through, vec3<f32>(1.0)) * scatter_row(4).rgb * (lit * air * (ground.w * scatter_row(3).w / PI) + ground.rgb);
}
// What the land the sky's ground stands for does to its albedo where unit `d` meets it `t` km out: patches of field,
// wood and bare ground some kilometres across (three octaves of gradient noise, 8, 2 and 0.5 km), each faded to its
// mean where a pixel spans it (about a milliradian of view, stretched along the ground by the grazing angle), so the far
// land is the ground albedo's mean and nothing shimmers. 1 on average.
fn sky_land(d: vec3<f32>, t: f32) -> f32 {
  let p = (frame.view_pos.xz + frame.origin.xz) * 0.001 + d.xz * t;
  let foot = t * 0.0015 / max(-d.y, 0.02);
  var v = 0.0;
  var wave = 8.0;
  var amp = 0.35;
  for (var i = 0u; i < 3u; i++) {
    v += amp * grad_noise2(p / wave, 17u + i) * (1.0 - smoothstep(0.25, 1.0, foot / wave));
    wave *= 0.25;
    amp *= 0.8;
  }
  return max(1.0 + v, 0.2);
}
// The look drawn by the physical sky (sky_scatter.wgsl): the scattered
// sunlight and moonlight, the disc reddened by the air it crosses, the
// night's floor, then the stars and the moon as sky_look draws them.
// `pixel_angle` is computed in uniform control flow by the fragment entry point
// so this helper takes no screen derivatives and may be skipped under opaque clouds.
// Over the horizon the clouds' shafts through the air under them (aerial.wgsl
// `air_shafts`) are added at `pixel`, the fragment's position.
// The radiance of the brightest star's pixel: a first-magnitude star's 2·10⁻⁶ lx over a milliradian's pixel,
// some 2 cd/m² (28 571 cd/m² a unit).
const STAR_RADIANCE: f32 = 7.0e-5;
fn sky_physical_look(d: vec3<f32>, pixel: vec2<f32>, pixel_angle: f32) -> vec3<f32> {
  let sun = safe_normalize(frame.sky_sun_dir.xyz, vec3<f32>(0.0, 1.0, 0.0));
  let h0 = sky_viewer_km();
  let up = clamp(d.y, -1.0, 1.0);
  let light = frame.sky_sun.rgb;
  let moon_light = sky_moon_light();
  let moon_dir = safe_normalize(frame.sky_moon.xyz, sun);
  // The view LUT holds the air's light along every direction, the ground left out; under the horizon that air is lit
  // as the world's own air under the clouds is (sky_air_light) and the ground beyond it is lit per pixel
  // (`sky_ground`), as the world's ground is: a lookup and a few reads, no march. The LUT holds the frame's sky: the
  // main view's tick, or a cube face of the frame (the live sky's capture, a probe). Without it the air is marched.
  let bottom = frame.sky_scatter[3].x;
  let below = asin(up) < -atan2(sqrt(h0 * (2.0 * bottom + h0)), bottom);
  let lut_on = sky_params.lut.x >= 0.0 && (frame.time.y == sky_params.lut.y || frame.drawn.z == 1u)
    && abs(h0 - sky_params.lut.x) < 0.05 && textureDimensions(sky_view_lut).x > 1u;
  let open_air = mix(1.0, sky_air_light(), sky_air_under(d));
  var raw_sky: vec3<f32>;
  if (below) {
    let air = sky_air_light();
    var inscatter: vec3<f32>;
    if (lut_on) {
      inscatter = sky_view_lut_sample(d, h0);
    } else {
      inscatter = physical_sky_lit(d, sun, light, moon_dir, moon_light, vec4<f32>(0.0), h0, 24u);
    }
    raw_sky = inscatter * air + sky_ground(air, d, h0, sun, light, moon_dir, moon_light);
  } else {
    var inscatter: vec3<f32>;
    if (lut_on) {
      inscatter = sky_view_lut_sample(d, h0);
    } else {
      inscatter = physical_sky_lit(d, sun, light, moon_dir, moon_light, vec4<f32>(0.0), h0, 24u);
    }
    raw_sky = max(inscatter * open_air + air_shafts(d, pixel, sky_air_light()), vec3<f32>(0.0));
  }
  let sky = sky_rolloff(raw_sky + frame.sky_scatter[5].rgb, 0.6, 0.8);
  // Composite the solar radiance after atmospheric scattering, as in
  // Hillaire 2020 / UE SkyAtmosphere (third_party/hillaire-sky.LICENSE.txt).
  // sun_intensity is radiance in the engine's scene-linear units, not a
  // display value. Keep its HDR energy for bloom and the output tonemapper;
  // atmospheric extinction, not a hue-normalized brightness cap, reddens it.
  let through = physical_sun(d, h0);
  let cos_d = dot(d, sun);
  // Filter the limb over one pixel's angular footprint, independently of
  // the authored radius. The aureole is scattering plus bloom, not a
  // radius-relative feather. Ray derivatives stay well behaved at centre.
  let angle = atan2(length(cross(d, sun)), cos_d);
  let radius = frame.sky_sun.w;
  // A disc narrower than a pixel (the real sun's, 0.27°, on a capture
  // face's texels or in a wide view) is drawn a pixel wide with its light
  // spread over it: its light, and the glow bloom draws from it, stay.
  let drawn = max(radius, pixel_angle);
  var disc = 0.0;
  if (radius > 0.0) {
    disc = clamp((drawn - angle) / pixel_angle + 0.5, 0.0, 1.0) * (radius / drawn) * (radius / drawn);
  }
  // How far from the centre to the physical limb, 0 to 1.
  let edge = clamp(angle / drawn, 0.0, 1.0);
  let limb = 0.75 + 0.25 * sqrt(max(1.0 - edge * edge, 0.0));
  var color = sky + light * through * frame.sky_bodies.x * limb * disc;
  let moon = moon_at(d, up, 0.0);
  if (frame.sky_bodies.w > 0.0 && up > 0.0) {
    let g = d * 220.0;
    let cell = floor(g);
    let h = lattice3(vec3<i32>(cell), 0u);
    let f = fract(g) - 0.5;
    let bright = smoothstep(0.985, 1.0, h);
    let star = bright * smoothstep(0.32, 0.0, length(f));
    // A star shows by its contrast with the sky round it: its radiance is
    // fixed and the eye's threshold rises with the background (Blackwell
    // 1946, "Contrast thresholds of the human eye"). Under a moonless sky
    // all of them show, under a full moon's only the brighter, fewer still
    // near the moon, none by day and none in the early twilight: a star shows
    // once its pixel is some 20 times the sky round it, all of it at 200 (the
    // brightest in the nautical twilight, all of them on a moonless night).
    // `bright` is the star's magnitude.
    let seen = smoothstep(20.0, 200.0, STAR_RADIANCE * bright / max(luma(sky), 1e-12));
    color += vec3<f32>(star * frame.sky_bodies.w * seen * STAR_RADIANCE) * smoothstep(0.0, 0.15, up) * (1.0 - moon.a) * star_veil();
  }
  return color + moon.rgb;
}
// Procedural sky + aurora behind clouds: takes no screen derivatives or
// implicit-level texture samples, so it can safely be skipped under opaque clouds.
fn sky_procedural_behind(dir: vec3<f32>, pixel: vec2<f32>, pixel_angle: f32, fog: MediaPath) -> vec3<f32> {
  let sky = aurora_over(sky_physical_look(dir, pixel, pixel_angle), dir, pixel_angle);
  // Fog.sky applies to the distant background alone; clouds integrate
  // their own view fog at each scattering sample, never a second time here.
  return transmitted(sky * (1.0 - frame.view_up.w), fog);
}
// Authored / cubemap sky behind clouds, as `sky_held` (may use textureSampleBias: call only in uniform control flow).
fn sky_background_behind(dir: vec3<f32>, fog: MediaPath) -> vec4<f32> {
  return sky_held(sky_background(frame.view_pos.xyz, dir) * (1.0 - frame.view_up.w), dir, fog);
}
// The sky's radiance as the HDR target holds it (frame.wgsl `exposed`,
// which bounds it too: no half-float infinity before bloom; the tone
// curves own the display peak mapping).
fn sky_stored(color: vec3<f32>) -> vec4<f32> {
  return vec4<f32>(exposed(max(color, vec3<f32>(0.0))), sky_stored_alpha(1.0));
}
// The alpha of a sky pixel whose tone-mapped share is `tone`: that share
// in a camera's frame (post.wgsl `tonemapped`); in a cube face (the live
// sky's capture, a probe) the inverse square root of the scale the face
// holds its radiance in (frame.exposure.y the scale's inverse: the sky's
// stored scale in the live sky's, sky_capture.rs; 1 in a probe's), which
// the capture's filter keeps and its readers multiply by twice (ibl.wgsl,
// reflect.wgsl `atlas_read`).
fn sky_stored_alpha(tone: f32) -> f32 {
  return select(tone, sqrt(frame.exposure.y), frame.drawn.z == 1u);
}
// The same cloud layer over an HDR, authored LDR or colour background
// (`sky_held`). Clear authored pixels retain their untonemapped share;
// cloud scattering uses the HDR share, like the scene's other light.
fn sky_clouds_stored(clouds: vec4<f32>, background: vec4<f32>) -> vec4<f32> {
  return vec4<f32>(sky_stored(clouds.rgb).rgb + clouds.a * background.rgb, sky_stored_alpha(mix(1.0, background.a, clouds.a)));
}
fn sky_pixel(in: SkyOut) -> vec2<f32> {
  // Cube faces can share a target. Keep jitter and light shafts in face
  // coordinates regardless of the viewport's offset within that target.
  let face_pixel = (in.ndc * vec2<f32>(1.0, -1.0) + 1.0) / abs(dpdxFine(in.ndc.x));
  return select(in.pos.xy, face_pixel, frame.drawn.z == 1u);
}
// Keep the march out of the clear entry's call graph entirely.
fn sky_look(dir: vec3<f32>, pixel: vec2<f32>, clouds: vec4<f32>, fog: MediaPath) -> vec4<f32> {
  let pixel_angle = max(max(length(dpdxFine(dir)), length(dpdyFine(dir))), 1e-7);
  if (frame.sky_sun_dir.w < 0.5) { return sky_clouds_stored(clouds, sky_background_behind(dir, fog)); }
  var bg = vec3<f32>(0.0);
  if (clouds.a > 1e-4) { bg = sky_procedural_behind(dir, pixel, pixel_angle, fog); }
  return sky_stored(cloud_layer_over(clouds, bg));
}
@fragment
fn fs_sky_clear(in: SkyOut) -> @location(0) vec4<f32> {
  if (frame.light_color.w > 0.5) { return debug_unsupported(in.pos.xy); }
  let dir = pixel_ray(in.ndc);
  return sky_look(dir, sky_pixel(in), vec4<f32>(0.0, 0.0, 0.0, 1.0), sky_media(dir, SKY_FOG_DISTANCE, CLEAR_AIR));
}
@fragment
fn fs_sky_look(in: SkyOut) -> @location(0) vec4<f32> {
  if (frame.light_color.w > 0.5) { return debug_unsupported(in.pos.xy); }
  let dir = pixel_ray(in.ndc);
  let pixel = sky_pixel(in);
  let fog = sky_media(dir, SKY_FOG_DISTANCE, CLEAR_AIR);
  return sky_look(dir, pixel, clouds_over(dir, pixel, in.ndc, false, 1e9, fog).layer, fog);
}
@fragment
fn fs_sky_look_low(in: SkyOut) -> @location(0) vec4<f32> {
  if (frame.light_color.w > 0.5) { return debug_unsupported(in.pos.xy); }
  let dir = pixel_ray(in.ndc);
  return sky_look(dir, in.pos.xy, clouds_low_layer(dir, in.ndc), sky_media(dir, SKY_FOG_DISTANCE, CLEAR_AIR));
}
