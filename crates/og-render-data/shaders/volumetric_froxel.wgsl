// The froxel grid of volumetric.wgsl (VolumetricMethod::Froxel): inject, integrate, apply; and the light grid
// (froxel_light.rs) the effects read (froxel_light.wgsl).

@group(1) @binding(1) var froxel_out: texture_storage_3d<rgba16float, write>;
@group(1) @binding(7) var froxel_history: texture_3d<f32>;
@group(1) @binding(8) var froxel_hist_sampler: sampler;
// The light grid (froxel_light.rs `LightGrid`): what a medium of unit albedo takes at each froxel, rgb the mean
// radiance of the light from every side and the local lights, a the sun's visibility. Written by `inject_lit`
// (with the fog) or `inject_light` (without it) into `light_out`, blended with `light_history` (last frame's grid).
@group(2) @binding(0) var light_out: texture_storage_3d<rgba16float, write>;
@group(2) @binding(1) var light_history: texture_3d<f32>;

// Temporal froxel injection (Wronski 2014 / Hillaire 2015): 2 stratified
// jittered depth samples per froxel blended via 90% temporal reprojection EMA
// cuts shadow & cluster lookups 4x while converging smoothly across frames.
const INJECT_TAPS: u32 = 2u;

// Interleaved gradient noise (Jimenez 2014) at a froxel, moved by the
// frame's seed (vol.grid.w) so successive frames take other strata.
fn froxel_noise(id: vec3<u32>) -> f32 {
  let p = vec2<f32>(id.xy) + vec2<f32>(IGN_FRAME_SHIFT, PI) * f32(id.z) + vec2<f32>(47.0, 17.0) * vol.grid.w;
  return ign(p);
}

// The current frame's samples of the workgroup's 8x8 froxels ([0] the fog's, [1] the light grid's), shared so
// each froxel's history is variance-clamped against its 3x3 neighbourhood (no shadow or light ghosting trails,
// without an extra pass).
var<workgroup> inject_tile: array<array<vec4<f32>, 2>, 64>;

// The light at p (frag: its pixel) for the light grid and, for a medium scattering `scatter` per metre, what that
// medium scatters of it towards the eye along `dir` (`medium_in` of the fog but for the light from every side).
// `even`: rgb the local lights' mean radiance at p (every light of the cluster, spots too, through its shadow and
// cookie: its irradiance over 4π), a the sun's visibility (its cascades × the clouds' and the puffs' shadow).
struct TapLight {
  fog: vec3<f32>,
  even: vec4<f32>,
};

fn tap_light(p: vec3<f32>, dir: vec3<f32>, frag: vec2<f32>, scatter: vec3<f32>) -> TapLight {
  let l = media_light_dir();
  var sun = cloud_shadow(p) * puff_shadow(p);
  if (frame.light_dir.w > 0.5) { sun *= cascade_occlusion(p, l, 1.0, false); }
  let foggy = scatter.x + scatter.y + scatter.z > 0.0;
  var fog = vec3<f32>(0.0);
  if (foggy) { fog = scatter * media_sun(p, dir, sun); }
  var even = vec3<f32>(0.0);
  if (frame.params.z >= 0.5) {
    let word = cluster_word(cluster_at(frag, p));
    let first = word & 0xffffffu;
    for (var k = 0u; k < (word >> 24u); k++) {
      let light = light_at(cluster_ref(first + k));
      let arriving = local_light(light, p);
      if (max(arriving.r, max(arriving.g, arriving.b)) <= 0.0) { continue; }
      even += arriving;
      // The fog takes the spots on the pixel ray (`spots_in`).
      if (foggy && light.color_kind.w <= 0.5) {
        let to_light = light.position_range.xyz - p;
        let toward = to_light * inverseSqrt(max(dot(to_light, to_light), 1e-4));
        fog += scatter * arriving * hg_phase(dot(dir, toward), frame.fog_sun.x);
      }
    }
  }
  return TapLight(fog, vec4<f32>(even * (0.25 / PI), sun));
}

// A froxel's samples (`inject_at`): the fog's (rgb in-scattered light, a extinction), the light grid's
// (TapLight's `even` with the light from every side added) and the froxel's middle, which reprojects them.
struct Injected {
  fog: vec4<f32>,
  light: vec4<f32>,
  middle: vec3<f32>,
};

