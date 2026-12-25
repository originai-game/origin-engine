// The probe GI's trace (gi_probes.rs), after the frame group (frame.wgsl,
// gi_common.wgsl, gi_probes.wgsl) and the light tables (clusters.rs): one
// thread a ray, each probe of this frame's slice of a cascade casting
// slice.y rays into the traced scene (gi_scene.rs) and writing what it
// found to the ray buffer: the radiance coming back along it and how far it
// went (negative on a back face, GI_MISS past everything). After Wicked
// Engine's ddgi_raytraceCS.hlsl (MIT, third_party/wicked-ddgi): the sky
// where a ray leaves the scene; where it hits, the sun and one local light
// picked at random (times their count), each behind a shadow ray, the
// probes' own light (the bounces before) and the surface's emission.

struct GiParams {
  rotation: mat3x3<f32>,
  // xyz: the cascade's first cell, w: its spacing.
  grid0: vec4<f32>,
  // xyz: its probes along x, y, z; w: its first probe's vec4.
  grid1: vec4<f32>,
  // x: the probes this frame updates over every slice, y: rays per probe.
  slice: vec4<u32>,
  // x: the top level's root, y: instances, z: the bounce's scale,
  // w: how far a ray goes.
  trace: vec4<f32>,
  // x: the distance maps' range, y: the radiance's short window blend,
  // z: the distance maps' blend, w: in a capture this update's share of
  // its mean, else 0.
  blend: vec4<f32>,
  // x: the frame, z: its first estimator word, w: local lights in the frame.
  misc: vec4<u32>,
  // x: the entry's first visibility tile (gi_blend.wgsl).
  tiles: vec4<u32>,
};

@group(1) @binding(0) var<storage, read> gi_bvh: array<vec4<f32>>;
@group(1) @binding(1) var<storage, read_write> gi_rays: array<vec4<f32>>;
@group(1) @binding(2) var<uniform> gi_params: array<GiParams, GI_SLICES>;
// The probes this frame updates, slice after slice: the slot in the low 24
// bits, the slice over them. One dispatch traces them all: a dispatch waits
// for the last ray of the one before it.
@group(1) @binding(3) var<storage, read> gi_slots: array<u32>;
// EXPERIMENT. The surface cells: GI_CELL vec4 each, and their keys.
//   0: irradiance over pi, updates taken; 1: position, frame last met; 2: normal, 0
@group(1) @binding(4) var<storage, read_write> cells: array<vec4<f32>>;
@group(1) @binding(5) var<storage, read_write> cell_keys: array<atomic<u32>>;
const CELLS: u32 = 65536u;
const CELL_WAYS: u32 = 8u;
const GI_CELL: u32 = 3u;
const CELL_MEMORY: f32 = 64.0;
var<private> gi_direct_only: bool = false;

// The slice of the probe a thread traces for.
var<private> gi_slice: u32;

const GI_MISS: f32 = 1.0e9;
// Shared TLAS + BLAS traversal stack (`TLAS_MAX_DEPTH + BLAS_MAX_DEPTH = 20 + 20 = 40`).
const GI_STACK: u32 = 40u;

struct GiHit {
  t: f32,
  // The instance record's first vec4 (0: none).
  record: u32,
  // The triangle's face normal in the instance's space (unnormalised).
  normal: vec3<f32>,
  color: vec3f,
  tri: u32,
  uv: vec2f,
  // Spectral visibility along a shadow segment, independent of hit order.
  visibility: vec3f,
};

fn gi_safe_inverse(d: vec3<f32>) -> vec3<f32> {
  let s = select(vec3<f32>(1.0), vec3<f32>(-1.0), d < vec3<f32>(0.0));
  return 1.0 / select(d, s * 1e-12, abs(d) < vec3<f32>(1e-12));
}

