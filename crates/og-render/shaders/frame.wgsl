// Per-frame bindings shared by the passes that draw into the HDR target
// (pbr.wgsl, sky.wgsl, sprite.wgsl): the camera, the directional light and
// its cascades, the shadow maps and the image-based lighting. The renderer
// prepends this file to those shaders; the Rust side is `FrameUniform` in
// frame.rs. The local lights and their clusters (bindings 7 to 9) are
// declared after it in the lit shader only (clusters.rs).

const CASCADES: u32 = 4u;
const LOCAL_SHADOW_LAYERS: u32 = 96u;

// Magenta/black checker: this surface has no implementation of the selected
// diagnostic. Never substitute beauty shading for a missing diagnostic term.
fn debug_unsupported(pixel: vec2<f32>) -> vec4<f32> {
  let cell = vec2<u32>(pixel) / 8u;
  let bright = ((cell.x + cell.y) & 1u) == 0u;
  return vec4<f32>(select(vec3<f32>(0.0), vec3<f32>(1.0, 0.0, 1.0), bright), 1.0);
}

struct LocalLight {
  position_range: vec4<f32>,  // xyz: position, w: range
  color_kind: vec4<f32>,      // rgb: color * intensity, w: 0 point, 1 spot
  direction_slot: vec4<f32>,  // xyz: spot axis (away from the light), w: first shadow layer (-1: none)
  cone: vec4<f32>,            // x: cos outer, y: 1 / (cos inner - cos outer), z: normal offset per metre, w: depth bias
  source: vec4<f32>,          // x: spherical source radius in metres, y: a static light's reach (0: none; static_far.rs); zw unused
};

// How much of a local light's intensity reaches `d2` (the squared distance
// from it), before the inverse square: Karis's window (UE4, 2013), which
// falls smoothly to 0 at its range.
fn range_window(light: LocalLight, d2: f32) -> f32 {
  let range = light.position_range.w;
  let ratio = d2 / (range * range);
  let window = clamp(1.0 - ratio * ratio, 0.0, 1.0);
  return window * window;
}

// Radius zero retains the punctual source's exact falloff, including its
// near-distance floor. Shared by surfaces, participating media and probe GI.
// The share of a static light's diffuse light shaded per pixel at `d2`
// (the squared distance from it; static_far.rs `near`): whole within three
// quarters of its reach (source.y; 0: not static), falling smoothly to
// none at it, where the far field (static_far.wgsl) holds the rest. Its
// highlight stays per pixel (area.wgsl leaves a rect light's out on rough
// surfaces past the reach).
fn static_near(light: LocalLight, d2: f32) -> f32 {
  let reach = light.source.y;
  if (reach <= 0.0) { return 1.0; }
  return 1.0 - smoothstep(0.75 * reach, reach, sqrt(d2));
}

fn local_falloff(light: LocalLight, d2: f32) -> f32 {
  return range_window(light, d2) / (d2 + light.source.x * light.source.x);
}

// How much of a spot light's cone the direction `l` (towards the light)
// lies in: 1 inside the inner cone, falling to 0 at the outer one.
fn spot_cone(light: LocalLight, l: vec3<f32>) -> f32 {
  let t = clamp((dot(-l, light.direction_slot.xyz) - light.cone.x) * light.cone.y, 0.0, 1.0);
  return t * t;
}