// The fog at froxel `id`, and with `light` the light grid there, from the same samples.
fn inject_at(id: vec3<u32>, light: bool) -> Injected {
  let uv = (vec2<f32>(id.xy) + 0.5) / vol.grid.xy;
  let dir = view_ray(uv);
  let stretch = 1.0 / max(dot(dir, frame.view_forward.xyz), 1e-3);
  let jitter = froxel_noise(id);
  // Lateral froxel width for caustic focus filtering (never clamped by ray-axis
  // slice thickness `deep`, which previously blurred underwater light shafts away).
  let across = length(view_ray(uv + vec2<f32>(1.0 / vol.grid.x, 0.0)) - dir);
  let deep = (slice_depth(f32(id.z + 1u) / vol.grid.z) - slice_depth(f32(id.z) / vol.grid.z)) * stretch / f32(INJECT_TAPS);
  // Once a froxel: no patch is as fine as its slices, and the jitter moves it.
  let ends = vec2<f32>(slice_depth(f32(id.z) / vol.grid.z), slice_depth(f32(id.z + 1u) / vol.grid.z)) * stretch;
  let dense = patches_along(frame.view_pos.xyz + dir * mix(ends.x, ends.y, jitter), dir, ends);
  var sigma_sum = 0.0;
  var light_sum = vec3<f32>(0.0);
  var even_albedo = vec3<f32>(0.0);
  var even_sum = vec4<f32>(0.0);
  for (var t = 0u; t < INJECT_TAPS; t++) {
    let f = (f32(id.z) + (f32(t) + jitter) / f32(INJECT_TAPS)) / vol.grid.z;
    let along = slice_depth(f) * stretch;
    let p = frame.view_pos.xyz + dir * along;
    let edges = (vec2<f32>(f32(id.z)) + vec2<f32>(f32(t), f32(t + 1u)) / f32(INJECT_TAPS)) / vol.grid.z;
    let span = vec2<f32>(slice_depth(edges.x), slice_depth(edges.y)) * stretch;
    let m = vol_medium(p, dir, vec3<f32>(span, deep), dense);
    sigma_sum += m.sigma;
    if (light) {
      let lit = tap_light(p, dir, uv * vol.extent.zw, select(vec3<f32>(0.0), m.scatter, m.sigma > 0.0));
      even_sum += lit.even;
      light_sum += lit.fog;
    } else if (m.sigma > 0.0) {
      light_sum += medium_in(p, dir, uv * vol.extent.zw, 0xffffffffu, along * across, m, vec3<f32>(0.0), false);
    }
    if (!VOL_WATER) { even_albedo += m.scatter; }
  }
  let mid_depth = slice_depth((f32(id.z) + 0.5) / vol.grid.z);
  let middle = frame.view_pos.xyz + dir * (mid_depth * stretch);
  // Both global and local media scatter actual environment/probe light.
  // Fog colour is albedo, never an independent source of white radiance.
  var ambient: MediaAmbient;
  if (light || even_albedo.x + even_albedo.y + even_albedo.z > 0.0) {
    ambient = media_ambient(middle, dir);
  }
  light_sum += even_albedo * ambient.fog;
  let n = f32(INJECT_TAPS);
  var fog = vec4<f32>(light_sum / n, sigma_sum / n);
  if (frame.fog_distance.z > frame.fog_distance.y) {
    // A finite-distance clear ramp has unbounded extinction at its end.
    // Store the finite column, not extinction per metre, in the half-float grid.
    fog *= deep * n;
  }
  return Injected(
    finite_half(vec4<f32>(exposed(max(fog.rgb, vec3<f32>(0.0))), max(fog.a, 0.0))),
    finite_half(vec4<f32>(exposed(max(even_sum.rgb / n + ambient.mean, vec3<f32>(0.0))), clamp(even_sum.a / n, 0.0, 1.0))),
    middle,
  );
}

// Where the froxel's middle was in last frame's grid: xyz its coordinates there, w 1 inside it (else 0).
fn froxel_prev(middle: vec3<f32>) -> vec4<f32> {
  let prev_clip = vol.prev_view_proj * vec4<f32>(middle, 1.0);
  if (prev_clip.w <= 1e-4) { return vec4<f32>(0.0); }
  let prev_ndc = prev_clip.xy / prev_clip.w;
  let prev_uv = vec2<f32>(0.5 + 0.5 * prev_ndc.x, 0.5 - 0.5 * prev_ndc.y);
  let prev_z = sqrt(clamp(prev_clip.w / max(vol.temporal.y, 1e-3), 0.0, 1.0));
  let inside = all(prev_uv >= vec2<f32>(0.0)) && all(prev_uv <= vec2<f32>(1.0)) && prev_z > 0.0 && prev_z < 1.0;
  return vec4<f32>(prev_uv, prev_z, select(0.0, 1.0, inside));
}