// The entry distance of the ray into node `n`'s box, or a miss (> t_max).
fn gi_box(n: u32, o: vec3<f32>, inv: vec3<f32>, t_max: f32) -> f32 {
  let a = (gi_bvh[n].xyz - o) * inv;
  let b = (gi_bvh[n + 1u].xyz - o) * inv;
  let t0 = max(max(min(a.x, b.x), min(a.y, b.y)), max(min(a.z, b.z), 0.0));
  let t1 = min(min(max(a.x, b.x), max(a.y, b.y)), min(max(a.z, b.z), t_max));
  return select(GI_MISS * 2.0, t0, t0 <= t1);
}

// Möller and Trumbore's test of triangle `at` (both faces): its distance,
// or a miss. A ray starting on the triangle's plane hits it at 0 when it
// heads into its front face: a probe on a surface's plane (a floor at y 0
// is on a probe plane) sees that surface at no distance below it, so the
// relocation pushes it off, instead of looking through it into the dark
// below; its rays leaving the front face see what lies above.
fn gi_triangle(at: u32, o: vec3<f32>, d: vec3<f32>) -> vec3f {
  let v0 = gi_bvh[at].xyz;
  let e1 = gi_bvh[at + 1u].xyz - v0;
  let e2 = gi_bvh[at + 2u].xyz - v0;
  let p = cross(d, e2);
  let det = dot(e1, p);
  if (abs(det) < 1e-12) { return vec3f(GI_MISS * 2.0); }
  let inv = 1.0 / det;
  let s = o - v0;
  let u = dot(s, p) * inv;
  let q = cross(s, e1);
  let v = dot(d, q) * inv;
  let t = dot(e2, q) * inv;
  let valid = u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (t > 0.0 || (t == 0.0 && det > 0.0));
  return vec3f(select(GI_MISS * 2.0, t, valid), u, v);
}

fn gi_color(at: u32) -> vec3f {
  let encoded = unpack4x8unorm(u32(gi_bvh[at].w)).rgb;
  return encoded * encoded;
}

