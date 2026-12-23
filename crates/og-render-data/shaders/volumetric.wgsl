// Volumetric fog (volumetric.rs), after frame.wgsl, the light tables,
// lighting.wgsl and area.wgsl. The medium: `density` per metre plus height
// fog (`height density` below `height`, thinning above it by `falloff`),
// scattering its albedo of the sun's and the local lights' light with a
// Henyey-Greenstein phase of `anisotropy`. Both the global fog and a fog
// volume take light from every side from the environment (`media_ambient`:
// the environment's, the probe GI's where it reaches), evenly.
//
// The froxel grid: `inject` lights every froxel (vol.grid: a cell per
// volumetric.rs `froxel_tile` pixels of the frame each way and the quality's
// slices, quadratically deeper to `distance`) by the sun through its
// cascades and the cluster's point and rect lights through their
// shadows and cookies; `integrate` sums them front to back into the
// in-scattered light and the transmittance at each slice's far edge;
// `fs_froxel` reads that at each pixel's depth and resolves spot cones on
// that pixel's ray, using the grid's extinction. The raymarch: `fs_raymarch`
// marches each pixel's view ray in steps, lit by the sun and the first
// RAYMARCH_LIGHTS lights of each step's cluster. Both
// output (in-scattered light, transmittance), blended over the lit image
// as colour × transmittance + light. Past `distance` the scene's fog goes
// on to each pixel's depth in media_between, with the same light and column.
//
// Under water (`VOL_WATER`, volumetric.rs `Medium::Water`) the medium is the water the eye is in and the pass draws
// the sun's own light in it (`water_in`): the light shafts. The frame's fog has already drawn the water's even light
// and dimmed what is seen through it, so the transmittance it writes is 1.

// True in the water's pipelines: each medium compiles its own, so the fog's carries none of the water's code.
override VOL_WATER: bool = false;

// Fog inside a region (volumetric.rs `FogVolume`, og.FogVolume): its shape as og_env's `Volume::outside` reads it.
struct FogVolume {
  at: vec4<f32>,       // xyz: its entity's position (frame coordinates), w: a sphere's radius (0: the box, < 0: no bounds)
  turn: vec4<f32>,     // the quaternion that turns the frame's axes into its entity's
  half: vec4<f32>,     // xyz: the box's half size, w: the fade past its surface (m; 0: a hard edge)
  scatter: vec4<f32>,  // rgb: colour × scattering, w: extinction per metre inside it
};

const FOG_VOLUMES: u32 = 16u;

// One fog's patches (volumetric.rs `PatchesGpu`).
struct Patches {
  shape: vec4<f32>,    // x: their share of the medium (0: none, nor in any after), y: amount, z: cells per metre along the ground, w: up
  at: vec4<f32>,       // xyz: the cell the frame's origin lies in
  lean: vec4<f32>,     // xy: their lean (m along x and z per m up)
};

// The air the scene's fog lies in (volumetric.rs `AirGpu`).
struct Air {
  patches: array<Patches, 3>,
  grid: vec4<f32>,     // the simulated field's levels (wind_common.wgsl WindField.grid, grid_outer)
  grid_outer: vec4<f32>,
};

struct Vol {
  extent: vec4<f32>,   // x: distance, y: raymarch steps, zw: the target's size in pixels
  grid: vec4<f32>,     // xyz: froxels across, down and deep, w: the frame's noise seed
  local: vec4<u32>,    // x: number of fog volumes
  prev_view_proj: mat4x4<f32>, // previous frame unjittered view-projection (relative to current frame origin)
  temporal: vec4<f32>, // x: history EMA weight (0 when invalid), y: prev distance, z: active spot light count, w: the light grid's history weight (volumetric_froxel.wgsl)
  spot_indices: array<vec4<u32>, 16>, // compact active spot light indices (4 x u8 per u32)
  air: Air,
  volumes: array<FogVolume, FOG_VOLUMES>,
};

@group(1) @binding(0) var<uniform> vol: Vol;
// The simulated wind field (wind_field.wgsl): its last two levels hold the air's displacement.
@group(1) @binding(9) var wind_air: texture_2d<f32>;
// The patches' noise, one octave of it, AIR_PERIOD cells a side (volumetric.rs `air_noise`).
@group(1) @binding(10) var air_noise: texture_3d<f32>;
@group(1) @binding(11) var air_sampler: sampler;