struct Frame {
  view_proj: mat4x4<f32>,     // jittered when TAA is on
  inv_view_proj: mat4x4<f32>,
  view_pos: vec4<f32>,        // xyz: camera position, w: 1 orthographic, 0 perspective
  light_dir: vec4<f32>,       // xyz: towards the light, w: cascades in use (0: no shadows)
  light_color: vec4<f32>,     // rgb: radiance, w: debug view (DebugView::lit_code: 1 cascades, 2 AO, 3 albedo, 4 IBL diffuse, 5 IBL specular, 6 direct)
  params: vec4<f32>,          // x: ibl intensity, y: prefiltered mips - 1, z: local lights drawn, w: 1 / cascade map size
  view_forward: vec4<f32>,    // xyz: camera forward, w: 1 / local shadow map size
  cascade_view_proj: array<mat4x4<f32>, CASCADES>,
  // x: normal offset (world), y: depth bias (normalized), z: how far from cascade_anchor it shades, w: where it
  // fades into the next (from the anchor; z: no blending; negative: a fixed shadow box, every receiver compared
  // towards the light)
  cascade_bias: array<vec4<f32>, CASCADES>,
  cascade_anchor: vec4<f32>,  // xyz: the point the cascades are nested round (shadow_fit.rs), the same in every view
  cluster: vec4<f32>,         // x, y: clusters per pixel across and down, z, w: depth slice scale and bias (of log2 depth in perspective); x -1 in a cube face with a light list, y and z its first reference and count (clusters.rs frame_lights)
  local_view_proj: array<mat4x4<f32>, LOCAL_SHADOW_LAYERS>,  // per layer: a spot's view or a cube face (paraboloid layers: unused)
  // The atmosphere (`AtmosphereGpu` in atmosphere.rs).
  fog_color: vec4<f32>,       // rgb: colour, w: 1 when fog is on, 2 under water (`underwater_light`: fog_height is x the surface's height, y the daylight's attenuation per metre; fog_sun.w the shafts' strength)
  fog_distance: vec4<f32>,    // x: density, y: start, z: end, w: max opacity
  fog_height: vec4<f32>,      // x: height, y: falloff, z: height density, w: sky amount
  fog_sun: vec4<f32>,         // rgb: scattering colour, w: power
  sky_zenith: vec4<f32>,      // rgb, w: 1 when the sky pass draws this look
  sky_horizon: vec4<f32>,     // rgb, w: brightness
  sky_ground: vec4<f32>,      // rgb, w: stars
  sky_sun: vec4<f32>,         // x: disc outer cos, y: inner cos, z: disc intensity, w: glow
  sky_glow: vec4<f32>,        // x: glow power, yzw: sun colour
  sky_sun_dir: vec4<f32>,     // xyz: towards the drawn sun
  sky_moon: vec4<f32>,        // xyz: towards the moon, w: its angular radius (0: none)
  sky_moon_look: vec4<f32>,   // rgb: the lit moon's colour, w: phase (0 new, 0.5 full)
  time: vec4<f32>,            // x: seconds, y: tick, z: ticks per second, w: previous drawn seconds
  sky_scatter: array<vec4<f32>, 38>,  // the physical sky (sky_scatter.wgsl; [0].w 0: the gradient)
  clouds: array<vec4<f32>, 47>,  // the clouds (clouds.rs Clouds::gpu; rows CLOUD_* below)
  aurora: array<vec4<f32>, 5>,  // the aurora (aurora.rs Aurora::gpu; [0].y 0: none)
  weather: vec4<f32>,         // weather_surface.wgsl: x wetness, y puddles, z snow cover, w rain ripples
  weather_look: vec4<f32>,    // rgb: snow colour, w: puddle size (m)
  weather_dust: vec4<f32>,    // rgb: dust colour, w: dust cover
  weather_depth: vec4<f32>,   // x: lying snow (m)
  weather_view_proj: mat4x4<f32>,  // the weather occlusion map's view (weather.rs shelter_view)
  weather_shelter: vec4<f32>,  // x: its cascade_map layer + 1 (0: none), y: drip edge (texels), z: map side (texels), w: depth bias
  // Water (`water.rs`): caustics on what lies below the first surface that has them.
  caustics: vec4<f32>,        // x: the surface's height, y: strength (0: none), z: cells per metre, w: fade per metre of depth
  caustics_area: vec4<f32>,   // xy: the surface's min xz, zw: its max xz
  caustics_cells: array<vec4<f32>, 2>,  // [0].xy: the frame's origin in the ripples' tile (cells); a sea: [0] its grid, [1].xy that origin, [1].w 1
  // W1: the shore a sea's surf wets (water.rs caustics; weather_surface.wgsl shore_wetness).
  shore_wet: vec4<f32>,       // x: the sea's rest level, y: how high above it the surf wets (m), z: how wet (0: none)
  shore_area: vec4<f32>,      // its seabed's xz rectangle: xy min, zw max
  shadow: vec4<f32>,          // x: the sun's softness (0: hard), y: 1 when point lights' shadows are paraboloids, z: how much of the sun's shadow the cover scattered away (0: none), w: 1 + the drawn frame of 16 under TAA (0: not temporal)
  // Stylisation (stylise.rs): the retro-3D vertex path and the material style.
  stylise: vec4<f32>,         // xy: the vertex snap grid in cells (0: none), z: affine texturing, w: depth bits (0: full)
  shadow_tint: vec4<f32>,     // rgb: the tint shadowed light moves towards, w: amount (0: off)
  outline_style: vec4<f32>,   // x: outline distance (0: constant), y: shadow darkness, z: toon terrain, w: near-camera outline width cap (multiple of base width)
  style_line: vec4<f32>,      // rgb: the style's outline colour, w: its width in pixels (0: none), for surfaces without a material (the terrain)
  // A reflection probe (probes.rs): set in the frame group bound for a
  // draw inside the probe's box, whose irradiance_map is then the
  // environment's prefiltered cube and prefiltered_map the probe's.
  probe_min: vec4<f32>,       // xyz: the box's min corner, w: 1 with a probe
  probe_max: vec4<f32>,       // xyz: the box's max corner, w: the probe's intensity
  probe_pos: vec4<f32>,       // xyz: the capture point, w: the fade past the box's faces (m; 0: a hard edge)
  // The camera's axes in the world: billboards face the camera of the
  // group they are drawn with (sprite.wgsl face_axes).
  view_right: vec4<f32>,      // xyz: right
  view_up: vec4<f32>,         // xyz: up, w: 1 - the background's scale (a probe face: the environment's intensity; 0 elsewhere)
  material_surface: vec4<f32>,  // the material style's surface: x 0 none, 1 clay, 2 paper, 3 plastic; y strength; z scale (m)
  origin: vec4<f32>,          // xyz: where the zero of the frame's coordinates is in the world (origin.rs)
  // The grounded dome (GroundProjection::gpu): [0] xyz its centre, w its height above the ground (0: none); [1].x its
  // radius, y how dark its ground takes shadows, w its height map's half side (ground_heights.rs; 0: no map).
  env_dome: array<vec4<f32>, 2>,
  foliage_wind: array<array<vec4f, 9>, 2>, // current, previous drawn; FoliageWind
  // The material style's toon model (stylise.rs MaterialStyle): x the band
  // edges' softness in pixels (0: hard steps), y how smooth a toon
  // material's ambient light stays (0 one flat colour, 1 the PBR ambient),
  // z flat normals for generated surfaces, w unused.
  toon: vec4<f32>,
  ssr: vec4<f32>,             // screen-space reflections (ssr.rs): x 1 when ssr_tex holds this camera's, y intensity
  drawn: vec4<u32>,           // x: the renderer's frames drawn before this one (it counts on while the clock is paused), y: 1 when a view tints clustered instances by level (View::lod_debug), z: 1 in a cube face (probes.rs face_uniform), w: the frames drawn since the last capture (common.wgsl dither_cut's turn)
  // The year the seasonal leaves are drawn in: foliage_season.wgsl's
  // LeafYear (foliage.rs LeafCalendar::gpu; zero: every leaf as modelled).
  leaf_year: array<vec4<f32>, 2>,
  // The view ray through a pixel (frame/mod.rs `view_rays`, `pixel_ray` below): its world direction at ndc (x, y) is
  // along [0].xyz * x + [1].xyz * y + [2].xyz.
  view_rays: array<vec4<f32>, 3>,
  // Main camera's integrated 3D volumetric froxel volume: x max distance (0: inactive), y slices, z 1/width, w 1/height.
  vol_froxel: vec4<f32>,
  // Ocean-connected coastal proximity mask (64x64 4-bit texels, water/caustics.rs shore_wet_mask).
  shore_mask: array<vec4<u32>, 128>,
  // The material maps' level of detail (texture_grad_scale below): x the scale on their sampling gradients, y its
  // log2; 1 and 0 but in the main camera's own copy under a temporal upscale (frame_uniform.rs texture_lod).
  texture_lod: vec4<f32>,
  // The physical sky's air between the eye and the scene (aerial.wgsl): x 0 none, 1 every surface takes it itself,
  // 2 the air's volume pass takes it for the opaque surfaces (aerial.rs); y the most samples a surface's own march takes.
  aerial: vec4<f32>,
};