// The first hit along the ray from `o` along unit `d` within `t_max`; with
// `shadow`, accumulate thin sheets until an opaque hit. Both levels share one unified stack of
// absolute vec4 links (TLAS in `[0, sp)`, BLAS in `[sp, ip)`), cutting
// per-thread private stack memory nearly in half.
fn gi_trace(o: vec3<f32>, d: vec3<f32>, t_max: f32, shadow: bool) -> GiHit {
  var best: GiHit;
  best.t = t_max;
  best.record = 0u;
  best.normal = vec3<f32>(0.0, 1.0, 0.0);
  best.visibility = vec3f(1.0);
  if (gi_params[gi_slice].trace.y < 0.5) { return best; }
  let inv = gi_safe_inverse(d);
  var stack: array<u32, GI_STACK>;
  var stack_t: array<f32, GI_STACK>;
  let root = bitcast<u32>(gi_params[gi_slice].trace.x);
  let t_root = gi_box(root, o, inv, best.t);
  var sp = 0u;
  var n = root;
  var has_n = t_root <= best.t;
  loop {
    if (!has_n) {
      loop {
        if (sp == 0u) { break; }
        sp -= 1u;
        if (stack_t[sp] <= best.t) {
          n = stack[sp];
          has_n = true;
          break;
        }
      }
      if (!has_n) { break; }
    }
    let link = bitcast<u32>(gi_bvh[n].w);
    let count = bitcast<u32>(gi_bvh[n + 1u].w);
    if (count == 0u) {
      // Push-far-only, visit-near-immediately: caps stack at TLAS_MAX_DEPTH.
      let tl = gi_box(link, o, inv, best.t);
      let tr = gi_box(link + 2u, o, inv, best.t);
      let hit_l = tl <= best.t;
      let hit_r = tr <= best.t;
      if (hit_l && hit_r) {
        let l_near = tl <= tr;
        if (sp < GI_STACK) {
          stack[sp] = select(link, link + 2u, l_near);
          stack_t[sp] = select(tl, tr, l_near);
          sp += 1u;
        }
        n = select(link + 2u, link, l_near);
      } else if (hit_l) {
        n = link;
      } else if (hit_r) {
        n = link + 2u;
      } else {
        has_n = false;
      }
      continue;
    }
    for (var k = 0u; k < count; k++) {
      let rec = link + 6u * k;
      let r0 = gi_bvh[rec];
      let r1 = gi_bvh[rec + 1u];
      let r2 = gi_bvh[rec + 2u];
      // The ray in the instance's space; its parameter keeps the world's
      // scale, as the direction is not renormalised.
      let lo = vec3<f32>(dot(r0, vec4<f32>(o, 1.0)), dot(r1, vec4<f32>(o, 1.0)), dot(r2, vec4<f32>(o, 1.0)));
      let ld = vec3<f32>(dot(r0.xyz, d), dot(r1.xyz, d), dot(r2.xyz, d));
      let linv = gi_safe_inverse(ld);
      let blas_root = bitcast<u32>(gi_bvh[rec + 3u].x);
      let t_blas = gi_box(blas_root, lo, linv, best.t);
      var ip = sp;
      var m = blas_root;
      var has_m = t_blas <= best.t;
      loop {
        if (!has_m) {
          loop {
            if (ip <= sp) { break; }
            ip -= 1u;
            if (stack_t[ip] <= best.t) {
              m = stack[ip];
              has_m = true;
              break;
            }
          }
          if (!has_m) { break; }
        }
        let l2 = bitcast<u32>(gi_bvh[m].w);
        let c2 = bitcast<u32>(gi_bvh[m + 1u].w);
        if (c2 == 0u) {
          let tl = gi_box(l2, lo, linv, best.t);
          let tr = gi_box(l2 + 2u, lo, linv, best.t);
          let hit_l = tl <= best.t;
          let hit_r = tr <= best.t;
          if (hit_l && hit_r) {
            let l_near = tl <= tr;
            if (ip < GI_STACK) {
              stack[ip] = select(l2, l2 + 2u, l_near);
              stack_t[ip] = select(tl, tr, l_near);
              ip += 1u;
            }
            m = select(l2 + 2u, l2, l_near);
          } else if (hit_l) {
            m = l2;
          } else if (hit_r) {
            m = l2 + 2u;
          } else {
            has_m = false;
          }
          continue;
        }
        for (var j = 0u; j < c2; j++) {
          let tri = l2 + 3u * j;
          let tuv = gi_triangle(tri, lo, ld);
          if (tuv.x < best.t) {
            let color = gi_color(tri) * (1.0 - tuv.y - tuv.z) + gi_color(tri + 1u) * tuv.y + gi_color(tri + 2u) * tuv.z;
            if (shadow) {
              let leaf = gi_bvh[rec + 4u];
              best.record = rec;
              best.visibility *= foliage_pigment(leaf.rgb * color, leaf.w).transmitted;
              if (all(best.visibility == vec3f(0.0))) { return best; }
              // Do not shorten the segment: an opaque blocker may lie beyond this leaf.
              continue;
            }
            best.t = tuv.x;
            best.color = color;
            best.tri = tri;
            best.uv = tuv.yz;
            best.record = rec;
            best.normal = cross(gi_bvh[tri + 1u].xyz - gi_bvh[tri].xyz, gi_bvh[tri + 2u].xyz - gi_bvh[tri].xyz);
          }
        }
        has_m = false;
      }
    }
    has_n = false;
  }
  return best;
}

fn skin_texel(base: u32, i: u32) -> vec3f {
  let e = unpack4x8unorm(u32(gi_bvh[base + i / 4u][i % 4u])).rgb;
  return e * e;
}

