// Per-frame bindings shared by the passes that draw into the HDR target
// (pbr.wgsl, sky.wgsl, sprite.wgsl): the camera, the directional light and
// its cascades, the shadow atlas and the image-based lighting. The renderer
// prepends this file to those shaders; the Rust side is `FrameUniform` in
// frame.rs. The local lights, their shadow views and their clusters
// (binding 7) are declared after it in the lit shader only (clusters.rs).

const CASCADES: u32 = 4u;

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
  direction_slot: vec4<f32>,  // xyz: spot axis (away from the light), w: its first shadow view (clusters.rs shadow_tile; -1: none), a quarter per contact mask channel past it
  cone: vec4<f32>,            // x: cos outer, y: 1 / (cos inner - cos outer); a rect light's half height in xyz; w: 1 - its exposure weight
  source: vec4<f32>,          // x: spherical source radius in metres; y: its number among the lamps on hair (coat.wgsl; 0: none); z: 1 where roofs keep it off (shadow_local.wgsl sheltered); w: 1 where a point light has a close view after its cube faces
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
fn local_falloff(light: LocalLight, d2: f32) -> f32 {
  return metered_light(1.0 - light.cone.w) * range_window(light, d2) / (d2 + light.source.x * light.source.x);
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
  params: vec4<f32>,          // x: the environment's intensity, y: the reflection atlas's levels - 1 (reflect.wgsl), z: local lights drawn, w: the view's height in pixels (0: a cube face)
  view_forward: vec4<f32>,    // xyz: camera forward
  cascade_view_proj: array<mat4x4<f32>, CASCADES>,
  // x: a texel in metres, y: a texel of the cascade's normalized depth, z: how far from cascade_anchor it shades,
  // w: where it fades into the next (from the anchor; z: no blending)
  cascade_bias: array<vec4<f32>, CASCADES>,
  cascade_anchor: vec4<f32>,  // xyz: the point the cascades are nested round (shadow_fit.rs), the same in every view
  far_view_proj: mat4x4<f32>, // the sun's far static view past the cascades (shadow_fit.rs fit_far)
  far_shadow: vec4<f32>,      // x: its texel in metres, y: in its normalized depth, z: its square's side in the atlas's uv (0: none), w: its layer
  cluster: vec4<f32>,         // x, y: clusters per pixel across and down, z, w: depth slice scale and bias (of log2 depth in perspective); x -1 in a cube face with a light list, y and z its first reference and count (clusters.rs frame_lights)
  // The atmosphere (`AtmosphereGpu` in atmosphere.rs).
  fog_color: vec4<f32>,       // rgb: colour, w: 1 when fog is on, 2 under water (media.wgsl `water_path`: the fields then hold the water's)
  fog_distance: vec4<f32>,    // x: density, y: start, z: end, w: max opacity
  fog_height: vec4<f32>,      // x: height, y: falloff, z: height density, w: sky amount
  fog_sun: vec4<f32>,         // rgb: scattering colour, w: power
  // The sky (sky_model.rs ProceduralSky::gpu; zero: no sky drawn).
  sky_sun_dir: vec4<f32>,     // xyz: towards the sun, w: 1 when the sky pass draws the procedural sky
  sky_sun: vec4<f32>,         // rgb: the sun's light above the air (in the sun's units), w: the disc's angular radius (rad)
  sky_bodies: vec4<f32>,      // x: the sun disc's radiance per unit of its light, y: the moon's light above the air per unit of its disc's radiance, w: the stars
  sky_moon: vec4<f32>,        // xyz: towards the moon, w: its angular radius (0: none)
  sky_moon_look: vec4<f32>,   // rgb: the full moon disc's radiance, w: phase (0 new, 0.5 full)
  time: vec4<f32>,            // x: seconds, y: tick, z: ticks per second, w: previous drawn seconds
  sky_scatter: array<vec4<f32>, 38>,  // the physical sky (sky_scatter.wgsl; [0].w 0: the gradient)
  // Index rows in place: a local copy of all 47 rows at each inlined call
  // adds seconds to cold WebGPU pipeline compilation on NVIDIA.
  clouds: array<vec4<f32>, 47>,  // the clouds (clouds.rs Clouds::gpu; rows CLOUD_* below)
  aurora: array<vec4<f32>, 5>,  // the aurora (aurora.rs Aurora::gpu; [0].y 0: none)
  weather: vec4<f32>,         // weather_surface.wgsl: x wetness, y puddles, z snow cover, w rain ripples
  weather_look: vec4<f32>,    // rgb: snow colour, w: puddle size (m)
  weather_dust: vec4<f32>,    // rgb: dust colour, w: dust cover
  weather_depth: vec4<f32>,   // x: lying snow (m), y: 1 when something carries its own weather (pbr.wgsl worn_things), zw: the way from the noon sun, x and z
  weather_view_proj: mat4x4<f32>,  // the weather occlusion map's view (weather.rs shelter_view)
  weather_shelter: vec4<f32>,  // x: its shadow atlas layer + 1 (0: none), y: drip edge (texels), z: map side (texels), w: depth bias
  weather_sway: vec4<f32>,  // how the views the rain sways to lean from it (weather/shelter.rs sway): clip xy per clip depth along the wind, across it (0: none)
  // Water (`water.rs`): caustics on what lies below the first surface that has them.
  caustics: vec4<f32>,        // x: the surface's height, y: strength (0: none), z: cells per metre, w: fade per metre of depth
  caustics_area: vec4<f32>,   // xy: the surface's min xz, zw: its max xz
  caustics_cells: array<vec4<f32>, 2>,  // [0].xy: the frame's origin in the ripples' tile (cells); with a grid: [0] its grid, [1].xy that origin, [1].w 1; [1].z half a sea's waves' significant height (m), under 0 for a river (river_shores)
  // The shores the water wets (water/shore.rs shores; weather_surface.wgsl shore_wetness), two rows each:
  // [2i] x the body's rest level, y how high above it its shore is wet (m), z how high its swash's film glosses it (m),
  // w 1 gated by shore_mask (the seabed sea), 2 by the rectangle alone, 0 none; [2i + 1] the xz rectangle: xy min, zw max.
  shores: array<vec4<f32>, 8>,
  wet_faces: array<vec4<f32>, 8>, // xyz: wave impact, w: remaining wet radius
  // The rivers' banks the water wets (water/shore.rs river_shores), three rows a reach of a course: [3i] xy where it
  // starts (xz), zw where it ends; [3i + 1] xy the water's level at its start and its end, z half its width (0: none),
  // w how high its middle runs up what stands in it (m); [3i + 2] x the water's depth (m), y 1 where it ends at a
  // fall's lip, w how far from the eye the nearest reach left out is (m; 0: none is).
  river_shores: array<vec4<f32>, 48>,
  shadow: vec4<f32>,          // x: the tangent of the sun's angular radius (0: a point), y: the tangent of the half angle of the cone the cover scattered its light into, z: how much of the sun's shadow that light fills (0: none), w: 1 + the drawn frame of 16 under TAA (0: not temporal)
  // Stylisation (stylise.rs): the retro-3D vertex path and the material style.
  stylise: vec4<f32>,         // xy: the vertex snap grid in cells (0: none), z: affine texturing, w: depth bits (0: full)
  shadow_tint: vec4<f32>,     // rgb: the tint shadowed light moves towards, w: amount (0: off)
  outline_style: vec4<f32>,   // x: outline distance (0: constant), y: shadow darkness, z: toon terrain, w: near-camera outline width cap (multiple of base width)
  style_line: vec4<f32>,      // x: 1 when opaque surfaces leave how far the sun reaches them in the lit image's alpha (lighting.wgsl sunlit_alpha), w: the style's outline width in pixels (0: none), for surfaces without a material (the terrain)
  // The camera's axes in the world: billboards face the camera of the
  // group they are drawn with (sprite.wgsl face_axes).
  view_right: vec4<f32>,      // xyz: right, w: 1 + the view's table of decal clusters (decals.wgsl frame_decals; 0: none)
  view_up: vec4<f32>,         // xyz: up, w: 1 - the background's scale (a probe face: the environment's intensity; 0 elsewhere)
  material_surface: vec4<f32>,  // the material style's surface: x 0 none, 1 clay, 2 paper, 3 plastic; y strength; z scale (m)
  origin: vec4<f32>,          // xyz: where the zero of the frame's coordinates is in the world (origin.rs)
  // The grounded dome (GroundProjection::gpu): [0] xyz its centre, w its height above the ground (0: none); [1].x its
  // radius, y how dark its ground takes shadows, w its height map's half side (ground_heights.rs; 0: no map).
  env_dome: array<vec4<f32>, 2>,
  foliage_wind: array<array<vec4f, 8>, 2>, // current, previous drawn; FoliageWind
  // The material style's toon model (stylise.rs MaterialStyle): x the band
  // edges' softness in pixels (0: hard steps), y how smooth a toon
  // material's ambient light stays (0 one flat colour, 1 the PBR ambient),
  // z flat normals for generated surfaces, w how softly the bands run into
  // each other (N·L either side of an edge).
  toon: vec4<f32>,
  ssr: vec4<f32>,             // screen-space reflections (ssr.rs): x 1 when ssr_tex holds this camera's, y intensity
  drawn: vec4<u32>,           // x: the renderer's frames drawn before this one (it counts on while the clock is paused), y: 1 for View::lod_debug, 2 for live sky capture, z: 1 in a cube face (probes.rs face_uniform), 2 in a planar reflection, w: the frames drawn since the last capture (common.wgsl dither_cut's turn)
  sightlines: array<vec4<f32>, 3>,
  // The year the seasonal leaves are drawn in: foliage_season.wgsl's
  // LeafYear (foliage.rs LeafCalendar::gpu; zero: every leaf as modelled).
  leaf_year: array<vec4<f32>, 2>,
  // The view ray through a pixel (frame/mod.rs `view_rays`, `pixel_ray` below): its world direction at ndc (x, y) is
  // along [0].xyz * x + [1].xyz * y + [2].xyz.
  view_rays: array<vec4<f32>, 3>,
  // Main camera's integrated 3D volumetric froxel volume: x max distance (0: inactive), y slices, z 1/width, w 1/height.
  vol_froxel: vec4<f32>,
  // The seabed sea's beaches (64x64 16-bit texels over its seabed, water/shore.rs shore_mask): the low byte the square
  // root of the slope its swash runs up at each (0 inland of the sea-connected water), the high byte how much of the
  // swash rises there (all of it on the beach, fading seaward and where two shores meet).
  shore_mask: array<vec4<u32>, 512>,
  // Its shore trains (water/shore.rs shore_trains): x their wavenumber (rad/m), y amplitude (m), z phase now (rad).
  shore_trains: vec4<f32>,
  // The material maps' level of detail (texture_grad_scale below): x the scale on their sampling gradients, y its
  // log2; 1 and 0 but in the main camera's own copy under a temporal upscale. z the colour sample count, w 1 where height maps shift the maps.
  texture_lod: vec4<f32>,
  // The physical sky's air between the eye and the scene (aerial.wgsl): x 0 none, 1 every surface takes it itself,
  // 2 the air's volume pass takes it for the opaque surfaces (aerial.rs); y the most samples a surface's own march takes;
  // z the samples the sky's shafts take (aerial.wgsl `air_shafts`; 0: none).
  aerial: vec4<f32>,
  // The main camera's froxel light grid (froxel_light.rs, froxel_light.wgsl): x its reach in view depth (0: none this
  // frame), z 1/width, w 1/height. y, every view's: how much of the sky a roof hides from its eye (roof.rs).
  vol_light: vec4<f32>,
  // The exposure the frame's HDR target is written in (post/pre_exposure.rs; `exposed` below): x what a radiance is
  // multiplied by where it is written there, y its inverse, z the inverse of the frame before's, w `unmetered`'s. All 1 in
  // the views that keep their radiance as it is (the probes' faces, the live sky's, the other cameras').
  exposure: vec4<f32>,
  // Where the puffs' optical depth towards the sun lies (particles/puff_depth.rs `Fit`): a point's place on the map
  // (rows 0 and 1) and its share of the box's depth (row 2), [3].x 1 when a puff casts.
  puffs: array<vec4<f32>, 4>,
  // The map along the wind that blows dust (media/weather/shelter.rs `lee`): its view, then x its shadow atlas layer + 1
  // (0: none), y how much of what walls keep out they keep out, z its depth over half its side, w its depth bias.
  weather_lee_view: mat4x4<f32>,
  weather_lee: vec4<f32>,
  // The light in the rooms behind lit window panes (pbr.wgsl `window_glow`): rgb what a pane gives off. w: the least a lamp may add to
  // a pixel and be drawn (area.wgsl `lamp_seen`); 0, all are, in the views whose exposure is not known.
  window_light: vec4<f32>,
};