// One level of the carried air at `rel` (x, z from the frame's origin): its displacement and density (wind_field.wgsl
// `show_air`), and in w how much of it holds there (it fades over the level's outer eighth, so no read crosses into
// the next level's rows).
fn air_level(corner: vec2<f32>, cell: f32, n: f32, row: f32, rel: vec2<f32>) -> vec4<f32> {
  let q = (rel - corner) / cell - 0.5;
  let held = clamp(min(min(q.x, q.y), min(n - 1.0 - q.x, n - 1.0 - q.y)) / (0.125 * n), 0.0, 1.0);
  if (held <= 0.0) { return vec4<f32>(0.0, 0.0, 1.0, 0.0); }
  let uv = vec2<f32>(q.x + 0.5, row * n + q.y + 0.5) / vec2<f32>(n, 6.0 * n);
  return vec4<f32>(textureSampleLevel(wind_air, air_sampler, uv, 0.0).xyz, held);
}

// The noise's cells before it repeats (volumetric.rs AIR_PERIOD).
const AIR_PERIOD: f32 = 8.0;
// The noise's variance (volumetric.rs AIR_SPREAD squared), and the log density a unit of it makes at amount 1: with
// the octaves below, one place in twenty is under an eighth of the mean and one in twenty over three times it.
const AIR_SPREAD: f32 = 0.0625;
const AIR_CONTRAST: f32 = 5.4;

// How dense the fog is at `p` against its mean, averaged over `width` metres. The air holds the patches: their noise
// is read where the air at p came from, back along the wind's drift and off it by what the simulated field carried it
// (gusts, eddies, a blast, a rotor), and gathers or thins as that air did. Three octaves, each leaving as a sample
// grows past it, as a log-normal of mean 1, so patches move the fog about and add none. Each fog in the air keeps
// patches of its own, for its share of it.
fn air_density(p: vec3<f32>, width: f32) -> f32 {
  let air = &vol.air;
  if (air.patches[0].shape.x <= 0.0) { return 1.0; }
  var carried = vec3<f32>(0.0, 0.0, 1.0);
  if (air.grid.w > 0.5) {
    let n = air.grid_outer.w;
    let outer = air_level(air.grid_outer.xy, air.grid_outer.z, n, 5.0, p.xz);
    let fine = air_level(air.grid.xy, air.grid.z, n, 4.0, p.xz);
    carried = mix(mix(carried, outer.xyz, outer.w), fine.xyz, fine.w);
  }
  var density = 1.0;
  for (var i = 0; i < 3; i++) {
    let shape = air.patches[i].shape;
    if (shape.x <= 0.0) { break; }
    let ground = (p.xz - carried.xy - air.patches[i].lean.xy * p.y) * shape.z;
    let q = air.patches[i].at.xyz + vec3<f32>(ground.x, p.y * shape.w, ground.y);
    let cells = width * shape.z;
    var n = 0.0;
    var spread = 0.0;
    for (var k = 0; k < 3; k++) {
      let scale = f32(1 << u32(k));
      let held = 1.0 - smoothstep(0.35, 0.9, cells * scale);
      if (held <= 0.0) { break; }
      // Whole multiples, so each octave repeats where `at` wraps; apart, so no two crests meet at the zero.
      let a = held * 0.62 / scale;
      n += a * textureSampleLevel(air_noise, air_sampler, (q * scale + vec3<f32>(2.7, 1.3, 4.1) * f32(k)) / AIR_PERIOD, 0.0).r;
      spread += a * a;
    }
    let k = shape.y * AIR_CONTRAST;
    density += shape.x * (carried.z * exp(k * n - 0.5 * k * k * AIR_SPREAD * spread) - 1.0);
  }
  return max(density, 0.0);
}

// air_density over a sample along the view ray `dir` between `span` metres from the eye, at `p` in it. The patches
// settle to their mean towards the volume's reach, where the closed form takes over.
fn patches_along(p: vec3<f32>, dir: vec3<f32>, span: vec2<f32>) -> f32 {
  if (VOL_WATER) { return 1.0; }
  let even = smoothstep(0.7, 1.0, 0.5 * (span.x + span.y) * dot(dir, frame.view_forward.xyz) / vol.extent.x);
  if (even >= 1.0) { return 1.0; }
  return mix(air_density(p, span.y - span.x), 1.0, even);
}