// EXPERIMENT. The surface's own colour where the ray met it (mesh colours,
// Yuksel et al. 2010): the triangle's grid of samples, interpolated.
fn hit_color(hit: GiHit) -> vec3f {
  let r3 = gi_bvh[hit.record + 3u];
  let skin = bitcast<u32>(r3.z);
  if (skin == 0u) { return hit.color; }
  let head = gi_bvh[skin + (hit.tri - bitcast<u32>(r3.w)) / 3u];
  let base = skin + u32(head.x);
  let r = u32(head.y);
  let g = clamp(hit.uv, vec2f(0.0), vec2f(1.0)) * f32(r);
  let c = min(vec2u(floor(g)), vec2u(r - 1u));
  let f = g - vec2f(c);
  let row0 = c.y * (r + 1u) - (c.y * (max(c.y, 1u) - 1u)) / 2u + c.x;
  let row1 = row0 + (r + 1u - c.y);
  if (f.x + f.y <= 1.0 || c.x + c.y + 1u >= r) {
    return skin_texel(base, row0) * max(1.0 - f.x - f.y, 0.0) + skin_texel(base, row0 + 1u) * f.x + skin_texel(base, row1) * f.y;
  }
  return skin_texel(base, row1 + 1u) * (f.x + f.y - 1.0) + skin_texel(base, row1) * (1.0 - f.x) + skin_texel(base, row0 + 1u) * (1.0 - f.y);
}

// The sky along `d`: the environment's radiance, a little blurred (at
// roughness 0.5: the reflection atlas's layer 0), at its intensity, which
// the probes occlude.
fn gi_sky(d: vec3<f32>) -> vec3<f32> {
  return atlas_read(d, 0u, prefilter_lod(0.5)) * frame.params.x;
}

// A cascade resolves holes in the leaf atlas. Only its blocked share can
// transmit; a missing proxy must never erase a real shadow.
fn gi_sun_visible(p: vec3<f32>, n: vec3<f32>, l: vec3<f32>, n_dot_l: f32, q: vec3<f32>) -> vec3f {
  let c = cascade_index(p);
  if (c < CASCADES) {
    let at = cascade_at(c, p, n, n_dot_l);
    if (at.inside) {
      let open = shadow_read(cascade_rect(c), at.uv, at.depth);
      if (open >= 1.0) { return vec3f(1.0); }
      let hit = gi_trace(q, l, gi_params[gi_slice].trace.w, true);
      if (hit.record == 0u) { return vec3f(open); }
      return mix(hit.visibility, vec3f(1.0), open);
    }
  }
  return gi_trace(q, l, gi_params[gi_slice].trace.w, true).visibility;
}

// Reflected and transmitted diffuse response, multiplied by PI. The
// probe's shadow ray starts on the same side as the incoming light.
fn gi_response(albedo: vec3f, through: vec3f, v: vec3f, l: vec3f, nl: f32) -> vec3f {
  if (nl >= 0.0) { return albedo * nl; }
  return through * (-nl * PI * foliage_lobe(v, l));
}