// What the material maps' sampling gradients are scaled by (material_stochastic.wgsl, the terrain's layers): under
// a temporal upscale the scene is drawn smaller than the history it resolves into, and its maps are read at the
// level the output's pixels need, as the jittered history resolves that detail. 1 otherwise; the casters' modules
// define it 1 (shadow_pass.wgsl).
fn texture_grad_scale() -> f32 {
  return frame.texture_lod.x;
}

// texture_grad_scale as a level bias, for the samples that take implicit gradients (the scattered copies' maps).
fn texture_lod_bias() -> f32 {
  return frame.texture_lod.y;
}

// The unit world direction of the view ray through `ndc` (the view's own in orthographic). From the view's rotation
// and projection alone: unprojecting a near and a far point through inv_view_proj rounds both at the camera's
// distance from the frame's zero, and their difference turned the sky by a degree 14 km out.
fn pixel_ray(ndc: vec2<f32>) -> vec3<f32> {
  return normalize(frame.view_rays[0].xyz * ndc.x + frame.view_rays[1].xyz * ndc.y + frame.view_rays[2].xyz);
}

// The unit direction from the surface point `p` towards the eye: towards
// the camera in perspective, against the view's forward in orthographic
// (every ray parallel). One copy for every lit surface.
fn toward_eye(p: vec3<f32>) -> vec3<f32> {
  return select(normalize(frame.view_pos.xyz - p), -frame.view_forward.xyz, frame.view_pos.w > 0.5);
}