// How much of a fog volume reaches p: 1 inside, falling linearly to 0 over its fade past its surface
// (og_env::volume::Volume::outside, term for term, then frame.wgsl's region_weight).
fn fog_volume_weight(v: FogVolume, p: vec3<f32>) -> f32 {
  if (v.at.w < 0.0) { return 1.0; }
  let d = p - v.at.xyz;
  var outside = max(length(d) - v.at.w, 0.0);
  if (v.at.w == 0.0) {
    let local = d + 2.0 * cross(v.turn.xyz, cross(v.turn.xyz, d) + v.turn.w * d);
    outside = length(max(abs(local) - v.half.xyz, vec3<f32>(0.0)));
  }
  return region_weight(outside, v.half.w);
}

// The medium at a point, per metre: the scene's fog and, added to it, each fog volume that reaches the point.
struct MediumAt {
  scatter: vec3<f32>,  // what it scatters of the sun's and the local lights' light (colour × scattering × extinction)
  sigma: f32,          // its extinction
};

// span.xy: the sample's interval in metres from the eye; span.z: the length
// its column is averaged over (one equal share of a froxel, or a march step).
// The distance contribution uses interval overlap, not a jittered point test.
// `dense`: the scene's fog there against its mean (`patches_along`).
fn vol_medium(p: vec3<f32>, dir: vec3<f32>, span: vec3<f32>, dense: f32) -> MediumAt {
  // The water's, below its surface (`water_in`).
  if (VOL_WATER) {
    let sigma = select(0.0, water_least(underwater_medium()), p.y < frame.fog_height.x);
    return MediumAt(vec3<f32>(sigma), sigma);
  }
  let y = frame.view_pos.y;
  let sigma = max(global_depth(y, dir.y, span.y) - global_depth(y, dir.y, span.x), 0.0) / max(span.z, 1e-20);
  var m = MediumAt(frame.fog_color.rgb * (sigma * dense), sigma * dense);
  let count = min(vol.local.x, FOG_VOLUMES);
  for (var i = 0u; i < count; i++) {
    let row = &vol.volumes[i];
    let v = FogVolume((*row).at, (*row).turn, (*row).half, (*row).scatter);
    let reach = v.scatter.w * fog_volume_weight(v, p);
    m.sigma += reach;
    m.scatter += v.scatter.rgb * reach;
  }
  return m;
}

// The view depth of a slice edge at fraction f of the grid's depth.
fn slice_depth(f: f32) -> f32 {
  return vol.extent.x * f * f;
}

// The world direction of the view ray through uv (0..1, y down).
fn view_ray(uv: vec2<f32>) -> vec3<f32> {
  return pixel_ray(vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0));
}

// The sun's light scattered towards the eye at p (dir: the view ray).
fn sun_in(p: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
  let l = media_light_dir();
  var shadow = cloud_shadow(p) * puff_shadow(p);
  if (frame.light_dir.w > 0.5) { shadow *= cascade_occlusion(p, l, 1.0, false); }
  return media_sun(p, dir, shadow);
}

// The water the eye is in, and what the colour it lets through farthest loses a metre.
fn underwater_medium() -> WaterLight {
  let b = frame.fog_color.rgb;
  return water_light(max(frame.fog_sun.rgb - b, vec3<f32>(0.0)), b);
}

fn water_least(m: WaterLight) -> f32 {
  return min(m.taken.r, min(m.taken.g, m.taken.b));
}