// The light leaving the surface hit at `p` (unit world normal `n`) back
// along `-d`: its albedo times what reaches it, plus its emission.
fn gi_shade(p: vec3<f32>, n: vec3<f32>, d: vec3<f32>, record: u32, color: vec3f, seed: u32) -> vec3<f32> {
  let pigment = select(gi_bvh[record + 4u], vec4f(1.0, 1.0, 1.0, 0.0), gi_direct_only);
  // Preserve the reflection/transmission ratio and keep the feedback
  // passive even for a white transmitting card.
  let paths = foliage_pigment(pigment.rgb * color, pigment.w);
  let albedo = paths.reflected;
  let through = paths.transmitted;
  let emissive = gi_bvh[record + 5u].rgb;
  let bias = n * (0.002 + 0.01 * gi_params[gi_slice].grid0.w);
  let q = p + bias;
  // The sun, via cascade shadow lookup inside cascades or BVH shadow ray
  // outside, under the clouds' shadow (frame.wgsl cloud_shadow) and as a
  // surface over the cloud deck takes it (sun_cloud_restore), as the lit
  // surfaces do: the bounce follows the clouds' shadows across the ground.
  var direct = vec3<f32>(0.0);
  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = dot(n, l);
  if ((n_dot_l > 0.0 || pigment.w > 0.0) && any(frame.light_color.rgb > vec3<f32>(0.0))) {
    let clouds = cloud_shadow(p);
    if (clouds > 0.0) {
      let side = select(-1.0, 1.0, n_dot_l >= 0.0);
      let visibility = gi_sun_visible(p, n * side, l, abs(n_dot_l), p + bias * side);
      direct += sun_radiance_at(p) * gi_response(albedo, through, -d, l, n_dot_l) * clouds * visibility;
    }
  }
  // Resampled Importance Sampling (RIS) over up to 8 candidate local lights
  // weighted by unshadowed contribution, tracing at most one shadow ray for
  // the winning reservoir light (dramatically reduces multi-light probe noise).
  let lights = gi_params[gi_slice].misc.w;
  if (lights > 0u) {
    let candidates = min(lights, 8u);
    var rng = seed;
    var w_sum = 0.0;
    var chosen_w = 0.0;
    var chosen_contrib = vec3<f32>(0.0);
    var chosen_lv = vec3<f32>(0.0);
    var chosen_dist = 0.0;
    let exact_scan = lights <= 8u;
    for (var ci = 0u; ci < candidates; ci++) {
      rng = pcg(rng);
      let idx = select(rng % lights, ci, exact_scan);
      let light = light_at(idx);
      let origin = select(q, p - bias, pigment.w > 0.0 && dot(light.position_range.xyz - p, n) < 0.0);
      let to_light = light.position_range.xyz - origin;
      let d2 = max(dot(to_light, to_light), 1e-4);
      let lv = to_light * inverseSqrt(d2);
      let ndl = dot(n, lv);
      if (ndl <= 0.0 && pigment.w <= 0.0) { continue; }
      var atten = local_falloff(light, d2);
      if (atten <= 0.0) { continue; }
      if (light.color_kind.w < -0.5) {
        let hw = light.direction_slot.xyz;
        let hh = light.cone.xyz;
        let area_n = cross(hw, hh);
        let area_len = length(area_n);
        let emit_dir = -area_n / max(area_len, 1e-6);
        let facing = dot(-lv, emit_dir);
        let two_sided = light.color_kind.w < -1.5;
        let cos_light = select(max(facing, 0.0), abs(facing), two_sided);
        atten *= 4.0 * area_len * cos_light;
      } else if (light.color_kind.w > 0.5) {
        atten *= spot_cone(light, lv);
      }
      if (atten <= 0.0) { continue; }
      let incident = light.color_kind.rgb * atten;
      let contrib = incident * gi_response(albedo, through, -d, lv, ndl);
      let target_w = max(luma(select(incident * ndl, contrib, pigment.w > 0.0)), 0.0);
      if (target_w <= 0.0) { continue; }
      w_sum += target_w;
      rng = pcg(rng);
      let u = f32(rng & 0xffffffu) * (1.0 / 16777216.0);
      if (u * w_sum <= target_w) {
        chosen_w = target_w;
        chosen_contrib = contrib;
        chosen_lv = lv;
        chosen_dist = sqrt(d2);
      }
    }
    let origin = select(q, p - bias, dot(chosen_lv, n) < 0.0);
    if (chosen_w > 0.0) {
      let visibility = gi_trace(origin, chosen_lv, chosen_dist, true).visibility;
      let scale = (w_sum / chosen_w) * (f32(lights) / f32(candidates));
      direct += chosen_contrib * visibility * scale;
    }
  }
  if (gi_direct_only) { return direct / PI; }
  // The bounces before: the probes' light where the hit is, slightly less
  // than all of it so the feedback converges (Wicked's 0.95); past the
  // probes, the environment's.
  let bounce = gi_gather(p, n, -d, true);
  let env = sky_irradiance(n) * frame.params.x;
  // Artistic gain can brighten the first bounce but must not amplify
  // the previous frame recursively in a white enclosure.
  let feedback = 0.95 / max(1.0, gi_params[gi_slice].trace.z);
  let indirect = mix(env, gi_eval(bounce, n) * feedback, bounce.w);
  var diffuse = direct / PI + albedo * indirect;
  if (pigment.w > 0.0) {
    let back = gi_gather(p, -n, d, true);
    diffuse += through * mix(sky_irradiance(-n) * frame.params.x, gi_eval(back, -n) * feedback, back.w);
  }
  return diffuse * gi_params[gi_slice].trace.z + emissive;
}