// The shelter map snaps by an eighth of its side. Even on the diagonal
// its nearest edge is at least 1 - sqrt(2)/8 clip units from the eye.
// Fade before that edge, relative to the eye, so a snap cannot move it.
fn shelter_weight(p: vec3f) -> f32 {
  let delta = abs((frame.weather_view_proj * vec4f(p - frame.view_pos.xyz, 0.0)).xy);
  return 1.0 - smoothstep(0.6, 0.82, max(delta.x, delta.y));
}

// The outer map shares the near map's depth and snapped centre.
fn shelter_far(p: vec3f) -> f32 {
  let delta = abs((frame.weather_view_proj * vec4f(p - frame.view_pos.xyz, 0.0)).xy);
  return 1.0 - smoothstep(2.8, 3.8, max(delta.x, delta.y));
}

// The radiance `c` as the frame's HDR target holds it: in the frame's exposure (frame.exposure, about the exposure
// the frame before was shown with), so a night's light and a noon's are both stored near the middle of a half
// float's range, with all of its precision. Every colour written into the HDR target is one of these; the post
// chain shows it with what is left of its exposure (fullscreen.wgsl `exposure_from`).
fn exposed(c: vec3<f32>) -> vec3<f32> {
  return finite_half(vec4<f32>(c * frame.exposure.x, 0.0)).rgb;
}