// The sun's light in the water at p scattered towards the eye (dir: the view ray), as a sample `width` metres
// across holds it, per unit of the extinction the volume takes: the share of the sun's light still in its beam
// (media.wgsl `underwater_shafts`), scattered once on to the view ray as the water's path has it (`water_path`),
// times what the waves make of the sun at p (caustics.wgsl `water_focus`, the light field that draws the caustics on
// the bed) and the sun's shadow there (water scatters forwards: brighter looking up the light). The volume takes one
// extinction, that of the clearest colour, over the way to the eye; what each colour takes over that is taken here.
// Summed along a view ray that is the light shafts: parallel beams along the refracted sun, each under the patch of surface that focuses it, cut where something
// shadows them, converging on the sun's place in Snell's window only as perspective makes parallel lines converge.
// (Light scattered once in a medium lit through a refracting surface: Nishita and Nakamae, "Method of displaying
// optical effects within water using accumulation buffer", SIGGRAPH 1994; Iwasaki, Dobashi and Nishita, "An
// efficient method for rendering underwater optical effects using graphics hardware", CGF 2002.)
fn water_in(p: vec3<f32>, dir: vec3<f32>, width: f32) -> vec3<f32> {
  let l = media_light_dir();
  let depth = frame.fog_height.x - p.y;
  if (depth <= 0.0 || l.y <= 0.0) { return vec3<f32>(0.0); }
  var shadow = 1.0;
  if (frame.light_dir.w > 0.5) { shadow = light_visibility(SUN_LIGHT, p, l, INTEGRATED); }
  let sun = water_bent(l);
  let m = underwater_medium();
  let least = water_least(m);
  let seen = distance(p, frame.view_pos.xyz);
  let arrives = exp(-m.taken * (depth / sun.y) - (m.taken - least) * seen);
  let phase = water_phase_after(m, dot(dir, sun), vec3<f32>(depth / sun.y + seen));
  let once = m.scattering / least * arrives * phase * (water_entering(l.y, sun.y) * underwater_shafts());
  return once * frame.light_color.rgb * (shadow * max(1.0 + water_focus(p, width), 0.0));
}

// The light scattered towards the eye at p (frag: its pixel; `most`: as `locals_in`), a sample `width` metres
// across: the medium's direct lighting, before the ambient contribution.
// span.xy bounds the integration step along dir relative to p; span.z is its uniform sample.
fn medium_in(p: vec3<f32>, dir: vec3<f32>, frag: vec2<f32>, most: u32, width: f32, m: MediumAt, span: vec3<f32>, spots: bool) -> vec3<f32> {
  if (VOL_WATER) { return m.scatter * water_in(p, dir, width); }
  return m.scatter * sun_in(p, dir) + locals_in(p, dir, frag, most, m.scatter, span, spots);
}

// Intersect a step p + t*dir with the spot's finite cone. A spot can be much
// thinner than a depth stratum; drawing its one sample from this interval,
// weighted by the interval's share of the step, integrates that thin support
// instead of randomly lighting or missing the entire stratum.
fn spot_span(light: LocalLight, p: vec3<f32>, dir: vec3<f32>, span: vec2<f32>) -> vec2<f32> {
  let v = p - light.position_range.xyz;
  let vd = dot(v, dir);
  let sphere = vd * vd - dot(v, v) + light.position_range.w * light.position_range.w;
  if (sphere <= 0.0) { return vec2<f32>(0.0); }
  var lo = max(span.x, -vd - sqrt(sphere));
  var hi = min(span.y, -vd + sqrt(sphere));
  let va = dot(v, light.direction_slot.xyz);
  let da = dot(dir, light.direction_slot.xyz);
  // Select the forward half of the double cone before clipping its quadratic.
  if (da > 0.0) { lo = max(lo, -va / da); }
  else if (da < 0.0) { hi = min(hi, -va / da); }
  else if (va <= 0.0) { return vec2<f32>(0.0); }
  if (hi <= lo) { return vec2<f32>(0.0); }
  let c2 = light.cone.x * light.cone.x;
  let a = c2 - da * da;
  let b = c2 * vd - va * da;
  let c = c2 * dot(v, v) - va * va;
  if (a == 0.0) {
    if (b > 0.0) { hi = min(hi, -c / (2.0 * b)); }
    else if (b < 0.0) { lo = max(lo, -c / (2.0 * b)); }
    else if (c > 0.0) { return vec2<f32>(0.0); }
  } else {
    let discriminant = b * b - a * c;
    if (discriminant <= 0.0) {
      if (a > 0.0) { return vec2<f32>(0.0); }
    } else {
      let q = -b - select(-sqrt(discriminant), sqrt(discriminant), b >= 0.0);
      let r0 = min(q / a, c / q);
      let r1 = max(q / a, c / q);
      if (a > 0.0) { lo = max(lo, r0); hi = min(hi, r1); }
      else if (lo < r0) { hi = min(hi, r0); }
      else { lo = max(lo, r1); }
    }
  }
  return vec2<f32>(lo, hi);
}