// EXPERIMENT. The cell of the surface at p facing n: a cube a quarter of the
// finest cascade's spacing there, one for each of the six ways it can face.
fn cell_key(p: vec3f, n: vec3f) -> vec2u {
  var size = 0.0;
  let entries = min(u32(probe_data.v[GI_HEADER_AT].x), GI_ENTRIES);
  for (var c = 0u; c < entries; c++) {
    let at = GI_HEADER_AT + 2u + GI_ENTRY_ROWS * c;
    let r0 = probe_data.v[at];
    let g = p / r0.w - r0.xyz;
    size = 0.25 * r0.w;
    if (all(g >= vec3f(0.0)) && all(g <= probe_data.v[at + 1u].xyz - 1.0)) { break; }
  }
  let a = abs(n);
  var side = select(select(4u, 2u, a.y >= a.z), 0u, a.x >= a.y && a.x >= a.z);
  if (n[side / 2u] < 0.0) { side += 1u; }
  let q = vec3u(vec3i(floor((p + n * 0.05 * size) / size)));
  let h = pcg(q.x + pcg(q.y + pcg(q.z + pcg(side + 8u * bitcast<u32>(size)))));
  let k = pcg(h ^ pcg(q.x * 73856093u ^ q.y * 19349663u ^ q.z * 83492791u ^ side));
  return vec2u((h % (CELLS / CELL_WAYS)) * CELL_WAYS, max(k, 1u));
}

// The cell's irradiance over pi, w 0 where it has none yet; takes a place for
// it when `add`.
fn cell_read(p: vec3f, n: vec3f, add: bool) -> vec4f {
  let k = cell_key(p, n);
  for (var i = 0u; i < CELL_WAYS; i++) {
    let at = k.x + i;
    let held = atomicLoad(&cell_keys[at]);
    if (held == k.y) {
      let v = cells[at * GI_CELL];
      return vec4f(v.rgb, select(0.0, 1.0, v.w > 0.0));
    }
    if (held == 0u) {
      if (!add) { break; }
      let was = atomicCompareExchangeWeak(&cell_keys[at], 0u, k.y);
      if (was.exchanged) {
        cells[at * GI_CELL + 1u] = vec4f(p, 0.0);
        cells[at * GI_CELL + 2u] = vec4f(n, 0.0);
        cells[at * GI_CELL] = vec4f(0.0);
      }
      break;
    }
  }
  return vec4f(0.0);
}

fn hit_normal(hit: GiHit) -> vec3f {
  let rec = hit.record;
  return normalize(gi_bvh[rec].xyz * hit.normal.x + gi_bvh[rec + 1u].xyz * hit.normal.y + gi_bvh[rec + 2u].xyz * hit.normal.z);
}

