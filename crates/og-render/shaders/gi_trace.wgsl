// The probe GI's trace (gi_probes.rs), after the frame group (frame.wgsl,
// gi_common.wgsl, gi_probes.wgsl) and the light tables (clusters.rs): one
// thread a ray, each probe of this frame's slice of a cascade casting
// slice.w rays into the traced scene (gi_scene.rs) and writing what it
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
  // x: the slice's period, y: its phase (the probes whose slot index is
  // phase mod period are updated), z: probes in it, w: rays per probe.
  slice: vec4<u32>,
  // x: the top level's root, y: instances, z: the bounce's scale,
  // w: how far a ray goes.
  trace: vec4<f32>,
  // x: the distance maps' range, y: the radiance's short window blend,
  // z: the distance maps' blend, w: 1 to start every probe again.
  blend: vec4<f32>,
  // x: the frame, y: the slice's first ray, z: its first estimator word,
  // w: local lights in the frame.
  misc: vec4<u32>,
};

@group(1) @binding(0) var<storage, read> gi_bvh: array<vec4<f32>>;
@group(1) @binding(1) var<storage, read_write> gi_rays: array<vec4<f32>>;
@group(1) @binding(2) var<uniform> gp: GiParams;

const GI_MISS: f32 = 1.0e9;
const GI_STACK: u32 = 36u;

