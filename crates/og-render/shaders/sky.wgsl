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
  lut: vec4<f32>, // x: baked altitude (km), y: frame tick; older captures march their own snapshot
};
@group(1) @binding(3) var<uniform> sky_params: SkyParams;
// An environment map behind the scene, drawn from its own cube at its full
// size (the sky cube is SKY_SIZE, which would cap a large map), and the map
// it blends towards; the sky cube again without a map.
@group(1) @binding(4) var map_cube: texture_cube<f32>;
@group(1) @binding(5) var blend_cube: texture_cube<f32>;
// The aurora's footprint and deposition table (aurora.rs): a 1×1
// placeholder until a frame has an aurora.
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
  if (frame.light_color.w > 0.5) { return debug_unsupported(in.pos.xy); }
  // The view ray through the pixel: from its near point (perspective and orthographic).
  let near = frame.inv_view_proj * vec4<f32>(in.ndc, 1.0, 1.0);
  let eye = near.xyz / near.w;
  let dir = pixel_ray(in.ndc);
  return vec4<f32>(sky_fog(sky_background(eye, dir) * (1.0 - frame.view_up.w), dir), sky_tone_fraction());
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
// The fog over the sky: what the fog hides 5 km out along the view, times
// the fog's sky amount (fog_height.w).
fn sky_fog(color: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
  if (frame.fog_color.w < 0.5) { return color; }
  let f = fog_amount(frame.view_pos.xyz + dir * 5000.0);
  return mix(color, f.rgb, f.a * frame.fog_height.w);
}
// What the procedural sky draws under the horizon (its ground, or an
// overcast's strip: clouds_over) stands for land, which the fog hides
// whatever it leaves of the sky (og.Fog `sky`): over the horizon's first 3°
// the rest of the fog 5 km out that sky_fog and cloud_view_fog left, so it
// takes the whole amount as land drawn as far off does. At the sky's share,
// where the world's own land left the view open the overcast's strip read
// as a flat band under the fogged hills. Not in a cube face (the live sky's
// capture, a probe): its sky under the horizon stands for the ground round
// the point, whose light the surfaces take from below.
fn land_fog(color: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
  let below = smoothstep(0.0, 0.05, -dir.y) * (1.0 - cloud_above_factor());
  // Cube faces (`drawn.z == 1u`) keep ground colour un-fogged for IBL bounce;
  // above clouds the lower sky is the cloud sea with its own aerial perspective.
  if (frame.fog_color.w < 0.5 || frame.drawn.z == 1u || below <= 0.0) { return color; }
  let f = fog_amount(frame.view_pos.xyz + dir * 5000.0);
  // Fogged by f.a s already; the rest t takes it to f.a: (1 - f.a) = (1 - f.a s)(1 - t).
  let shown = f.a * frame.fog_height.w;
  let rest = (f.a - shown) / max(1.0 - shown, 1e-4);
  return mix(color, f.rgb, rest * below);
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
  return textureSampleLevel(sky_view_lut, ibl_sampler, vec2<f32>(u, v), 0.0).rgb;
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
// The light on the physical sky's ground (sky_scatter.wgsl physical_sky_lit `ground`) where unit `d` meets it, as the
// world's own ground takes it under the clouds: the sun as the cover dims it (CLOUD_ON.z, Clouds::light) and as the
// clouds over that point let it through where they cast shadows: their beam and what their depth diffuses onto it,
// 1 / (1 + CLOUD_DIFFUSION τ) as a cloud's base takes the light from over it (a heap's shadow keeps a fifth of the
// sun, in the sun's hue), their mean (cloud_under) past some tens of kilometres, where the field's period would
// repeat them; and the clear sky's light from overhead as much of it as the cover lets under it, as cloud_ground
// lights it. The sun's share is over the air's (sky_air_light), by which the sun and the moon passed in are dimmed.
// Without clouds, the open sun alone. (With the mean shade everywhere, the land under a broken sky seen from over the
// clouds was one flat grey; with the beam alone, a shadow kept the blue sky's light only and drew as a lake.)
fn sky_ground_light(air: f32, d: vec3<f32>) -> vec4<f32> {
  let c = frame.clouds;
  if (!clouds_on()) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
  let under = cloud_under();
  var shade = 1.0;
  if (c[CLOUD_SHADOW].z > 0.0) {
    let strength = c[CLOUD_SHADOW].w;
    let mean = 1.0 - strength * (1.0 - under);
    let t = cloud_sphere_h(cloud_viewer(), d, -cloud_sea(), cloud_radius()).x;
    let p = vec3<f32>(frame.view_pos.x + d.x * t, -cloud_sea() - frame.origin.y, frame.view_pos.z + d.z * t);
    let beam = 1.0 - (1.0 - cloud_shadow(p)) / max(strength, 1e-4);
    let lit = 1.0 - strength * (1.0 - 1.0 / (1.0 + CLOUD_DIFFUSION * -log(max(beam, 1e-6))));
    shade = mix(lit, mean, smoothstep(30000.0, 90000.0, t));
  }
  let sky = clear_sky_light(vec3<f32>(0.0, 1.0, 0.0)) * under / max(frame.sky_horizon.w, 1e-4);
  return vec4<f32>(sky, c[CLOUD_ON].z * shade / max(air, 1e-4));
}
// The look drawn by the physical sky (sky_scatter.wgsl): the scattered
// sunlight and moonlight, the disc reddened by the air it crosses, the
// night's floor, then the stars and the moon as sky_look draws them.
// `pixel_angle` is computed in uniform control flow by the fragment entry point
// so this helper takes no screen derivatives and may be skipped under opaque clouds.
fn sky_physical_look(d: vec3<f32>, pixel_angle: f32) -> vec3<f32> {
  let sun = normalize(frame.sky_sun_dir.xyz);
  let h0 = sky_viewer_km();
  let up = clamp(d.y, -1.0, 1.0);
  let light = frame.sky_glow.yzw;
  let moon_light = sky_moon_light();
  let moon_dir = select(sun, normalize(frame.sky_moon.xyz), frame.sky_moon.w > 0.0);
  // Under the horizon the ray crosses the air under the clouds to the sky's ground, both lit as the world's own air
  // and ground are (sky_air_light, sky_ground_light), so it is marched here: the view LUT bakes the clear sky's,
  // lit by the open sun, which under a closing deck drew a plain beyond the land brighter than the sky over it.
  let bottom = frame.sky_scatter[3].x;
  let below = asin(up) < -atan2(sqrt(h0 * (2.0 * bottom + h0)), bottom);
  let open_air = mix(1.0, sky_air_light(), sky_air_under(d));
  var raw_sky: vec3<f32>;
  if (!below && sky_params.lut.x >= 0.0 && frame.time.y == sky_params.lut.y && abs(h0 - sky_params.lut.x) < 0.05 && textureDimensions(sky_view_lut).x > 1u) {
    raw_sky = sky_view_lut_sample(d, h0) * open_air;
  } else if (!below) {
    raw_sky = physical_sky_lit(d, sun, light, moon_dir, moon_light, vec4<f32>(0.0, 0.0, 0.0, 1.0), h0, 24u) * open_air;
  } else {
    let air = sky_air_light();
    let ground = sky_ground_light(air, d);
    raw_sky = physical_sky_lit(d, sun, light * air, moon_dir, moon_light * air, ground, h0, 24u);
  }
  let sky = sky_rolloff((raw_sky + frame.sky_scatter[5].rgb) * frame.sky_horizon.w, 0.6, 0.8);
  // Composite the solar radiance after atmospheric scattering, as in
  // Hillaire 2020 / UE SkyAtmosphere (third_party/hillaire-sky.md).
  // sun_intensity is radiance in the engine's scene-linear units, not a
  // display value. Keep its HDR energy for bloom and the output tonemapper;
  // atmospheric extinction, not a hue-normalized brightness cap, reddens it.
  let through = physical_sun(d, h0);
  let cos_d = dot(d, sun);
  // Filter the limb over one pixel's angular footprint, independently of
  // the authored radius. The aureole is scattering plus bloom, not a
  // radius-relative feather. Ray derivatives stay well behaved at centre.
  let angle = atan2(length(cross(d, sun)), cos_d);
  // The legacy SkyLook uniforms bracket the authored radius at 0.8/1.2.
  let radius = 0.5 * (acos(clamp(frame.sky_sun.x, -1.0, 1.0)) + acos(clamp(frame.sky_sun.y, -1.0, 1.0)));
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
  var color = sky + light * through * max(frame.sky_sun.z, 0.0) * limb * disc;
  let moon = moon_at(d, up, 0.0);
  if (frame.sky_ground.w > 0.0 && up > 0.0) {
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
    // near the moon, and none by day. `bright` is the star's magnitude.
    let seen = smoothstep(24.0, 96.0, 3.0 * bright / max(luma(sky), 1e-6));
    color += vec3<f32>(star * frame.sky_ground.w * seen * 3.0) * smoothstep(0.0, 0.15, up) * (1.0 - moon.a) * star_veil();
  }
  return color + moon.rgb;
}
// ── the aurora (aurora.rs) ──────────────────────────────────────────
// A port of Lawlor & Genetti, "Interactive Volume Rendering Aurora on the
// GPU" (J. WSCG 19, 2011): emission only, marched through the shell of
// the upper atmosphere, the step read from the footprint's distance field
// (section 3.2), each sample the footprint's flux times the deposition
// table at the sample's height and the flux's characteristic energy
// (section 2.1). Line heights and colours after Whiter et al., Ann.
// Geophys. 41, 2023 (CC BY 4.0). frame.aurora: [0] on (y), the planet's
// radius and the footprint's radius (km); [1] the shell's bottom and top
// (km), the footprint's side and the texture's rows; [2..4] the prompt
// nitrogen bands', the green and the red line's colours, w: the least
// step (km), the largest, the margin per texel.
// The aurora's light along `d` over `background`, dimmed by the air below it.
fn aurora_over(background: vec3<f32>, d: vec3<f32>, pixel: vec2<f32>) -> vec3<f32> {
  let a = frame.aurora;
  if (a[0].y < 0.5) { return background; }
  let radius = a[0].z;
  let reach = a[0].w;
  let viewer = max(cloud_viewer(), 0.0) * 0.001;
  let o = vec3<f32>(0.0, radius + viewer, 0.0);
  // The ground hides it (the eye is always under the shell here).
  if (cloud_sphere_h(viewer, d, 0.0, radius).x > 0.0) { return background; }
  let bottom = cloud_sphere_h(viewer, d, a[1].x, radius);
  let top = cloud_sphere_h(viewer, d, a[1].y, radius);
  if (top.y <= 0.0) { return background; }
  var start = max(bottom.y, 0.0);
  if (viewer > a[1].x) { start = 0.0; }
  let end = min(top.y, start + 3000.0);
  let side = a[1].z;
  let rows = a[1].w;
  let least = a[2].w;
  let most = a[3].w;
  // Interleaved gradient noise offsets the first step per pixel (as the
  // clouds' march does), so TAA resolves the steps into a smooth integral.
  var jitter = ign(pixel + f32(i32(frame.time.y) & 15) * 5.588238);
  if (pixel.x < 0.0) { jitter = 0.5; }
  var t = start + jitter * max(least, start * 0.004);
  var light = vec3<f32>(0.0);
  for (var i = 0; i < 128; i++) {
    if (t >= end) { break; }
    let p = o + d * t;
    let h = cloud_height_at(viewer, d, t, p, radius);
    // The footprint's place: the ground distance from the viewer's foot
    // (azimuthal equidistant), square-root warped.
    let flat = vec2<f32>(p.x, p.z);
    let fl = length(flat);
    let ground = radius * atan2(fl, p.y);
    let q = flat / max(fl, 1e-6) * sqrt(ground / reach);
    // The step: as far as the nearest curtain (less a texel, which the
    // filtering may hide it in), at least a cone's width, at most `most`.
    let cone = max(least, t * 0.004);
    if (max(abs(q.x), abs(q.y)) >= 1.0) {
      t += most;
      continue;
    }
    let uv = vec2<f32>(q.x * 0.5 + 0.5, (q.y * 0.5 + 0.5) * side / rows);
    let f = textureSampleLevel(aurora_map, ibl_sampler, uv, 0.0);
    let texel = a[4].w * sqrt(ground * reach) + 0.1;
    let step = clamp(f.g - texel, cone, most);
    if (f.r + f.a > 0.0) {
      // The table's row by the characteristic energy (0.5 keV, then every
      // 0.67 octave), its column by height; rows interpolate.
      let row = clamp(log2(max(f.b, 0.01) / 0.5) / 0.67, 0.0, 7.0);
      let x = clamp((h - a[1].x) / (a[1].y - a[1].x), 0.0, 1.0);
      let tuv = vec2<f32>((x * (side - 1.0) + 0.5) / side, (side + row + 0.5) / rows);
      let e = textureSampleLevel(aurora_map, ibl_sampler, tuv, 0.0);
      light += (f.r * (e.r * a[2].rgb + e.g * a[3].rgb) + f.a * e.b * a[4].rgb) * step;
    }
    t += step;
  }
  if (max(max(light.r, light.g), light.b) <= 0.0) { return background; }
  return background + light * aurora_air(d, viewer);
}
// The aurora's light on the clouds, as clear_sky_light holds the sky's: k 0 on a surface facing up, 1 on one facing
// the horizon (the mean round it). The footprint pass sums it from the whole display each frame (aurora_footprint.wgsl
// `light`), per line into the texture's last row, so a cloud under a bright display is lit green from above and by
// the red of its tops: a night cloud is the aurora's grey-green, never a black cut-out against it.
fn aurora_cloud_light(k: i32) -> vec3<f32> {
  let a = frame.aurora;
  let row = i32(a[1].w) - 1;
  if (a[0].y < 0.5 || i32(textureDimensions(aurora_map).y) <= row) { return vec3<f32>(0.0); }
  let l = textureLoad(aurora_map, vec2<i32>(k, row), 0).xyz;
  return max(l.x * a[2].rgb + l.y * a[3].rgb + l.z * a[4].rgb, vec3<f32>(0.0));
}
// How much of the aurora's light the lower air lets through along `d`
// from a viewer `viewer` km up: under the physical sky its transmittance
// to space; else the paper's airmass (appendix A) of an exponential
// atmosphere of 8 km scale height, integrated in 12 widening steps, through
// Rayleigh extinction at sea level and a little haze.
fn aurora_air(d: vec3<f32>, viewer: f32) -> vec3<f32> {
  if (scatter_on()) {
    return scatter_sun_transmittance(frame.sky_scatter[3].x + sky_viewer_km(), d.y);
  }
  let radius = frame.aurora[0].z;
  let o = vec3<f32>(0.0, radius + viewer, 0.0);
  var mass = 0.0;
  var t = 0.0;
  var dt = 0.25;
  for (var i = 0; i < 12; i++) {
    let mid_t = t + dt * 0.5;
    let h = cloud_height_at(viewer, d, mid_t, o + d * mid_t, radius);
    mass += exp(-h / 8.0) * dt;
    t += dt;
    dt *= 1.9;
  }
  let extinction = vec3<f32>(5.8, 13.5, 33.1) * 1e-3 + vec3<f32>(4e-3);
  return exp(-extinction * mass);
}
// Procedural sky + aurora behind clouds: takes no screen derivatives or
// implicit-level texture samples, so it can safely be skipped under opaque clouds.
fn sky_procedural_behind(dir: vec3<f32>, pixel: vec2<f32>, pixel_angle: f32) -> vec3<f32> {
  var sky = sky_look(dir);
  if (scatter_on()) { sky = sky_physical_look(dir, pixel_angle); }
  sky = aurora_over(sky, dir, pixel);
  // Fog.sky applies to the distant background alone; clouds integrate
  // their own view fog at each scattering sample, never a second time here.
  return sky_fog(sky * (1.0 - frame.view_up.w), dir);
}
// Authored / cubemap sky behind clouds (may use textureSampleBias: call only in uniform control flow).
fn sky_background_behind(dir: vec3<f32>) -> vec3<f32> {
  return sky_fog(sky_background(frame.view_pos.xyz, dir) * (1.0 - frame.view_up.w), dir);
}
// Storage bound only, not a display rolloff: avoid half-float infinity
// before bloom. The tone curves (SDR or HDR) own the display peak mapping.
fn sky_stored(color: vec3<f32>) -> vec4<f32> {
  return vec4<f32>(clamp(color, vec3<f32>(0.0), vec3<f32>(65504.0)), 1.0);
}
// The same cloud layer over a procedural, HDR, authored LDR or colour
// background. Clear authored pixels retain their untonemapped share;
// cloud scattering uses the HDR share, like the scene's other light.
fn sky_clouds_stored(clouds: vec4<f32>, background: vec3<f32>, dir: vec3<f32>) -> vec4<f32> {
  let color = cloud_layer_over(clouds, background);
  if (frame.sky_zenith.w > 0.5) { return sky_stored(land_fog(color, dir)); }
  var stored = sky_stored(color);
  stored.a = mix(1.0, sky_tone_fraction(), clouds.a);
  return stored;
}
@fragment
fn fs_sky_look(in: SkyOut) -> @location(0) vec4<f32> {
  if (frame.light_color.w > 0.5) { return debug_unsupported(in.pos.xy); }
  let dir = pixel_ray(in.ndc);
  // Derivatives in uniform control flow before any per-pixel branch.
  let pixel_angle = max(max(length(dpdxFine(dir)), length(dpdyFine(dir))), 1e-7);
  let clouds = clouds_over(dir, in.pos.xy, in.ndc, false, 1e9).layer;
  var bg = vec3<f32>(0.0);
  if (frame.sky_zenith.w < 0.5) {
    bg = sky_background_behind(dir);
  } else if (clouds.a > 1e-4) {
    bg = sky_procedural_behind(dir, in.pos.xy, pixel_angle);
  }
  return sky_clouds_stored(clouds, bg, dir);
}
@fragment
fn fs_sky_look_low(in: SkyOut) -> @location(0) vec4<f32> {
  if (frame.light_color.w > 0.5) { return debug_unsupported(in.pos.xy); }
  let dir = pixel_ray(in.ndc);
  // Derivatives in uniform control flow before any per-pixel branch.
  let pixel_angle = max(max(length(dpdxFine(dir)), length(dpdyFine(dir))), 1e-7);
  let clouds = clouds_low_layer(dir, in.ndc);
  var bg = vec3<f32>(0.0);
  if (frame.sky_zenith.w < 0.5) {
    bg = sky_background_behind(dir);
  } else if (clouds.a > 1e-4) {
    bg = sky_procedural_behind(dir, in.pos.xy, pixel_angle);
  }
  return sky_clouds_stored(clouds, bg, dir);
}