// Relights one cell in CELL_PERIOD: the lights behind shadow rays, and what
// a few rays bring, each reading the cell it meets. So every update adds
// a bounce, from the surface that sent it.
@compute @workgroup_size(64)
fn cs_cells(@builtin(global_invocation_id) id: vec3u) {
  gi_slice = 0u;
  let frame_no = gi_params[0].misc.x;
  let period = gi_params[0].tiles.z;
  let at = (id.x / CELL_WAYS * period + frame_no % period) * CELL_WAYS + id.x % CELL_WAYS;
  if (at >= CELLS || atomicLoad(&cell_keys[at]) == 0u) { return; }
  var held = cells[at * GI_CELL];
  let p = cells[at * GI_CELL + 1u].xyz;
  let n = cells[at * GI_CELL + 2u].xyz;
  // The light changed since: what it holds weighs as one update.
  let light_no = f32(gi_params[0].tiles.w);
  if (cells[at * GI_CELL + 2u].w != light_no) {
    held.w = min(held.w, 1.0);
    cells[at * GI_CELL + 2u].w = light_no;
  }
  var seed = pcg(at ^ pcg(frame_no * 9781u));
  gi_direct_only = true;
  var light = gi_shade(p, n, -n, 0u, vec3f(1.0), seed);
  gi_direct_only = false;
  let up = select(vec3f(0.0, 1.0, 0.0), vec3f(1.0, 0.0, 0.0), abs(n.y) > 0.9);
  let t = normalize(cross(up, n));
  let b = cross(n, t);
  let o = p + n * (0.002 + 0.01 * gi_params[0].grid0.w);
  var sum = vec3f(0.0);
  let cell_rays = gi_params[0].misc.y;
  for (var i = 0u; i < cell_rays; i++) {
    seed = pcg(seed);
    let u = (f32(i) + f32(seed & 0xffffu) / 65536.0) / f32(cell_rays);
    let a = 2.0 * PI * f32(seed >> 16u) / 65536.0;
    let r = sqrt(u);
    let d = normalize(t * (r * cos(a)) + b * (r * sin(a)) + n * sqrt(1.0 - u));
    let hit = gi_trace(o, d, gi_params[0].trace.w, false);
    if (hit.record == 0u) { sum += gi_sky(d); continue; }
    let hn = hit_normal(hit);
    if (dot(hn, d) > 0.0) { continue; }
    let hp = o + d * hit.t;
    let albedo = gi_bvh[hit.record + 4u].rgb * hit_color(hit);
    var e = cell_read(hp, hn, true);
    if (e.w == 0.0) {
      let g = gi_gather(hp, hn, -d, true);
      e = vec4f(gi_eval(g, hn) * g.w, 1.0);
    }
    sum += albedo * e.rgb + gi_bvh[hit.record + 5u].rgb;
  }
  light += sum / f32(cell_rays);
  // Each update weighs by its number since the light changed, so the light
  // before it, and what of it still bounces, is forgotten.
  let taken = min(held.w + 1.0, 2.0 * CELL_MEMORY);
  cells[at * GI_CELL] = vec4f(mix(held.rgb, light, max(2.0 / (taken + 1.0), bitcast<f32>(gi_params[0].slice.w))), taken);
}

// EXPERIMENT. What a ray along d reads of the surface it met at p.
fn hit_light(p: vec3f, n: vec3f, d: vec3f, hit: GiHit, seed: u32) -> vec3f {
  let rec = hit.record;
  let color = hit_color(hit);
  if (gi_params[0].tiles.y != 0u && gi_bvh[rec + 4u].w == 0.0) {
    let cell = cell_read(p, n, true);
    if (cell.w > 0.0) {
      return gi_bvh[rec + 4u].rgb * color * cell.rgb * gi_params[gi_slice].trace.z + gi_bvh[rec + 5u].rgb;
    }
  }
  return gi_shade(p, n, d, rec, color, seed);
}

// EXPERIMENT. What a ray from the eye through given points reads.
@compute @workgroup_size(64)
fn cs_read(@builtin(global_invocation_id) id: vec3u) {
  let at = (id.y * 16384u + id.x) * 6u;
  if (at + 6u > arrayLength(&gi_slots)) { return; }
  let p = bitcast<vec3f>(vec3u(gi_slots[at], gi_slots[at + 1u], gi_slots[at + 2u]));
  let o = frame.view_pos.xyz;
  let d = normalize(p - o);
  let hit = gi_trace(o, d, gi_params[0].trace.w, false);
  if (hit.record == 0u) { gi_rays[at / 6u] = vec4f(0.0); return; }
  gi_rays[at / 6u] = vec4f(hit_light(o + d * hit.t, hit_normal(hit), d, hit, pcg(at)), 1.0);
}