@group(0) @binding(0) var<uniform> frame: Frame;

// Whether a material's shader parameters changed in this frame: `stamp` is the drawn frame its uniform's `custom`
// was written in (material.wgsl `MaterialFactors.stamp`), so `previous_shader_params()` (hooks.rs) reads
// `previous_custom` in that frame only and the parameters' motion stops on the next one without another write. The
// casters' modules, which draw no motion, define it false (shadow_pass.wgsl).
fn params_moved(stamp: u32) -> bool {
  return stamp == frame.drawn.x;
}

// Shadow depths stored in R32Float colour targets and read with textureLoad
// (lighting.wgsl's explicit compares). The cascades are a read-only storage
// texture, so they take none of the lit pipelines' sixteen texture slots.
@group(0) @binding(1) var cascade_map: texture_storage_2d_array<r32float, read>;
@group(0) @binding(2) var local_shadow_map: texture_2d_array<f32>;
@group(0) @binding(3) var irradiance_map: texture_cube<f32>;
@group(0) @binding(4) var prefiltered_map: texture_cube<f32>;
@group(0) @binding(5) var brdf_lut: texture_2d<f32>;
@group(0) @binding(6) var ibl_sampler: sampler;
// Screen-space reflections (ssr.rs): rgb the reflected radiance over the
// share of the lobe the screen resolved, a that share. A storage texture, so it takes none of the lit pipelines'
// sixteen texture slots.
@group(0) @binding(11) var ssr_tex: texture_storage_2d<rgba16float, read>;
// The clouds' shadow (clouds/shadow.rs, cloud_shadow_bake.wgsl): how much of the sun's beam each layer lets through
// (the array's layers: low, middle, high), over one period of the cloud field. A storage texture as the reflections
// are, read by `cloud_through`.
@group(0) @binding(12) var cloud_shadow_map: texture_storage_2d_array<r32float, read>;