// What a self-lit effect's light is scaled by for its exposure weight `w`: 1 at 1 (the scene's light, which the meter
// brightens at night and darkens by day), towards the inverse of what the meter does at 0. The exposure the camera and
// the look are given is the author's and moves every light alike.
fn unmetered(w: f32) -> f32 {
  return mix(frame.exposure.w, 1.0, clamp(w, 0.0, 1.0));
}

// The most the meter brightens an effect's light: a clear noon's own gain is about 2, a lamplit night's thousands.
const EFFECT_LIGHT_GAIN: f32 = 16.0;

// What a local light is scaled by for its exposure weight `w`: 1 at 1 (a lamp of the scene). At 0, an effect's, the
// meter brightens it as it does the scene up to EFFECT_LIGHT_GAIN and no further: by day it is one light among the
// scene's, and in the dark it lights what is round it without burning it white. 1 where nothing is metered.
fn metered_light(w: f32) -> f32 {
  return mix(min(1.0, EFFECT_LIGHT_GAIN * frame.exposure.w), 1.0, clamp(w, 0.0, 1.0));
}

// The radiance a texel `c` of this frame's HDR target (or of a copy of it) holds.
fn unexposed(c: vec3<f32>) -> vec3<f32> {
  return c * frame.exposure.y;
}