// EXPERIMENT. The field's answer at given points: pairs of (position, normal).
@compute @workgroup_size(64)
fn cs_measure(@builtin(global_invocation_id) id: vec3u) {
  let at = (id.y * 16384u + id.x) * 6u;
  if (at + 6u > arrayLength(&gi_slots)) { return; }
  let p = bitcast<vec3f>(vec3u(gi_slots[at], gi_slots[at + 1u], gi_slots[at + 2u]));
  let n = bitcast<vec3f>(vec3u(gi_slots[at + 3u], gi_slots[at + 4u], gi_slots[at + 5u]));
  let s = gi_gather(p, n, normalize(frame.view_pos.xyz - p), true);
  gi_rays[at / 6u] = vec4f(gi_eval(s, n), s.w);
}

// 2D coherent dispatch: id.x = probe index `k`, id.y = ray direction `ray`.
// Every thread in a 64-wide workgroup traces the identical direction `d`
// across 64 neighbouring probes for coherent BVH traversal and cache hits.
@compute @workgroup_size(64, 1, 1)
fn cs_trace(@builtin(global_invocation_id) id: vec3<u32>) {
  let rays = gi_params[0].slice.y;
  let k = id.x;
  let ray = id.y;
  if (k >= gi_params[0].slice.x || ray >= rays) { return; }
  gi_slice = gi_slots[k] >> 24u;
  let flat = gi_slots[k] & 0xffffffu;
  let counts = vec3<i32>(gi_params[gi_slice].grid1.xyz);
  let slot = vec3<i32>(i32(flat) % counts.x, (i32(flat) / counts.x) % counts.y, i32(flat) / (counts.x * counts.y));
  // The world cell the slot holds: the one of the grid's cells there.
  let start = vec3<i32>(gi_params[gi_slice].grid0.xyz);
  let w = start + (((slot - gi_slot(start, counts)) % counts) + counts) % counts;
  let at = u32(gi_params[gi_slice].grid1.w) + flat * GI_RECORD;
  let state = probe_data.v[at];
  let fresh = abs(state.w) != gi_key(w, counts);
  let offset = select(state.xyz, vec3<f32>(0.0), fresh);
  let o = (vec3<f32>(w) + offset) * gi_params[gi_slice].grid0.w;
  let d = gi_ray_dir(ray, rays, gi_params[gi_slice].rotation);
  let hit = gi_trace(o, d, gi_params[gi_slice].trace.w, false);
  var out = vec4<f32>(gi_sky(d), GI_MISS);
  if (hit.record != 0u) {
    let rec = hit.record;
    // The face normal in the world: the inverse transform's transpose.
    var n = normalize(gi_bvh[rec].xyz * hit.normal.x + gi_bvh[rec + 1u].xyz * hit.normal.y + gi_bvh[rec + 2u].xyz * hit.normal.z);
    let back = dot(n, d) > 0.0;
    if (back && gi_bvh[rec + 3u].y > 0.5) { n = -n; }
    if (back && gi_bvh[rec + 3u].y < 0.5) {
      // Inside geometry: no light, and the distance marked for the
      // relocation and the classification (gi_blend.wgsl).
      out = vec4<f32>(0.0, 0.0, 0.0, -hit.t);
    } else {
      let linear_id = k * rays + ray;
      let seed = pcg(linear_id ^ pcg(gi_params[gi_slice].misc.x * 9781u));
      out = vec4<f32>(hit_light(o + d * hit.t, n, d, hit, seed), hit.t);
    }
  }
  out = vec4<f32>(clamp(out.rgb, vec3<f32>(0.0), vec3<f32>(6.0e4)), out.w);
  gi_rays[k * rays + ray] = out;
}