// Temporal reprojection EMA with neighbourhood variance-box clamping: `sample` (row `row` of the workgroup's tile)
// blended by `weight` with `history` (last frame's grid) at `prev` (froxel_prev), clamped to the box of the 3x3
// froxels about it.
fn froxel_blend(sample: vec4<f32>, weight: f32, prev: vec4<f32>, history: texture_3d<f32>, row: u32, id: vec3<u32>, lid: vec3<u32>) -> vec4<f32> {
  if (weight <= 0.0 || prev.w < 0.5) { return sample; }
  let grid = vec3<u32>(vol.grid.xyz);
  var m1 = vec4<f32>(0.0);
  var m2 = vec4<f32>(0.0);
  var nb_min = sample;
  var nb_max = sample;
  var count = 0.0;
  let lx = i32(lid.x);
  let ly = i32(lid.y);
  for (var dy = -1; dy <= 1; dy++) {
    let ny = clamp(ly + dy, 0, 7);
    let gy = i32(id.y) + (ny - ly);
    if (gy < 0 || gy >= i32(grid.y)) { continue; }
    for (var dx = -1; dx <= 1; dx++) {
      let nx = clamp(lx + dx, 0, 7);
      let gx = i32(id.x) + (nx - lx);
      if (gx < 0 || gx >= i32(grid.x)) { continue; }
      let s_nb = inject_tile[u32(ny) * 8u + u32(nx)][row];
      m1 += s_nb;
      m2 += s_nb * s_nb;
      nb_min = min(nb_min, s_nb);
      nb_max = max(nb_max, s_nb);
      count += 1.0;
    }
  }
  let inv_c = 1.0 / max(count, 1.0);
  let mean = m1 * inv_c;
  let sigma = sqrt(max(m2 * inv_c - mean * mean, vec4<f32>(0.0)));
  // Absolute radiance spans moonless nights and day. A fixed positive
  // padding lets a vanished light survive throughout a dark fog bank.
  let pad = sigma * 1.75;
  let lo = max(nb_min, mean - pad);
  let hi = min(nb_max, mean + pad);
  let raw_hist = textureSampleLevel(history, froxel_hist_sampler, prev.xyz, 0.0);
  let rescaled = finite_half(vec4<f32>(raw_hist.rgb * (frame.exposure.x * frame.exposure.z), raw_hist.a));
  let hist = clamp(rescaled, lo, hi);
  return mix(sample, hist, weight);
}

// The fog's grid (the water's under it).
@compute @workgroup_size(8, 8, 1)
fn inject(
  @builtin(global_invocation_id) id: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>,
) {
  let grid = vec3<u32>(vol.grid.xyz);
  let inside = id.x < grid.x && id.y < grid.y && id.z < grid.z;
  var s = Injected(vec4<f32>(0.0), vec4<f32>(0.0), vec3<f32>(0.0));
  if (inside) { s = inject_at(id, false); }
  inject_tile[lid.y * 8u + lid.x][0] = s.fog;
  workgroupBarrier();
  if (!inside) { return; }
  textureStore(froxel_out, id, froxel_blend(s.fog, vol.temporal.x, froxel_prev(s.middle), froxel_history, 0u, id, lid));
}

// The fog's grid and the light grid, from the same samples.
@compute @workgroup_size(8, 8, 1)
fn inject_lit(
  @builtin(global_invocation_id) id: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>,
) {
  let grid = vec3<u32>(vol.grid.xyz);
  let inside = id.x < grid.x && id.y < grid.y && id.z < grid.z;
  var s = Injected(vec4<f32>(0.0), vec4<f32>(0.0), vec3<f32>(0.0));
  if (inside) { s = inject_at(id, true); }
  inject_tile[lid.y * 8u + lid.x] = array<vec4<f32>, 2>(s.fog, s.light);
  workgroupBarrier();
  if (!inside) { return; }
  let prev = froxel_prev(s.middle);
  textureStore(froxel_out, id, froxel_blend(s.fog, vol.temporal.x, prev, froxel_history, 0u, id, lid));
  textureStore(light_out, id, froxel_blend(s.light, vol.temporal.w, prev, light_history, 1u, id, lid));
}