// The radiance a texel `c` of the frame before's HDR target holds.
fn unexposed_before(c: vec3<f32>) -> vec3<f32> {
  return c * frame.exposure.z;
}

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

// The world point seen at `ndc` at view depth `depth`.
fn depth_point(ndc: vec2<f32>, depth: f32) -> vec3<f32> {
  let eye = frame.view_pos.xyz;
  let ahead = frame.view_forward.xyz;
  if (frame.view_pos.w > 0.5) {
    let q = frame.inv_view_proj * vec4<f32>(ndc, 0.5, 1.0);
    let p = q.xyz / q.w;
    return p + ahead * (depth - dot(p - eye, ahead));
  }
  let ray = pixel_ray(ndc);
  return eye + ray * (depth / dot(ray, ahead));
}

// The unit direction from the surface point `p` towards the eye: towards
// the camera in perspective, against the view's forward in orthographic
// (every ray parallel). One copy for every lit surface.
fn toward_eye(p: vec3<f32>) -> vec3<f32> {
  return select(normalize(frame.view_pos.xyz - p), -frame.view_forward.xyz, frame.view_pos.w > 0.5);
}

@group(0) @binding(0) var<uniform> frame: Frame;

// Only the main frame has sightlines. Project the opening onto the surface
// in front of the pivot; the far side of a room may be in the same mesh.
fn sightline_share(bits: u32, world: vec3<f32>) -> f32 {
  let mask = (bits >> 25u) & 7u;
  if (mask == 0u || frame.sightlines[2].z == 0.0) { return 0.0; }
  if ((mask & 4u) != 0u) { return 1.0; }
  let offset = world - frame.view_pos.xyz;
  var share = 0.0;
  for (var i = 0u; i < 2u; i++) {
    if ((mask & (1u << i)) == 0u) { continue; }
    let ray = frame.sightlines[i];
    let radius = frame.sightlines[2][i];
    if (radius <= 0.0) { share = max(share, ray.w); continue; }
    let t = dot(offset, ray.xyz) / max(dot(ray.xyz, ray.xyz), 1e-8);
    if (t <= 0.0 || t >= 1.0) { continue; }
    let r = radius * select(t, 1.0, frame.view_pos.w > 0.5);
    share = max(share, ray.w * (1.0 - smoothstep(0.84 * r, r, length(offset - t * ray.xyz))));
  }
  return share;
}