// The radiance a surface at `p` drawn at fragment `clip` reflects:
// `prefiltered` (the probes, the probe GI and the environment) with the
// main camera's screen-space reflections over it where they resolved the
// surface's lobe. Only the opaque surface the camera drew at the pixel
// reads them: one more than a pixel and a half off where `p` projects lies
// over another (a blended surface), and other cameras have none
// (`frame.ssr.x` 0).
fn ssr_reflected(prefiltered: vec3<f32>, p: vec3<f32>, clip: vec2<f32>) -> vec3<f32> {
  if (frame.ssr.x < 0.5) { return prefiltered; }
  let size = vec2<i32>(textureDimensions(ssr_tex));
  let c = frame.view_proj * vec4<f32>(p, 1.0);
  let px = vec2<f32>(c.x / c.w * 0.5 + 0.5, 0.5 - c.y / c.w * 0.5) * vec2<f32>(size);
  if (c.w <= 0.0 || any(abs(px - clip) > vec2<f32>(1.5))) { return prefiltered; }
  let s = textureLoad(ssr_tex, clamp(vec2<i32>(clip), vec2<i32>(0), size - 1));
  let k = frame.ssr.y;
  return prefiltered * (1.0 - s.a * k) + s.rgb * k;
}

// How much of a region reaches a point `outside` metres past its surface
// (0 inside it): whole inside, falling linearly to 0 over `fade` (0: a
// hard edge), as og_env's `Volume::weight`. A millimetre of slack keeps a
// surface lying on the region's face (a room's wall on its box) inside.
fn region_weight(outside: f32, fade: f32) -> f32 {
  return clamp(1.0 - (outside - 1e-3) / max(fade, 1e-3), 0.0, 1.0);
}

