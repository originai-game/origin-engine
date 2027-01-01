// The probe GI's blend (gi_probes.rs), after gi_common.wgsl: one workgroup
// a probe of this frame's slice, gathering its rays (gi_trace.wgsl) into
// its record in the field's buffer and its tile of the moments atlas.
// After Wicked Engine's ddgi_updateCS.hlsl (MIT, third_party/wicked-ddgi):
// - its radiance on a GI_RADIANCE² octahedral map, each texel filtered in
//   time by the multiscale mean estimator (below), then projected onto the
//   first-order harmonics the lit passes read, as irradiance over π;
// - its distance moments on a GI_MOMENTS² map, blended in time in the
//   moments' history (this pass's alone) and written to its tile with
//   the tile's folded border;
// - its relocation off the surfaces nearest it, and whether it lies inside
//   geometry (most rays hit back faces: then the lit passes leave it out).

struct GiParams {
  rotation: mat3x3<f32>,
  grid0: vec4<f32>,
  grid1: vec4<f32>,
  slice: vec4<u32>,
  trace: vec4<f32>,
  blend: vec4<f32>,
  misc: vec4<u32>,
  // x: the entry's first visibility tile (its first probe's; field.rs).
  tiles: vec4<u32>,
};

@group(0) @binding(0) var<storage, read> gi_rays: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read_write> probes: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> estimator: array<vec4<f32>>;
@group(0) @binding(3) var<uniform> gi_params: array<GiParams, GI_SLICES>;
// The moments in time, GI_MOMENTS² a probe by tile, and the atlas the lit
// passes read them from (field_moments.rs).
@group(0) @binding(4) var<storage, read_write> moments_history: array<vec2<f32>>;
@group(0) @binding(5) var moments_out: texture_storage_2d_array<rgba16float, write>;
@group(0) @binding(6) var<storage, read> gi_slots: array<u32>;

// The slice of the workgroup's probe.
var<private> gi_slice: u32;

// A thread a distance texel.
const THREADS: u32 = 64u;
const DEPTH_TEXELS: u32 = 64u;
// The tile's border texels.
const BORDER: u32 = 36u;
const TEXELS: u32 = 36u;
// The estimator's vec4 a radiance texel.
const WORDS: u32 = 3u;
// Back faces on more than this share of a probe's rays: it is inside.
const INSIDE: f32 = 0.25;
// How far a probe keeps from surfaces, as a share of the maps' range
// (Wicked's DDGI_KEEP_DISTANCE).
const KEEP: f32 = 0.1;

var<workgroup> cache: array<vec4<f32>, THREADS>;
var<workgroup> cache_dir: array<vec3<f32>, THREADS>;
var<workgroup> radiance: array<vec3<f32>, TEXELS>;
var<workgroup> depth: array<vec2<f32>, DEPTH_TEXELS>;
var<workgroup> reloc_push: array<vec3<f32>, THREADS>;
var<workgroup> reloc_backs: array<u32, THREADS>;
var<workgroup> reloc_nearest: array<vec4<f32>, THREADS>;

// Fast c^50 with early-out: 0.8317^50 < 1e-4, skipping ~91% of rays without
// transcendental pow() and computing the remaining ~9% in 6 multiplies.
fn gi_pow50(c: f32) -> f32 {
  if (c <= 0.8317) { return 0.0; }
  let c2 = c * c;
  let c4 = c2 * c2;
  let c8 = c4 * c4;
  let c16 = c8 * c8;
  let c32 = c16 * c16;
  return c32 * c16 * c2;
}

// What the estimator keeps of a texel.
struct Estimate {
  mean: vec3<f32>,
  short_mean: vec3<f32>,
  vbbr: f32,
  variance: vec3<f32>,
  inconsistency: f32,
};

fn load_estimate(at: u32) -> Estimate {
  let a = estimator[at];
  let b = estimator[at + 1u];
  let c = estimator[at + 2u];
  var s: Estimate;
  s.mean = a.xyz;
  s.short_mean = b.xyz;
  s.variance = c.xyz;
  s.vbbr = a.w;
  s.inconsistency = b.w;
  return s;
}