// Whether a material's shader parameters changed in this frame: `stamp` is the drawn frame its uniform's `custom`
// was written in (material.wgsl `MaterialFactors.stamp`), so `previous_shader_params()` (hooks.rs) reads
// `previous_custom` in that frame only and the parameters' motion stops on the next one without another write. The
// casters' modules, which draw no motion, define it false (shadow_pass.wgsl).
fn params_moved(stamp: u32) -> bool {
  return stamp == frame.drawn.x;
}

// The shadow atlas (shadow_atlas.rs): every light's casters' depth, the
// cascades, the weather occlusion map and the local lights' views in one
// Depth32Float array, read only through the comparison sampler
// (shadow_filter.wgsl), whose bilinear filter makes each read a 2x2 PCF.
@group(0) @binding(1) var shadow_atlas: texture_depth_2d_array;
@group(0) @binding(2) var shadow_compare: sampler_comparison;
// Binding 3 is the reflection atlas (reflect.wgsl).
@group(0) @binding(6) var ibl_sampler: sampler;
// Screen-space reflections (ssr.rs): rgb the reflected radiance over the
// share of the lobe the screen resolved (in the frame's exposure), a that share. A storage texture, so it takes none of the lit pipelines'
// sixteen texture slots.
@group(0) @binding(11) var ssr_tex: texture_storage_2d<rgba16float, read>;
// The clouds' shadow (clouds/shadow.rs, cloud_shadow_bake.wgsl): how much of the sun's beam each layer lets through
// (the array's layers: low, middle, high), over one period of the cloud field; past them the puffs' optical depth
// (`puff_depth`). A storage texture as the reflections are.
@group(0) @binding(12) var cloud_shadow_map: texture_storage_2d_array<r32float, read>;
// The local lights' cookies (area.rs `Cookies`): a spot's square, a point
// light's six cube faces, a layer each, read with the IBL sampler.
@group(0) @binding(13) var light_cookies: texture_2d_array<f32>;

// The radiance a surface at `p` drawn at fragment `clip` reflects:
// `prefiltered` (the probes, the field and the environment: reflect.wgsl) with the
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
  return prefiltered * (1.0 - s.a * k) + unexposed(s.rgb) * k;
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

// The diffuse light along `n` around a surface: the sky's (sky_sh.wgsl
// `sky_irradiance`) at the environment's intensity; where the irradiance
// field reaches (field.rs), its light over that, from its gather `s`
// there. No screen derivatives (the field's one texture is read at its
// level), so a shader may gather after a fragment has returned.
fn ambient_light_from(n: vec3<f32>, s: GiSample) -> vec3<f32> {
  return gi_ambient_from(sky_irradiance(n) * frame.params.x, s, n);
}