// How far `p` lies outside the box `lo`..`hi` (0 inside and on it).
fn box_outside(p: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> f32 {
  return length(max(max(lo - p, p - hi), vec3<f32>(0.0)));
}

// How much of the probe's light reaches `p`: whole inside its box, fading
// out over its fade past the faces.
fn probe_weight(p: vec3<f32>) -> f32 {
  return region_weight(box_outside(p, frame.probe_min.xyz, frame.probe_max.xyz), frame.probe_pos.w);
}

// The probe's cube direction for a ray from `p` along `r`: where the ray
// leaves the box, seen from the capture point (box projection).
fn probe_direction(r: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
  let safe = select(r, vec3<f32>(1e-6), abs(r) < vec3<f32>(1e-6));
  let f = max((frame.probe_max.xyz - p) / safe, (frame.probe_min.xyz - p) / safe);
  let t = max(min(f.x, min(f.y, f.z)), 0.0);
  return p + r * t - frame.probe_pos.xyz;
}

// The environment's diffuse light along `n` at `p`: the irradiance cube,
// or with a probe the roughest prefiltered level of the environment and of
// the probe, blended by `probe_weight`; where the probe GI reaches
// (gi_probes.rs), its light over that, from its gather `s` there.
fn ambient_light_from(n: vec3<f32>, p: vec3<f32>, s: GiSample) -> vec3<f32> {
  // The irradiance cube has one level: read without screen derivatives, so
  // a shader may gather after a fragment has returned.
  if (frame.probe_min.w < 0.5) {
    return gi_ambient_from(textureSampleLevel(irradiance_map, ibl_sampler, n, 0.0).rgb * frame.params.x, s, n);
  }
  let top = frame.params.y;
  let env = textureSampleLevel(irradiance_map, ibl_sampler, n, top).rgb;
  let probe = textureSampleLevel(prefiltered_map, ibl_sampler, n, top).rgb * frame.probe_max.w;
  return gi_ambient_from(mix(env, probe, probe_weight(p)) * frame.params.x, s, n);
}

// ambient_light_from with the probe GI's own gather at `p`.
fn ambient_light(n: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
  return ambient_light_from(n, p, gi_sample_at(p, n));
}

// The environment's diffuse light alone, without the probe GI: what the
// GI weighs its sky against, the style's flat ambient, the water's sky.
fn ambient_light_level(n: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
  if (frame.probe_min.w < 0.5) { return textureSampleLevel(irradiance_map, ibl_sampler, n, 0.0).rgb; }
  let top = frame.params.y;
  let env = textureSampleLevel(irradiance_map, ibl_sampler, n, top).rgb;
  let probe = textureSampleLevel(prefiltered_map, ibl_sampler, n, top).rgb * frame.probe_max.w;
  return mix(env, probe, probe_weight(p));
}

// The prefiltered level holding perceptual roughness `roughness`: r (2 - r)
// of the last level (og-render-data's ibl.rs prefilter_lod, the mapping
// every prefiltered cube is baked with).
fn prefilter_lod(roughness: f32) -> f32 {
  let r = saturate(roughness);
  return r * (2.0 - r) * frame.params.y;
}

// The environment reflected along `r` at `p` at prefiltered level `mip`
// (prefilter_lod of its roughness):
// with a probe its box-projected capture blended with the environment.
// Where the environment is looked up for the ray from `eye` along unit
// `dir`: along it, or on a grounded dome (three.js GroundedSkybox) from the
// dome's centre towards where the ray leaves the dome or meets its flat
// ground. The sky pass draws the background through it and every
// reflection of the environment reads it, so a mirror shows the floor the
// frame shows around it.
fn dome_lookup(eye: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
  let h = frame.env_dome[0].w;
  if (h <= 0.0) { return dir; }
  let o = eye - frame.env_dome[0].xyz;
  let r = frame.env_dome[1].x;
  let b = dot(o, dir);
  let disc = b * b - (dot(o, o) - r * r);
  if (disc < 0.0) { return dir; }
  // The far root: from inside the dome, where the ray leaves it.
  var t = -b + sqrt(disc);
  if (t <= 0.0) { return dir; }
  if (dir.y < 0.0) {
    let tg = (-h - o.y) / dir.y;
    if (tg > 0.0) { t = min(t, tg); }
  }
  return normalize(o + dir * t);
}

fn reflected_light(r_in: vec3<f32>, p: vec3<f32>, mip: f32) -> vec3<f32> {
  let r = dome_lookup(p, r_in);
  if (frame.probe_min.w < 0.5) { return textureSampleLevel(prefiltered_map, ibl_sampler, r, mip).rgb; }
  let env = textureSampleLevel(irradiance_map, ibl_sampler, r, mip).rgb;
  let probe = textureSampleLevel(prefiltered_map, ibl_sampler, probe_direction(r_in, p), mip).rgb * frame.probe_max.w;
  return mix(env, probe, probe_weight(p));
}

// The prepass's reflectivity (lindepth's y, read by ssr.wgsl
// `ssr_surface`): the gloss (1 - roughness) in 255ths, the metalness in
// 255ths times 256 above it. The standard prepass, terrain and scattered
// copies write it.
fn reflectivity_bits(roughness: f32, metalness: f32) -> f32 {
  return round((1.0 - clamp(roughness, 0.0, 1.0)) * 255.0) + 256.0 * round(clamp(metalness, 0.0, 1.0) * 255.0);
}

// The clouds' block (clouds.rs `Clouds::gpu`), by row. Global rows:
// x 1 when drawn, y the planet's radius, z and w the sun's and the sky's
// dimming by the cover (Clouds::light, which the scene's light carries).
const CLOUD_ON: u32 = 0u;
// rgb the albedo, w the detail.
const CLOUD_LOOK: u32 = 1u;
// A lightning flash inside the clouds: xyz where (frame coordinates), w how bright.
const CLOUD_FLASH: u32 = 2u;
// x the scale (a quarter of the field's period), y 1 when the live sky
// captures the clouds into the image-based light, z the clouds' life
// phase (the clock over Clouds::lifetime), w 1 when they live and die.
const CLOUD_FIELD: u32 = 3u;
// Four rows of the clear sky's light: overhead, then level towards the
// key's bearing, away from it and across; [CLOUD_CLEAR].w the sea-level
// height of world y 0, the other three's w the light from under the horizon.
const CLOUD_CLEAR: u32 = 4u;
// Their shadow (clouds/shadow.rs): xy the ray's run per metre it rises, z
// the shadow maps' side (0: none on the world), w its strength.
const CLOUD_SHADOW: u32 = 8u;
// x 1 when the baked maps hold the frame's clouds, y the march's steps a
// layer, z 1 for the fine detail and light march (RenderQuality), w the
// rain shafts' steps.
const CLOUD_MARCH: u32 = 9u;
// 1 for each layer drawn: x the low, y the middle, z the high; w the
// lowest volumetric layer drawn (0 or 1; -1 none).
const CLOUD_LAYERS: u32 = 10u;
// The volumetric layers' blocks, CLOUD_LAYER_ROWS each (low, middle):
//   +0 coverage, density, base, thickness;
//   +1 xy the layer's place in its field under the eye, zw what is added
//      to a world point's xz for its place (the drift: wind and salt);
//   +2 xy the shear (horizontal metres per metre up), z the second
//      kind's share, w the rain;
//   +3 x the world height of its tallest clouds' tops, yz the rain's run
//      per metre it falls;
//   +4 xy its waves: whole waves across the wind to the field's period;
//   +5..+9 its kind's numbers (cloud_kind), +10..+14 its second kind's.
const CLOUD_LAYER: u32 = 11u;
const CLOUD_LAYER_ROWS: u32 = 15u;
// The high layer's block: +0 coverage, optical depth, altitude, the second
// kind's share; +1 as a volumetric layer's +1; +2 xy the wind's heading as
// a whole-number turn of the field (clouds_cirrus.wgsl); +3, +4 its two
// kinds' numbers: the weights of its fibres, its veil and its ripples, and
// its halo.
const CLOUD_HIGH: u32 = 41u;
// The key's samples from a point of cloud (clouds_light.wgsl
// cloud_key_depth, RenderQuality): x how many, y the first's length (m), z
// how much longer each is than the last, w their reach (m).
const CLOUD_LIGHT: u32 = 46u;

// A row of volumetric layer `layer`'s block.
fn cloud_row(layer: u32, k: u32) -> vec4<f32> {
  return frame.clouds[CLOUD_LAYER + layer * CLOUD_LAYER_ROWS + k];
}

fn clouds_on() -> bool {
  return frame.clouds[CLOUD_ON].x > 0.5;
}

// Whether layer `layer` (0 low, 1 middle, 2 high) is drawn.
fn cloud_layer_on(layer: u32) -> bool {
  return frame.clouds[CLOUD_LAYERS][layer] > 0.5;
}

// The lowest volumetric layer drawn: the one whose base the sky's far deck,
// the air under the clouds and the eye's place among them follow.
fn cloud_lowest() -> u32 {
  return u32(max(frame.clouds[CLOUD_LAYERS].w, 0.0));
}

// How much of the sky the volumetric layers cover, the most of the two.
fn cloud_cover() -> f32 {
  var cover = 0.0;
  for (var l = 0u; l < 2u; l++) {
    if (cloud_layer_on(l)) { cover = max(cover, cloud_row(l, 0u).x); }
  }
  return cover;
}

// Signed world height, including a floating origin: world y 0 need not
// be sea level. Planar reflections (`drawn.z == 2u`) evaluate sky and clouds
// from the mirror plane's world height (`origin.w`) so a reflected camera
// above a lake never falls underground inside the planet.
fn cloud_viewer() -> f32 {
  return select(frame.view_pos.y + frame.origin.y, frame.origin.w, frame.drawn.z == 2u);
}

fn cloud_layer_active() -> bool {
  return clouds_on() && frame.clouds[CLOUD_LAYERS].w >= 0.0;
}

// World height (metres) of the lowest volumetric layer's tallest tops.
fn cloud_active_top() -> f32 {
  return cloud_row(cloud_lowest(), 3u).x;
}

// Smooth 0..1 transition as the viewer rises from below the lowest layer's
// base into and above it, removing discontinuities at y == base.
fn cloud_above_factor() -> f32 {
  if (!cloud_layer_active()) { return 0.0; }
  let base = cloud_row(cloud_lowest(), 0u).z;
  let active_thick = max(cloud_active_top() - base, 1.0);
  let pad = min(active_thick * 0.15, 120.0);
  return smoothstep(base - pad, base + active_thick * 0.45, cloud_viewer());
}

// Smooth 0..1 transition across the lowest layer's [base, top] for a world height `world_y`.
fn cloud_over_top_factor(world_y: f32) -> f32 {
  if (!cloud_layer_active()) { return 0.0; }
  return smoothstep(cloud_row(cloud_lowest(), 0u).z, cloud_active_top(), world_y);
}

// Multiplier restoring direct sunlight dimmed by an overcast cover
// (`Clouds::light_scene`, CLOUD_ON.z) as a surface rises above the
// lowest layer. Returns 1.0 below its base.
fn sun_cloud_restore(p: vec3<f32>) -> f32 {
  let dim = frame.clouds[CLOUD_ON].z;
  if (!cloud_layer_active() || dim >= 0.999) { return 1.0; }
  let above = cloud_over_top_factor(p.y + frame.origin.y);
  if (above <= 0.0) { return 1.0; }
  return mix(1.0, 1.0 / max(dim, 9.1e-4), above);
}

// How much of the sun's beam layer `layer` (0 low, 1 middle, 2 high) lets
// through along the baked ray that leaves it at its field point `at` (in
// metres; clouds/shadow.rs): its shadow map between texels. The maps tile.
// Read only where they hold a bake (CLOUD_SHADOW.z, CLOUD_MARCH.x).
fn cloud_through(layer: u32, at: vec2<f32>) -> f32 {
  let side = i32(textureDimensions(cloud_shadow_map).x);
  let texel = at / (4.0 * frame.clouds[CLOUD_FIELD].x) * f32(side) - 0.5;
  let cell = floor(texel);
  let f = texel - cell;
  let a = ((vec2<i32>(cell) % side) + side) % side;
  let b = (a + 1) % side;
  return mix(
    mix(textureLoad(cloud_shadow_map, a, layer).r, textureLoad(cloud_shadow_map, vec2<i32>(b.x, a.y), layer).r, f.x),
    mix(textureLoad(cloud_shadow_map, vec2<i32>(a.x, b.y), layer).r, textureLoad(cloud_shadow_map, b, layer).r, f.x),
    f.y);
}

// How much of the sun's beam the clouds over `p` (frame coordinates) let
// through: each layer's map of one period of the cloud field
// (cloud_shadow_bake.wgsl), read where the ray from `p` to the sun leaves
// that layer's base (frame.wgsl `cloud_through`), their product. The
// clouds stand over the world and go with the wind, and so do their
// shadows: `p`'s place in the world and the layer's drift (its wind) are
// its place in the layer's field (clouds_shape.wgsl), the same from every
// camera. CLOUD_SHADOW: the ray's run per metre it rises, the maps' side
// (0: no shadow on the world) and how much of the shadow falls
// (Clouds::shadows), its transmittance on the scene's sun as Clouds::light
// has dimmed it by what a closing deck hides. Past the cascades as within
// them: a cloud's shadow reaches the horizon.
fn cloud_shadow(p: vec3<f32>) -> f32 {
  let c = frame.clouds;
  let row = c[CLOUD_SHADOW];
  if (row.z < 0.5) { return 1.0; }
  let y = p.y + frame.origin.y;
  let world = p.xz + frame.origin.xz;
  var through = 1.0;
  for (var l = 0u; l < 3u; l++) {
    if (!cloud_layer_on(l)) { continue; }
    var base = c[CLOUD_HIGH].z;
    var top = base + 1.0;
    var drift = c[CLOUD_HIGH + 1u].zw;
    if (l < 2u) {
      base = cloud_row(l, 0u).z;
      top = cloud_row(l, 3u).x;
      drift = cloud_row(l, 1u).zw;
    }
    if (y >= top) { continue; }
    // Nothing shades what stands above a layer's top.
    let under = 1.0 - smoothstep(base, top, y);
    through *= mix(1.0, cloud_through(l, world + drift + row.xy * max(base - y, 0.0)), under);
  }
  return 1.0 - row.w * (1.0 - through);
}

fn sun_radiance_at(p: vec3<f32>) -> vec3<f32> {
  return frame.light_color.rgb * sun_cloud_restore(p);
}