// The light grid alone (no fog drawn): one sample a froxel, jittered in depth, its history doing the rest.
@compute @workgroup_size(8, 8, 1)
fn inject_light(
  @builtin(global_invocation_id) id: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>,
) {
  let grid = vec3<u32>(vol.grid.xyz);
  let inside = id.x < grid.x && id.y < grid.y && id.z < grid.z;
  var light = vec4<f32>(0.0);
  var middle = vec3<f32>(0.0);
  if (inside) {
    let uv = (vec2<f32>(id.xy) + 0.5) / vol.grid.xy;
    let dir = view_ray(uv);
    let stretch = 1.0 / max(dot(dir, frame.view_forward.xyz), 1e-3);
    let p = frame.view_pos.xyz + dir * (slice_depth((f32(id.z) + froxel_noise(id)) / vol.grid.z) * stretch);
    middle = frame.view_pos.xyz + dir * (slice_depth((f32(id.z) + 0.5) / vol.grid.z) * stretch);
    let lit = tap_light(p, dir, uv * vol.extent.zw, vec3<f32>(0.0));
    light = finite_half(vec4<f32>(exposed(max(lit.even.rgb + media_ambient(middle, dir).mean, vec3<f32>(0.0))), clamp(lit.even.a, 0.0, 1.0)));
  }
  inject_tile[lid.y * 8u + lid.x][1] = light;
  workgroupBarrier();
  if (!inside) { return; }
  textureStore(light_out, id, froxel_blend(light, vol.temporal.w, froxel_prev(middle), light_history, 1u, id, lid));
}

@group(1) @binding(2) var froxel_in: texture_3d<f32>;
@group(1) @binding(3) var froxel_sum: texture_storage_3d<rgba16float, write>;

@compute @workgroup_size(8, 8, 1)
fn integrate(@builtin(global_invocation_id) id: vec3<u32>) {
  let grid = vec3<u32>(vol.grid.xyz);
  if (id.x >= grid.x || id.y >= grid.y) { return; }
  let uv = (vec2<f32>(id.xy) + 0.5) / vol.grid.xy;
  let stretch = 1.0 / max(dot(view_ray(uv), frame.view_forward.xyz), 1e-3);
  var acc = vec3<f32>(0.0);
  var transmittance = 1.0;
  var near = 0.0;
  for (var z = 0u; z < grid.z; z++) {
    let far = slice_depth(f32(z + 1u) / vol.grid.z);
    let thick = (far - near) * stretch;
    near = far;
    let s = textureLoad(froxel_in, vec3<i32>(vec3<u32>(id.xy, z)), 0);
    var tr = exp(-s.a * thick);
    if (frame.fog_distance.z > frame.fog_distance.y) {
      tr = exp(-s.a);
      acc += transmittance * s.rgb * select(1.0, (1.0 - tr) / s.a, s.a > 1e-5);
    } else {
      acc += transmittance * s.rgb * select(thick, (1.0 - tr) / s.a, s.a > 1e-5);
    }
    transmittance *= tr;
    textureStore(froxel_sum, vec3<u32>(id.xy, z), finite_half(vec4<f32>(max(acc, vec3<f32>(0.0)), clamp(transmittance, 0.0, 1.0))));
  }
}

@group(1) @binding(5) var froxel_tex: texture_3d<f32>;
@group(1) @binding(6) var froxel_sampler: sampler;

fn froxel_at(uv: vec2<f32>, d: f32) -> vec4<f32> {
  let v = volume_path(froxel_tex, froxel_sampler, uv, d, vol.extent.x, vol.grid.z);
  return vec4<f32>(unexposed(v.rgb), v.a);
}

// Samples each spot's light takes along a pixel ray (`spots_in`): equi-angular
// stratified + temporally IGN-jittered, so 8 taps reconstruct spot cones cleanly.
const SPOT_TAPS: u32 = 8u;