// One local light's radiance scattered towards the eye, before the medium's tint.
fn local_in(light: LocalLight, p: vec3<f32>, dir: vec3<f32>) -> vec3<f32> {
  let to_light = light.position_range.xyz - p;
  let l = to_light * inverseSqrt(max(dot(to_light, to_light), 1e-4));
  return local_light(light, p) * hg_phase(dot(dir, l), frame.fog_sun.x);
}

// One local light's light arriving at p from its direction (its irradiance there), through its falloff, cone or
// panel, shadow and cookie.
fn local_light(light: LocalLight, p: vec3<f32>) -> vec3<f32> {
  let kind = light.color_kind.w;
  let to_light = light.position_range.xyz - p;
  let d2 = max(dot(to_light, to_light), 1e-4);
  var atten = local_falloff(light, d2);
  let l = to_light * inverseSqrt(d2);
  if (kind < -0.5) {
    // A rect light as a small panel: its area, facing p.
    let side = cross(light.direction_slot.xyz, light.cone.xyz);
    let area = 4.0 * length(side);
    var facing = dot(l, normalize(side));
    if (kind < -1.5) { facing = abs(facing); }
    atten *= area * max(facing, 0.0);
  } else {
    if (kind > 0.5) { atten *= spot_cone(light, l); }
  }
  if (atten <= 0.0) { return vec3<f32>(0.0); }
  atten *= light_visibility(ShadowLight(light, false), p, l, INTEGRATED);
  return light.color_kind.rgb * atten * light_cookie(light, -l);
}

// The cluster's lights scattered towards the eye at p (frag: its pixel),
// the first `most` of them (the cluster keeps the brightest at the camera
// first): every one in the froxel grid, RAYMARCH_LIGHTS in the raymarch.
fn locals_in(p: vec3<f32>, dir: vec3<f32>, frag: vec2<f32>, most: u32, scatter: vec3<f32>, span: vec3<f32>, spots: bool) -> vec3<f32> {
  var sum = vec3<f32>(0.0);
  if (frame.params.z < 0.5) { return sum; }
  let word = cluster_word(cluster_at(frag, p));
  let first = word & 0xffffffu;
  let count = min(word >> 24u, most);
  for (var k = 0u; k < count; k++) {
    let light = light_at(cluster_ref(first + k));
    let kind = light.color_kind.w;
    if (kind > 0.5 && !spots) { continue; }
    var at = p;
    var weight = 1.0;
    var tint = scatter;
    if (kind > 0.5) {
      let interval = spot_span(light, p, dir, span.xy);
      if (interval.y <= interval.x) { continue; }
      at += dir * mix(interval.x, interval.y, span.z);
      weight = (interval.y - interval.x) / (span.y - span.x);
      let along = dot(p - frame.view_pos.xyz, dir);
      let part = vec2<f32>(along) + interval;
      tint = vol_medium(at, dir, vec3<f32>(part, interval.y - interval.x), patches_along(at, dir, part)).scatter;
    }
    sum += tint * weight * local_in(light, at, dir);
  }
  return sum;
}

struct VolOut {
  @builtin(position) pos: vec4<f32>,
};

@vertex
fn vs_volumetric(@builtin(vertex_index) i: u32) -> VolOut {
  var o: VolOut;
  o.pos = fullscreen_clip(i);
  return o;
}

@group(1) @binding(4) var scene_depth: texture_2d<f32>;
fn pixel_depth(frag: vec2<f32>) -> f32 {
  let size = vec2<i32>(textureDimensions(scene_depth));
  let at = clamp(vec2<i32>(frag * vec2<f32>(size) / vol.extent.zw), vec2<i32>(0), size - 1);
  return textureLoad(scene_depth, at, 0).r;
}

fn volume_result(path: vec4<f32>, dir: vec3<f32>, depth: f32) -> vec4<f32> {
  if (VOL_WATER) { return vec4<f32>(exposed(path.rgb), 1.0); }
  var share = 1.0;
  if (is_sky_depth(depth) && frame.fog_color.w > 0.5) { share = sky_share(dir); }
  return vec4<f32>(exposed(path.rgb * share), mix(1.0, path.a, share));
}