struct GiHit {
  t: f32,
  // The instance record's first vec4 (0: none).
  record: u32,
  // The triangle's face normal in the instance's space (unnormalised).
  normal: vec3<f32>,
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
fn gi_triangle(at: u32, o: vec3<f32>, d: vec3<f32>) -> f32 {
  let v0 = gi_bvh[at].xyz;
  let e1 = gi_bvh[at + 1u].xyz - v0;
  let e2 = gi_bvh[at + 2u].xyz - v0;
  let p = cross(d, e2);
  let det = dot(e1, p);
  if (abs(det) < 1e-12) { return GI_MISS * 2.0; }
  let inv = 1.0 / det;
  let s = o - v0;
  let u = dot(s, p) * inv;
  let q = cross(s, e1);
  let v = dot(d, q) * inv;
  let t = dot(e2, q) * inv;
  return select(GI_MISS * 2.0, t, u >= 0.0 && v >= 0.0 && u + v <= 1.0 && (t > 0.0 || (t == 0.0 && det > 0.0)));
}

// The first hit along the ray from `o` along unit `d` within `t_max`; with
// `any`, any hit (a shadow ray). Both levels share one unified stack of
// absolute vec4 links (TLAS in `[0, sp)`, BLAS in `[sp, ip)`), cutting
// per-thread private stack memory nearly in half.
fn gi_trace(o: vec3<f32>, d: vec3<f32>, t_max: f32, any_hit: bool) -> GiHit {
  var best: GiHit;
  best.t = t_max;
  best.record = 0u;
  best.normal = vec3<f32>(0.0, 1.0, 0.0);
  if (gp.trace.y < 0.5) { return best; }
  let inv = gi_safe_inverse(d);
  var stack: array<u32, GI_STACK>;
  var stack_t: array<f32, GI_STACK>;
  let root = bitcast<u32>(gp.trace.x);
  let t_root = gi_box(root, o, inv, best.t);
  var sp = 0u;
  if (t_root <= best.t) {
    stack[0] = root;
    stack_t[0] = t_root;
    sp = 1u;
  }
  loop {
    if (sp == 0u) { break; }
    sp -= 1u;
    if (stack_t[sp] > best.t) { continue; }
    let n = stack[sp];
    let link = bitcast<u32>(gi_bvh[n].w);
    let count = bitcast<u32>(gi_bvh[n + 1u].w);
    if (count == 0u) {
      // Push only intersecting children, nearer last so it is popped first.
      let tl = gi_box(link, o, inv, best.t);
      let tr = gi_box(link + 2u, o, inv, best.t);
      let hit_l = tl <= best.t;
      let hit_r = tr <= best.t;
      if (hit_l && hit_r) {
        if (sp + 2u <= GI_STACK) {
          let l_near = tl <= tr;
          stack[sp] = select(link, link + 2u, l_near);
          stack_t[sp] = select(tl, tr, l_near);
          stack[sp + 1u] = select(link + 2u, link, l_near);
          stack_t[sp + 1u] = select(tr, tl, l_near);
          sp += 2u;
        }
      } else if (hit_l) {
        if (sp < GI_STACK) {
          stack[sp] = link;
          stack_t[sp] = tl;
          sp += 1u;
        }
      } else if (hit_r) {
        if (sp < GI_STACK) {
          stack[sp] = link + 2u;
          stack_t[sp] = tr;
          sp += 1u;
        }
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
      if (t_blas <= best.t && ip < GI_STACK) {
        stack[ip] = blas_root;
        stack_t[ip] = t_blas;
        ip += 1u;
      }
      loop {
        if (ip <= sp) { break; }
        ip -= 1u;
        if (stack_t[ip] > best.t) { continue; }
        let m = stack[ip];
        let l2 = bitcast<u32>(gi_bvh[m].w);
        let c2 = bitcast<u32>(gi_bvh[m + 1u].w);
        if (c2 == 0u) {
          let tl = gi_box(l2, lo, linv, best.t);
          let tr = gi_box(l2 + 2u, lo, linv, best.t);
          let hit_l = tl <= best.t;
          let hit_r = tr <= best.t;
          if (hit_l && hit_r) {
            if (ip + 2u <= GI_STACK) {
              let l_near = tl <= tr;
              stack[ip] = select(l2, l2 + 2u, l_near);
              stack_t[ip] = select(tl, tr, l_near);
              stack[ip + 1u] = select(l2 + 2u, l2, l_near);
              stack_t[ip + 1u] = select(tr, tl, l_near);
              ip += 2u;
            }
          } else if (hit_l) {
            if (ip < GI_STACK) {
              stack[ip] = l2;
              stack_t[ip] = tl;
              ip += 1u;
            }
          } else if (hit_r) {
            if (ip < GI_STACK) {
              stack[ip] = l2 + 2u;
              stack_t[ip] = tr;
              ip += 1u;
            }
          }
          continue;
        }
        for (var j = 0u; j < c2; j++) {
          let tri = l2 + 3u * j;
          let t = gi_triangle(tri, lo, ld);
          if (t < best.t) {
            best.t = t;
            best.record = rec;
            best.normal = cross(gi_bvh[tri + 1u].xyz - gi_bvh[tri].xyz, gi_bvh[tri + 2u].xyz - gi_bvh[tri].xyz);
            if (any_hit) { return best; }
          }
        }
      }
    }
  }
  return best;
}

// The sky along `d`: the environment's radiance, a little blurred (at
// roughness 0.5), at its intensity, and the hemisphere light's (its sky
// colour above the horizon, its ground colour below: the radiance whose
// irradiance frame.wgsl `hemi_irradiance` gives), so the probes occlude
// it as they do the sky's.
fn gi_sky(d: vec3<f32>) -> vec3<f32> {
  let hemi = select(frame.hemi_ground.rgb, frame.hemi_sky.rgb, d.y >= 0.0) * frame.hemi_sky.w;
  return textureSampleLevel(prefiltered_map, ibl_sampler, d, prefilter_lod(0.5)).rgb * frame.params.x + hemi;
}

// Directional sun visibility at a hit point: samples the directional shadow
// cascade map in one tap when the point lies inside the cascades, falling
// back to a BVH shadow ray outside them or when cascades are disabled.
fn gi_sun_visible(p: vec3<f32>, n: vec3<f32>, l: vec3<f32>, n_dot_l: f32, q: vec3<f32>) -> bool {
  let count = u32(frame.light_dir.w);
  if (count > 0u) {
    let far = distance(p, frame.cascade_anchor.xyz);
    var c = count;
    for (var i = 0u; i < count; i++) {
      if (far <= frame.cascade_bias[i].z) {
        c = i;
        break;
      }
    }
    if (c < count) {
      let bias = frame.cascade_bias[c];
      let sin_l = sqrt(max(1.0 - n_dot_l * n_dot_l, 0.0));
      let offset = p + n * bias.x * (0.25 + sin_l);
      let sp = frame.cascade_view_proj[c] * vec4<f32>(offset, 1.0);
      let uv = vec2<f32>(sp.x * 0.5 + 0.5, 0.5 - sp.y * 0.5);
      if (sp.z >= 0.0 && sp.z <= 1.0 && all(uv >= vec2<f32>(0.01)) && all(uv <= vec2<f32>(0.99))) {
        let size = vec2<i32>(textureDimensions(cascade_map));
        let at = clamp(vec2<i32>(floor(uv * vec2<f32>(size))), vec2<i32>(0), size - 1);
        let ref_depth = sp.z - bias.y * (1.0 + 2.0 * sin_l / max(n_dot_l, 0.25));
        return ref_depth <= textureLoad(cascade_map, at, i32(c)).r;
      }
    }
  }
  return gi_trace(q, l, gp.trace.w, true).record == 0u;
}

// The light leaving the surface hit at `p` (unit world normal `n`) back
// along `-d`: its albedo times what reaches it, plus its emission.
fn gi_shade(p: vec3<f32>, n: vec3<f32>, d: vec3<f32>, record: u32, seed: u32) -> vec3<f32> {
  let albedo = gi_bvh[record + 4u].rgb;
  let emissive = gi_bvh[record + 5u].rgb;
  let q = p + n * (0.002 + 0.01 * gp.grid0.w);
  // The sun, via cascade shadow lookup inside cascades or BVH shadow ray outside.
  var direct = vec3<f32>(0.0);
  let l = normalize(frame.light_dir.xyz);
  let n_dot_l = dot(n, l);
  if (n_dot_l > 0.0 && any(frame.light_color.rgb > vec3<f32>(0.0))) {
    if (gi_sun_visible(p, n, l, n_dot_l, q)) {
      direct += frame.light_color.rgb * n_dot_l;
    }
  }
  // Resampled Importance Sampling (RIS) over up to 8 candidate local lights
  // weighted by unshadowed contribution, tracing at most one shadow ray for
  // the winning reservoir light (dramatically reduces multi-light probe noise).
  let lights = gp.misc.w;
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
      let to_light = light.position_range.xyz - q;
      let d2 = max(dot(to_light, to_light), 1e-4);
      let lv = to_light * inverseSqrt(d2);
      let ndl = dot(n, lv);
      if (ndl <= 0.0) { continue; }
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
      let contrib = light.color_kind.rgb * (atten * ndl);
      let target_w = max(dot(contrib, vec3<f32>(0.2126, 0.7152, 0.0722)), 0.0);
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
    if (chosen_w > 0.0 && gi_trace(q, chosen_lv, chosen_dist, true).record == 0u) {
      let scale = (w_sum / chosen_w) * (f32(lights) / f32(candidates));
      direct += chosen_contrib * scale;
    }
  }
  // The bounces before: the probes' light where the hit is, slightly less
  // than all of it so the feedback converges (Wicked's 0.95); past the
  // probes, the environment's plus hemisphere fill.
  let bounce = gi_gather(p, n, -d, true);
  let env = textureSampleLevel(irradiance_map, ibl_sampler, n, 0.0).rgb * frame.params.x + hemi_irradiance(n);
  let indirect = mix(env, gi_eval(bounce, n) * 0.95, bounce.w);
  let reflected = albedo * (direct / PI + indirect) * gp.trace.z;
  return reflected + emissive;
}

// 2D coherent dispatch: id.x = probe index `k`, id.y = ray direction `ray`.
// Every thread in a 64-wide workgroup traces the identical direction `d`
// across 64 neighbouring probes for coherent BVH traversal and cache hits.
@compute @workgroup_size(64, 1, 1)
fn cs_trace(@builtin(global_invocation_id) id: vec3<u32>) {
  let rays = gp.slice.w;
  let k = id.x;
  let ray = id.y;
  if (k >= gp.slice.z || ray >= rays) { return; }
  let flat = gp.slice.y + k * gp.slice.x;
  let counts = vec3<i32>(gp.grid1.xyz);
  let slot = vec3<i32>(i32(flat) % counts.x, (i32(flat) / counts.x) % counts.y, i32(flat) / (counts.x * counts.y));
  // The world cell the slot holds: the one of the grid's cells there.
  let start = vec3<i32>(gp.grid0.xyz);
  let w = start + (((slot - gi_slot(start, counts)) % counts) + counts) % counts;
  let at = u32(gp.grid1.w) + flat * GI_STRIDE;
  let state = probe_data.v[at];
  let fresh = abs(state.w) != gi_key(w, counts) || gp.blend.w > 0.5;
  let offset = select(state.xyz, vec3<f32>(0.0), fresh);
  let o = (vec3<f32>(w) + offset) * gp.grid0.w;
  let d = gi_ray_dir(ray, rays, gp.rotation);
  let hit = gi_trace(o, d, gp.trace.w, false);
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
      let seed = pcg(linear_id ^ pcg(gp.misc.x * 9781u + gp.misc.y));
      out = vec4<f32>(gi_shade(o + d * hit.t, n, d, rec, seed), hit.t);
    }
  }
  out = vec4<f32>(clamp(out.rgb, vec3<f32>(0.0), vec3<f32>(6.0e4)), out.w);
  gi_rays[gp.misc.y + k * rays + ray] = out;
}