// Each spot's light scattered towards the eye along the pixel ray, inside
// its finite cone only: a cone can be narrower than a froxel, so neither a
// centre ray nor the grid can draw its silhouette. The grid supplies the
// extinction; no spot light is stored in it.
//
// The samples are equi-angular in the light's view of the ray (Kulla and
// Fajardo, "Importance Sampling Techniques for Path Tracing in Participating
// Media", EGSR 2012): their density along the ray follows the inverse square
// of the distance to the light, which its falloff divides out, so a few
// samples where the light is near do what many evenly spread ones did. The
// shadow, cone, cookie and medium vary along the ray; the samples are
// stratified in angle, jittered per pixel and per frame.
fn spot_light_index(k: u32) -> u32 {
  let word_idx = k >> 2u;
  let word = vol.spot_indices[word_idx >> 2u][word_idx & 3u];
  return (word >> ((k & 3u) * 8u)) & 0xffu;
}

fn spots_in(uv: vec2<f32>, d: f32) -> vec3<f32> {
  var sum = vec3<f32>(0.0);
  let spot_count = u32(vol.temporal.z + 0.5);
  if (frame.params.z < 0.5 || spot_count == 0u) { return sum; }
  let dir = view_ray(uv);
  let forward = max(dot(dir, frame.view_forward.xyz), 1e-3);
  let jitter = ign(uv * vol.extent.zw + vec2<f32>(47.0, 17.0) * vol.grid.w);
  for (var si = 0u; si < spot_count; si++) {
    let i = spot_light_index(si);
    let light = light_at(i);
    if (light.color_kind.w < 0.5) { continue; }
    let span = lamp_span(light, frame.view_pos.xyz, dir, vec2<f32>(0.0, d / forward));
    if (span.y <= span.x) { continue; }
    // The ray's nearest approach to the light (at `mid`, `reach` from it)
    // and the angles the span's ends make there.
    let to_light = light.position_range.xyz - frame.view_pos.xyz;
    let mid = dot(to_light, dir);
    let reach = max(length(to_light - dir * mid), 1e-4);
    let a0 = atan2(span.x - mid, reach);
    let a1 = atan2(span.y - mid, reach);
    // A sample's share of the span: 1 / (SPOT_TAPS pdf), the pdf being
    // reach / ((a1 - a0) (reach^2 + (s - mid)^2)).
    let share = (a1 - a0) / (reach * f32(SPOT_TAPS));
    // The cluster's light cap and selection, as the lit pass's: a sample in
    // the cluster of the one before keeps its answer.
    var cluster = 0xffffffffu;
    var present = false;
    for (var t = 0u; t < SPOT_TAPS; t++) {
      let along = mid + reach * tan(mix(a0, a1, (f32(t) + jitter) / f32(SPOT_TAPS)));
      let p = frame.view_pos.xyz + dir * along;
      let here = cluster_at(uv * vol.extent.zw, p);
      if (here != cluster) {
        cluster = here;
        let word = cluster_word(here);
        let first = word & 0xffffffu;
        present = false;
        for (var k = 0u; k < (word >> 24u); k++) {
          if (cluster_ref(first + k) == i) { present = true; break; }
        }
      }
      if (!present) { continue; }
      let angles = mix(vec2<f32>(a0), vec2<f32>(a1), vec2<f32>(f32(t), f32(t + 1u)) / f32(SPOT_TAPS));
      var edges = clamp(vec2<f32>(mid) + reach * tan(angles), vec2<f32>(span.x), vec2<f32>(span.y));
      if (t == 0u) { edges.x = span.x; }
      if (t + 1u == SPOT_TAPS) { edges.y = span.y; }
      let m = vol_medium(p, dir, vec3<f32>(edges, edges.y - edges.x), patches_along(p, dir, edges));
      if (m.sigma <= 0.0) { continue; }
      let off = along - mid;
      let trans = froxel_at(uv, along * forward).a;
      sum += trans * share * (reach * reach + off * off) * m.scatter * local_in(light, p, dir);
    }
  }
  return sum;
}

@fragment
fn fs_froxel(in: VolOut) -> @location(0) vec4<f32> {
  let depth = pixel_depth(in.pos.xy);
  let d = min(depth, vol.extent.x);
  let uv = in.pos.xy / vol.extent.zw;
  var o = froxel_at(uv, d);
  var lamps: vec3<f32>;
  if (VOL_WATER) { lamps = lamps_in(uv, depth); } else { lamps = spots_in(uv, d); }
  o = vec4<f32>(o.rgb + lamps, o.a);
  return volume_result(o, view_ray(uv), depth);
}