fn store_estimate(at: u32, s: Estimate) {
  estimator[at] = vec4<f32>(s.mean, s.vbbr);
  estimator[at + 1u] = vec4<f32>(s.short_mean, s.inconsistency);
  // w: how much of what it knows still holds (cs_blend `known`).
  estimator[at + 2u] = vec4<f32>(s.variance, 1.0);
}

// The multiscale mean estimator (Tomasz Stachowiak, kajiya, 2022; as
// Wicked's MultiscaleMeanEstimator): a short and a long running mean with
// a variance, the long one catching up fast when the two disagree beyond
// the noise (a light switched on) and slowly while they agree.
fn estimate(y_in: vec3<f32>, s_in: Estimate, short_blend: f32) -> Estimate {
  var s = s_in;
  var y = y_in;
  // Keep the noise floor in the probe's light units. A fixed variance
  // of 1e-5 dwarfs a moonlit scene and freezes the old bright mean.
  let level = max(max(luma(s.short_mean), 0.01 * luma(y)), 1e-15);
  let floor_var = vec3<f32>(1e-5 * level * level);
  // Fireflies held down.
  {
    let dev = sqrt(max(floor_var, s.variance));
    let high = 0.1 * level + s.short_mean + dev * 8.0;
    y -= max(vec3<f32>(0.0), y - high);
  }
  // Clip only what reaches the long mean. Learning the noise envelope
  // from clipped samples keeps a dark texel blind to repeated light
  // through a small opening, even after the field has settled.
  let delta = y_in - s.short_mean;
  s.short_mean = mix(s.short_mean, y_in, short_blend);
  let delta2 = y_in - s.short_mean;
  // A longer window than the short mean's, so the variance is not biased
  // down as the short mean settles.
  s.variance = mix(s.variance, delta * delta2, short_blend * 0.5);
  let dev = sqrt(max(floor_var, s.variance));
  let short_diff = s.mean - s.short_mean;
  let relative = luma(abs(short_diff) / dev);
  s.inconsistency = mix(s.inconsistency, relative, 0.08);
  let reduction = clamp(luma(0.5 * s.short_mean / dev), 1.0 / 32.0, 1.0);
  var catch_up = clamp(smoothstep(0.0, 1.0, relative * max(0.02, s.inconsistency - 0.2)), 1.0 / 256.0, 1.0);
  catch_up *= s.vbbr;
  s.vbbr = mix(s.vbbr, reduction, 0.1);
  let share = gi_params[gi_slice].blend.w;
  // A light that changed is followed whatever the noise.
  let least = bitcast<f32>(gi_params[gi_slice].slice.z);
  s.mean = mix(s.mean, y, select(clamp(catch_up, least, 1.0), share, share > 0.0));
  return s;
}

// Distance texel `t` of the probe whose history starts at `at`: its
// rays' normalized moments blended into what it held.
fn blend_depth(at: u32, t: u32, moments: vec2<f32>, weight: f32, restart: bool) -> vec2<f32> {
  let old = select(moments_history[at + t], vec2<f32>(0.0), restart);
  var m = select(old, moments / max(weight, 1e-6), weight > 1e-4);
  let share = gi_params[gi_slice].blend.w;
  if (!restart) { m = mix(old, m, select(gi_params[gi_slice].blend.z, share, share > 0.0)); }
  moments_history[at + t] = m;
  return m;
}

// Writes the moments of texel `t` (0..GI_MOMENTS², or one of the border's
// BORDER past them) of tile `tile`: the border texel repeats the one the
// octahedron's fold puts there (gi_oct_wrap).
fn write_moments(tile: u32, t: u32) {
  let o = gi_tile_origin(tile);
  let n = i32(GI_MOMENTS);
  var at: vec2<i32>;
  if (t < DEPTH_TEXELS) {
    at = vec2<i32>(i32(t % GI_MOMENTS), i32(t / GI_MOMENTS));
  } else {
    // The ring of the tile's 10 × 10 texels round the map, as -1..8.
    let b = t - DEPTH_TEXELS;
    let side = n + 2;
    if (b < u32(side)) {
      at = vec2<i32>(i32(b) - 1, -1);
    } else if (b < 2u * u32(side)) {
      at = vec2<i32>(i32(b) - side - 1, n);
    } else if (b < 2u * u32(side) + u32(n)) {
      at = vec2<i32>(-1, i32(b) - 2 * side);
    } else {
      at = vec2<i32>(n, i32(b) - 2 * side - n);
    }
  }
  let src = gi_oct_wrap(at, n);
  let m = depth[u32(src.y) * GI_MOMENTS + u32(src.x)];
  textureStore(moments_out, vec2<i32>(o.xy) + at + vec2<i32>(1), i32(o.z), vec4<f32>(m, 0.0, 0.0));
}