// ambient_light_from with the field's own gather at `p`.
fn ambient_light(n: vec3<f32>, p: vec3<f32>) -> vec3<f32> {
  return ambient_light_from(n, gi_sample_at(p, n));
}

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
//      per metre it falls, w what its clouds let through of the sky's light;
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
  // Both the placeholder and the baked map have power-of-two sides.
  // Masking wraps negative field coordinates too, without signed divides.
  let mask = vec2<i32>(side - 1);
  let a = vec2<i32>(cell) & mask;
  let b = (a + 1) & mask;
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
  let row = frame.clouds[CLOUD_SHADOW];
  if (row.z < 0.5) { return 1.0; }
  let y = p.y + frame.origin.y;
  let world = p.xz + frame.origin.xz;
  var through = 1.0;
  for (var l = 0u; l < 3u; l++) {
    if (!cloud_layer_on(l)) { continue; }
    var base = frame.clouds[CLOUD_HIGH].z;
    var top = base + 1.0;
    var drift = frame.clouds[CLOUD_HIGH + 1u].zw;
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

// The puffs' map (particles/puff_depth.rs, puff_pack.wgsl): its side in texels, the first of its layers and the planes
// a texel holds.
const PUFF_SIDE: i32 = 256;
const PUFF_LAYER: u32 = 3u;
const PUFF_PLANES: f32 = 8.0;

// Pair `k` of a texel's values, each in its quarter of a layer.
fn puff_pair(at: vec2<i32>, k: u32) -> vec2<f32> {
  let quarter = vec2<i32>(i32(k & 1u), i32((k >> 1u) & 1u)) * PUFF_SIDE;
  return unpack2x16float(bitcast<u32>(textureLoad(cloud_shadow_map, at + quarter, PUFF_LAYER + (k >> 2u)).r));
}

// The puffs' optical depth over one texel down to the depth `d`: between the planes on either side of it, none before
// the first puff, all of it behind the last.
fn puff_column(at: vec2<i32>, d: f32) -> f32 {
  let span = puff_pair(at, 0u);
  if (span.y <= 0.0 || d <= span.x) { return 0.0; }
  let x = min((d - span.x) / max(span.y - span.x, 1e-5), 1.0) * PUFF_PLANES;
  let i = min(u32(x), 7u);
  let past = puff_pair(at, 1u + (i >> 1u));
  if ((i & 1u) == 1u) { return mix(past.x, past.y, x - f32(i)); }
  var before = 0.0;
  if (i > 0u) { before = puff_pair(at, i >> 1u).y; }
  return mix(before, past.x, x - f32(i));
}

// The optical depth of the puffs (smoke, dust, steam, spray) between `p` and the sun, less the light they scatter
// straight on. Asked before anything is read: a frame whose puffs cast nothing pays the question alone.
fn puff_depth(p: vec3<f32>) -> f32 {
  if (frame.puffs[3].x < 0.5) { return 0.0; }
  let q = vec4<f32>(p, 1.0);
  let uv = vec2<f32>(dot(frame.puffs[0], q), dot(frame.puffs[1], q));
  let d = dot(frame.puffs[2], q);
  let edge = min(min(uv.x, uv.y), min(1.0 - uv.x, 1.0 - uv.y));
  if (edge <= 0.0 || d <= 0.0) { return 0.0; }
  let texel = uv * f32(PUFF_SIDE) - 0.5;
  let cell = floor(texel);
  let f = texel - cell;
  let last = vec2<i32>(PUFF_SIDE - 1);
  let a = clamp(vec2<i32>(cell), vec2<i32>(0), last);
  let b = min(a + 1, last);
  let depth = mix(
    mix(puff_column(a, d), puff_column(vec2<i32>(b.x, a.y), d), f.x),
    mix(puff_column(vec2<i32>(a.x, b.y), d), puff_column(b, d), f.x),
    f.y);
  // A map cut round the eye ends softly.
  return depth * smoothstep(0.0, 0.03, edge);
}

// How much of the sun's beam the puffs let through to `p`.
fn puff_shadow(p: vec3<f32>) -> f32 {
  return exp(-puff_depth(p));
}

fn sun_radiance_at(p: vec3<f32>) -> vec3<f32> {
  return frame.light_color.rgb * sun_cloud_restore(p);
}

// Positive view depth (metres) of world-space point `p` along the camera forward axis.
fn view_depth_of(p: vec3<f32>) -> f32 {
  return dot(p - frame.view_pos.xyz, frame.view_forward.xyz);
}

// Shared depth-normal-velocity prepass fragment outputs (pbr_prepass, terrain,
// scatter, grass, water, custom lit).
struct PrepassTargets {
  // xy: world normal (octahedral), zw: screen-space velocity (uv per frame).
  @location(0) gbuffer: vec4<f32>,
  // View depth along the camera's forward axis (world units) and packed reflectivity.
  @location(1) depth: vec4<f32>,
  // Bytes (`outline_bytes`): the line's row and the clump bit, width, and object id.
  @location(2) outline: vec4<f32>,
  @location(3) motion_depth: f32,
};