@compute @workgroup_size(THREADS)
fn cs_blend(@builtin(local_invocation_index) t: u32, @builtin(workgroup_id) group: vec3<u32>) {
  let k = group.x;
  // Read by the loop's bound from here, not from gi_slice: a browser takes
  // any private variable for one that differs from thread to thread, and
  // refuses a barrier in a loop bounded by it.
  let slice = gi_slots[k] >> 24u;
  gi_slice = slice;
  let rays = gi_params[slice].slice.y;
  let flat = gi_slots[k] & 0xffffffu;
  let counts = vec3<i32>(gi_params[gi_slice].grid1.xyz);
  let slot = vec3<i32>(i32(flat) % counts.x, (i32(flat) / counts.x) % counts.y, i32(flat) / (counts.x * counts.y));
  let start = vec3<i32>(gi_params[gi_slice].grid0.xyz);
  let w = start + (((slot - gi_slot(start, counts)) % counts) + counts) % counts;
  let key = gi_key(w, counts);
  let at = u32(gi_params[gi_slice].grid1.w) + flat * GI_RECORD;
  let tile = gi_params[gi_slice].tiles.x + flat;
  let state = probes[at];
  let fresh = abs(state.w) != key;
  // It cast the fixed rays alone (gi_trace.wgsl).
  let asleep = state.w == -key;
  // Inside geometry a probe sees the dark in there, so it learns nothing:
  // its light and distances wait for it to come out. One that has not been
  // outside starts them from the first update that finds it there. One a
  // passing object swept over goes on with what it knew: started again, it
  // would take the dark under the object for its light, and hold it for as
  // long as the estimator takes to catch up. What the light changed in the
  // meantime, it knows no more.
  let first_word = gi_params[gi_slice].misc.z + flat * TEXELS * WORDS;
  let known = select(estimator[first_word + 2u].w, 0.0, fresh);
  let restart = known < 0.5;
  let range = gi_params[gi_slice].blend.x;
  let inv_range = 1.0 / max(range, 1e-4);
  let keep = range * KEEP;
  let first_ray = k * rays;
  let sent = select(rays, GI_FIXED_RAYS, asleep);

  // This thread's distance texel, and its radiance texel for the first
  // 36.
  let dt = vec2<f32>(f32(t % GI_MOMENTS), f32(t / GI_MOMENTS));
  let depth_dir = oct_decode((dt + 0.5) / f32(GI_MOMENTS) * 2.0 - 1.0);
  var radiance_dir = vec3<f32>(0.0);
  if (t < TEXELS) {
    let rt = vec2<f32>(f32(t % GI_RADIANCE), f32(t / GI_RADIANCE));
    radiance_dir = oct_decode((rt + 0.5) / f32(GI_RADIANCE) * 2.0 - 1.0);
  }
  var moments = vec2<f32>(0.0);
  var moment_weight = 0.0;
  var light = vec3<f32>(0.0);
  var light_weight = 0.0;
  // Per-thread relocation accumulation while loading rays into shared cache,
  // avoiding a second global-memory pass and recomputing gi_ray_dir on lane 0.
  var local_push = vec3<f32>(0.0);
  var local_backs = 0u;
  var local_nearest = vec4<f32>(0.0, 0.0, 0.0, 3.4e38);
  for (var base = 0u; base < rays; base += THREADS) {
    let n = min(THREADS, max(sent, base) - base);
    if (t < n) {
      let loaded = gi_rays[first_ray + base + t];
      let dir = gi_ray_dir(base + t, rays, gi_params[gi_slice].rotation);
      cache[t] = loaded;
      cache_dir[t] = dir;
      if (base + t < GI_FIXED_RAYS) {
        if (loaded.w < 0.0) {
          local_backs += 1u;
          if (-loaded.w < local_nearest.w) { local_nearest = vec4<f32>(dir, -loaded.w); }
        } else if (loaded.w < keep) {
          local_push -= dir * (keep - loaded.w);
        }
      }
    }
    workgroupBarrier();
    for (var r = 0u; r < n; r++) {
      let ray = cache[r];
      let dir = cache_dir[r];
      // A back face counts as nearer than it is, so light from inside a
      // wall does not get through (Wicked's 0.9); normalized to [0, 1] by range.
      let dist = min(select(ray.w, -ray.w * 0.9, ray.w < 0.0) * inv_range, 1.0);
      let wd = gi_pow50(dot(depth_dir, dir));
      if (wd > 1e-4) {
        moments += vec2<f32>(dist, dist * dist) * wd;
        moment_weight += wd;
      }
      // Only the rays that turn: a small lamp one of the others met would
      // light its probe in every update, as if it filled that ray's share of
      // the sphere. One just out of geometry has no others yet.
      if (t < TEXELS && (asleep || base + r >= GI_FIXED_RAYS)) {
        let cr = max(dot(radiance_dir, dir), 0.0);
        let wr = cr * cr * cr * cr;
        if (wr > 1e-4) {
          light += ray.rgb * wr;
          light_weight += wr;
        }
      }
    }
    workgroupBarrier();
  }

  // Publish per-thread relocation sums before the shared barrier below.
  reloc_push[t] = local_push;
  reloc_backs[t] = local_backs;
  reloc_nearest[t] = local_nearest;

  // Radiance: the estimator, then the harmonics.
  let word = gi_params[gi_slice].misc.z + (flat * TEXELS + t) * WORDS;
  var s: Estimate;
  var y = vec3<f32>(0.0);
  if (t < TEXELS) {
    s = load_estimate(word);
    let prev = select(s.mean, vec3<f32>(0.0), restart);
    y = select(prev, light / max(light_weight, 1e-6), light_weight > 1e-4);
    let now = luma(y);
    let old = luma(prev);
    cache[t].x = select(0.0, 1.0, now > 4.0 * old + 1e-15);
  }
  workgroupBarrier();
  if (t == 0u) {
    // One bright direction may be a firefly. A common rise across the
    // sphere is new illumination; yesterday's noise envelope is no bound
    // on this update. Distance and relocation history stay valid. A common
    // fall goes through the estimator: it may be an object passing over,
    // and half the sphere, the ground under it, is slow to rise again.
    var votes = 0.0;
    for (var i = 0u; i < TEXELS; i++) { votes += cache[i].x; }
    var backs = 0u;
    for (var i = 0u; i < min(rays, THREADS); i++) { backs += reloc_backs[i]; }
    let inside = f32(backs) > INSIDE * f32(min(rays, GI_FIXED_RAYS));
    cache[0] = vec4<f32>(votes, select(0.0, 1.0, inside), 0.0, 0.0);
  }
  workgroupBarrier();
  let inside = cache[0].y > 0.5;
  // Lit from nothing within one frame, each bounce stands for those before it,
  // averaged with them: what comes in at a small window is few of its rays.
  let jump = bitcast<f32>(gi_params[gi_slice].slice.w);
  let anew = restart || jump > 0.0 || cache[0].x >= 0.75 * f32(TEXELS);
  // One that comes out learns from the next update, which casts all its rays,
  // and shows until then what little it sees, if that is news, or what it knew.
  let blind = inside || (asleep && !restart);
  if (t < TEXELS && (inside || asleep)) {
    radiance[t] = select(s.mean, vec3<f32>(0.0), restart);
    if (!inside && anew) { radiance[t] = y; }
    if (t == 0u) { estimator[word + 2u].w = known * (1.0 - bitcast<f32>(gi_params[gi_slice].slice.z)); }
  } else if (t < TEXELS) {
    if (anew) {
      if (jump > 0.0 && !restart) { y = mix(s.mean, y, jump); }
      s.mean = y;
      s.short_mean = y;
      s.variance = vec3<f32>(0.0);
      s.vbbr = 1.0;
      s.inconsistency = 1.0;
    } else {
      s = estimate(y, s, gi_params[gi_slice].blend.y);
    }
    store_estimate(word, s);
    radiance[t] = s.mean;
  }

  // Distances: blended in time, then the tile with its border.
  if (!blind) {
    depth[t] = blend_depth(tile * DEPTH_TEXELS, t, moments, moment_weight, restart);
    // So few rays leave gaps, and what none looked at hides nothing.
    if (asleep && moment_weight <= 1e-4) { depth[t] = vec2<f32>(1.0); }
  }
  workgroupBarrier();
  if (!blind) {
    write_moments(tile, t);
    if (t < BORDER) { write_moments(tile, DEPTH_TEXELS + t); }
  }

  if (t == 0u) {
    // The harmonics: weight each octahedral texel by its spherical solid-angle
    // Jacobian dOmega/duv ~ |u|^(-3) where u is the unnormalized octahedral
    // point, eliminating corner-vs-pole solid-angle bias.
    var sh = array<vec4<f32>, 3>(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0));
    var w_sum = 0.0;
    var squares = vec3<f32>(0.0);
    for (var i = 0u; i < TEXELS; i++) {
      let p = vec2<f32>(f32(i % GI_RADIANCE), f32(i / GI_RADIANCE));
      let e = (p + 0.5) / f32(GI_RADIANCE) * 2.0 - 1.0;
      var u = vec3<f32>(e.x, e.y, 1.0 - abs(e.x) - abs(e.y));
      if (u.z < 0.0) {
        let ox = (1.0 - abs(u.y)) * select(-1.0, 1.0, u.x >= 0.0);
        let oy = (1.0 - abs(u.x)) * select(-1.0, 1.0, u.y >= 0.0);
        u = vec3<f32>(ox, oy, u.z);
      }
      let len2 = max(dot(u, u), 1e-6);
      let inv_len = inverseSqrt(len2);
      let d = u * inv_len;
      let w = inv_len * inv_len * inv_len;
      w_sum += w;
      squares += d * d * w;
      let basis = vec4<f32>(d * 2.0, 1.0) * w;
      sh[0] += basis * radiance[i].r;
      sh[1] += basis * radiance[i].g;
      sh[2] += basis * radiance[i].b;
    }
    let inv_w = 1.0 / max(w_sum, 1e-6);
    for (var c = 0u; c < 3u; c++) {
      sh[c] *= inv_w;
      // Undo cos^4 filter attenuation (5/6) on band 1, and what so few
      // texels make of a third along each axis (the map's own pole 4% too
      // much, the others 3% too little: an open sky's ground was darker).
      sh[c] = vec4<f32>(sh[c].xyz * (0.4 * w_sum / squares), sh[c].w);
      let band = length(sh[c].xyz);
      let keep_sh = select(1.0, max(sh[c].w, 0.0) / band, band > max(sh[c].w, 0.0));
      probes[at + GI_SH_AT + c] = vec4<f32>(sh[c].xyz * keep_sh, max(sh[c].w, 0.0));
    }

    // Relocation (Wicked's, and RTXGI's classification): reduce per-thread
    // shared-memory summaries gathered during ray loading.
    let spacing = gi_params[gi_slice].grid0.w;
    var push = vec3<f32>(0.0);
    var nearest_back = vec4<f32>(0.0, 0.0, 0.0, 3.4e38);
    let lanes = min(rays, THREADS);
    for (var i = 0u; i < lanes; i++) {
      push += reloc_push[i];
      let nb = reloc_nearest[i];
      if (nb.w < nearest_back.w) { nearest_back = nb; }
    }
    var offset = select(state.xyz * spacing, vec3<f32>(0.0), fresh);
    // Out of a surface's way it drifts back to its rest (the push is the
    // offset its rays ask for from where it is, so it settles where they
    // stop asking).
    if (inside) {
      offset = mix(offset, offset + nearest_back.xyz * (nearest_back.w + keep), 0.25);
    } else {
      offset = mix(offset, offset + push, 0.05) * 0.99;
    }
    offset = clamp(offset, vec3<f32>(-0.45 * spacing), vec3<f32>(0.45 * spacing)) / spacing;
    probes[at] = vec4<f32>(offset, select(key, -key, inside));
  }
}
