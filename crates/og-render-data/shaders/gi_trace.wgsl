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
  // x: the probes this frame updates over every slice, y: rays per probe,
  // z: the least an update weighs in its probe's mean (as bits).
  slice: vec4<u32>,
  // x: the top level's root, y: instances, z: the bounce's scale,
  // w: how far a ray goes.
  trace: vec4<f32>,
  // x: the distance maps' range, y: the radiance's short window blend,
  // z: the distance maps' blend, w: in a capture this update's share of
  // its mean, else 0.
  blend: vec4<f32>,
  // x: the frame, y: the small emitters' list (gi_scene.rs), z: its first estimator word, w: local lights in the frame.
  misc: vec4<u32>,
  // x: the entry's first visibility tile (gi_blend.wgsl), y: 1 while an
  // instance is in no shadow map yet.
  tiles: vec4<u32>,
};

@group(1) @binding(0) var<storage, read> gi_bvh: array<vec4<f32>>;
@group(1) @binding(1) var<storage, read_write> gi_rays: array<vec4<f32>>;
@group(1) @binding(2) var<uniform> gi_params: array<GiParams, GI_SLICES>;
// The probes this frame updates, slice after slice: the slot in the low 24
// bits, the slice over them. One dispatch traces them all: a dispatch waits
// for the last ray of the one before it.
@group(1) @binding(3) var<storage, read> gi_slots: array<u32>;

// The textured surfaces' colours (gi_colors.rs).
@group(1) @binding(4) var<storage, read> gi_colors: array<u32>;

// The slice of the probe a thread traces for.
var<private> gi_slice: u32;
// Tells the ray a thread casts from any other: whether a leaf stops it.
var<private> gi_ray: u32;
// Whether the ray passes every leaf: what it measures is how far walls are.
var<private> gi_walls: bool = false;

const GI_MISS: f32 = 1.0e9;
// Shared TLAS + BLAS traversal stack (`TLAS_MAX_DEPTH + BLAS_MAX_DEPTH = 20 + 20 = 40`).
const GI_STACK: u32 = 40u;
// The share of a light that leaves let through and a shadow ray gives up at:
// a crown is dozens of leaves deep, and all but the first few are walked for
// light no eye sees.
const GI_DARK: f32 = 0.001;
// The share of the other light at a hit past which a local light's shadow is
// always asked for.
const GI_TELLS: f32 = 0.1;

struct GiHit {
  t: f32,
  // The instance record's first vec4 (0: none).
  record: u32,
  // The triangle's face normal in the instance's space (unnormalised).
  normal: vec3<f32>,
  color: vec3f,
  // The triangle, and where on it.
  triangle: u32,
  uv: vec2f,
  // Spectral visibility along a shadow segment, independent of hit order.
  visibility: vec3f,
};

fn gi_safe_inverse(d: vec3<f32>) -> vec3<f32> {
  let s = select(vec3<f32>(1.0), vec3<f32>(-1.0), d < vec3<f32>(0.0));
  return 1.0 / select(d, s * 1e-12, abs(d) < vec3<f32>(1e-12));
}

// The entry distance of the ray into a box, or a miss (> t_max).
fn gi_slab(lo: vec3<f32>, hi: vec3<f32>, o: vec3<f32>, inv: vec3<f32>, t_max: f32) -> f32 {
  let a = (lo - o) * inv;
  let b = (hi - o) * inv;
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

// Whether triangle `at` stops this ray, of those that meet it the share
// `stops` (gi_scene.rs): a leaf card is mostly gaps.
fn gi_stops(at: u32, stops: f32) -> bool {
  if (gi_walls) { return stops >= 1.0; }
  return stops >= 1.0 || f32(pcg(at ^ gi_ray) & 0xffffffu) * (1.0 / 16777216.0) < stops;
}

// Which instances a ray meets: all, those light passes in part (gi_thin), or
// the others.
const GI_ALL: u32 = 0u;
const GI_THIN: u32 = 1u;
const GI_SOLID: u32 = 2u;
var<private> gi_sorts: u32;

fn gi_thin(rec: u32) -> bool {
  return gi_bvh[rec + 4u].w > 0.0 || abs(gi_bvh[rec + 3u].y) < 1.0;
}

// The first hit along the ray from `o` along unit `d` within `t_max`; with
// `shadow`, accumulate thin sheets until an opaque hit. Both levels are walked
// by one loop, so that threads in one wait for none in the other, over one
// stack of absolute vec4 links: the top level's in `[0, base_sp)`, the bottom
// level's after them.
fn gi_trace(o: vec3<f32>, d: vec3<f32>, t_max: f32, shadow: bool) -> GiHit {
  var best: GiHit;
  best.t = t_max;
  best.record = 0u;
  best.normal = vec3<f32>(0.0, 1.0, 0.0);
  best.visibility = vec3f(1.0);
  if (gi_params[gi_slice].trace.y < 0.5) { return best; }
  let inv = gi_safe_inverse(d);
  // The links alone: a node behind the hit is told by its children's boxes,
  // for less than a second array in the threads' memory costs.
  var stack: array<u32, GI_STACK>;
  let root = bitcast<u32>(gi_params[gi_slice].trace.x);
  if (gi_slab(gi_bvh[root].xyz, gi_bvh[root + 1u].xyz, o, inv, best.t) > best.t) { return best; }
  var sp = 0u;
  // The node to visit: what it links to, and how many (0: two nodes).
  var link = bitcast<u32>(gi_bvh[root].w);
  var count = bitcast<u32>(gi_bvh[root + 1u].w);
  // The ray in the space of the level walked: the world's, or an instance's.
  var ro = o;
  var rd = d;
  var ri = inv;
  var inside = false;
  var base_sp = 0u;
  // The instance walked, and those of its leaf still to be.
  var rec = 0u;
  var next = 0u;
  var left = 0u;
  loop {
    if (count == 0u) {
      // Push-far-only, visit-near-immediately: caps stack at TLAS_MAX_DEPTH.
      let l0 = gi_bvh[link];
      let l1 = gi_bvh[link + 1u];
      let r0 = gi_bvh[link + 2u];
      let r1 = gi_bvh[link + 3u];
      let tl = gi_slab(l0.xyz, l1.xyz, ro, ri, best.t);
      let tr = gi_slab(r0.xyz, r1.xyz, ro, ri, best.t);
      let hit_l = tl <= best.t;
      let hit_r = tr <= best.t;
      if (hit_l || hit_r) {
        let l_near = hit_l && (!hit_r || tl <= tr);
        if (hit_l && hit_r && sp < GI_STACK) {
          stack[sp] = select(link, link + 2u, l_near);
          sp += 1u;
        }
        link = bitcast<u32>(select(r0.w, l0.w, l_near));
        count = bitcast<u32>(select(r1.w, l1.w, l_near));
        continue;
      }
    } else if (inside) {
      for (var j = 0u; j < count; j++) {
        let tri = link + 3u * j;
        let tuv = gi_triangle(tri, ro, rd);
        if (tuv.x < best.t && (shadow || gi_stops(tri, abs(gi_bvh[rec + 3u].y)))) {
          let color = gi_color(tri) * (1.0 - tuv.y - tuv.z) + gi_color(tri + 1u) * tuv.y + gi_color(tri + 2u) * tuv.z;
          best.record = rec;
          if (shadow) {
            let leaf = gi_bvh[rec + 4u];
            // Do not shorten the segment: an opaque blocker may lie beyond this leaf.
            best.visibility *= mix(vec3f(1.0), foliage_pigment(leaf.rgb * color, leaf.w).transmitted, abs(gi_bvh[rec + 3u].y));
            if (all(best.visibility < vec3f(GI_DARK))) {
              best.visibility = vec3f(0.0);
              return best;
            }
            continue;
          }
          best.t = tuv.x;
          best.color = color;
          best.triangle = tri;
          best.uv = tuv.yz;
          best.normal = cross(gi_bvh[tri + 1u].xyz - gi_bvh[tri].xyz, gi_bvh[tri + 2u].xyz - gi_bvh[tri].xyz);
        }
      }
    } else {
      next = link;
      left = count;
    }
    // On to the next node: the level's, the leaf's next instance's, or the
    // top level's.
    var done = false;
    loop {
      if (inside && sp == base_sp) {
        inside = false;
        ro = o;
        rd = d;
        ri = inv;
      }
      if (!inside && left > 0u) {
        rec = next;
        next += 6u;
        left -= 1u;
        if (gi_sorts != GI_ALL && gi_thin(rec) != (gi_sorts == GI_THIN)) { continue; }
        let r0 = gi_bvh[rec];
        let r1 = gi_bvh[rec + 1u];
        let r2 = gi_bvh[rec + 2u];
        // Its parameter keeps the world's scale, as the direction is not
        // renormalised.
        ro = vec3<f32>(dot(r0, vec4<f32>(o, 1.0)), dot(r1, vec4<f32>(o, 1.0)), dot(r2, vec4<f32>(o, 1.0)));
        rd = vec3<f32>(dot(r0.xyz, d), dot(r1.xyz, d), dot(r2.xyz, d));
        ri = gi_safe_inverse(rd);
        inside = true;
        base_sp = sp;
        let level = bitcast<u32>(gi_bvh[rec + 3u].x);
        let n0 = gi_bvh[level];
        let n1 = gi_bvh[level + 1u];
        if (gi_slab(n0.xyz, n1.xyz, ro, ri, best.t) <= best.t) {
          link = bitcast<u32>(n0.w);
          count = bitcast<u32>(n1.w);
          break;
        }
        continue;
      }
      if (sp == 0u) { done = true; break; }
      sp -= 1u;
      let n = stack[sp];
      link = bitcast<u32>(gi_bvh[n].w);
      count = bitcast<u32>(gi_bvh[n + 1u].w);
      break;
    }
    if (done) { break; }
  }
  return best;
}

fn gi_point(at: u32) -> vec3f {
  let root = unpack4x8unorm(gi_colors[at]).rgb;
  return root * root;
}

// The surface's own colour where the ray met it: its vertices', and its map's
// between the three points of the triangle's grid round the hit.
fn gi_hit_color(hit: GiHit) -> vec3f {
  let rec = gi_bvh[hit.record + 3u];
  let start = bitcast<u32>(rec.z);
  if (start == 0u) { return hit.color; }
  let first = start - 1u;
  let head = gi_colors[first + (hit.triangle - bitcast<u32>(rec.w)) / 3u];
  let points = first + (head & 0x3ffffffu);
  let steps = (head >> 26u) + 1u;
  let g = clamp(hit.uv, vec2f(0.0), vec2f(1.0)) * f32(steps);
  // Its cell's lower corner, inside the grid for a hit on the far edge.
  var c = min(vec2u(g), vec2u(steps - 1u));
  c.x = min(c.x, steps - 1u - c.y);
  let f = clamp(g - vec2f(c), vec2f(0.0), vec2f(1.0));
  // Each row is a point shorter than the one before.
  let row = points + c.y * (steps + 1u) - c.y * (c.y + 1u) / 2u + c.y + c.x;
  let above = row + steps + 1u - c.y;
  let right = gi_point(row + 1u);
  let up = gi_point(above);
  var map = vec3f(0.0);
  if (f.x + f.y <= 1.0) {
    map = gi_point(row) * (1.0 - f.x - f.y) + right * f.x + up * f.y;
  } else {
    map = gi_point(above + 1u) * (f.x + f.y - 1.0) + right * (1.0 - f.y) + up * (1.0 - f.x);
  }
  return hit.color * map;
}

// The sky along `d`: the environment's radiance at its intensity, which the
// probes occlude. Unblurred, or a blur carries light over the horizon to
// where the ground hides it: at roughness 0.5 a rain sky lost a tenth. Round
// a bright spot (a sun left in a map, the moon) the blurred sky (the
// reflection atlas's layer 0 at that roughness) stands in: a few rays would
// meet the spot in one update and miss it in the next.
fn gi_sky(d: vec3<f32>) -> vec3<f32> {
  let sharp = atlas_read(d, 0u, 0.0);
  let blurred = atlas_read(d, 0u, prefilter_lod(0.5));
  let ratio = dot(sharp, LUMA) / max(dot(blurred, LUMA), 1e-20);
  return select(blurred, sharp, ratio > 0.25 && ratio < 4.0) * frame.params.x;
}

// A cascade resolves holes in the leaf atlas. Only its blocked share can
// transmit; a missing proxy must never erase a real shadow.
fn gi_sun_visible(p: vec3<f32>, n: vec3<f32>, l: vec3<f32>, n_dot_l: f32, q: vec3<f32>) -> vec3f {
  let c = cascade_index(p);
  // What fades in is traced whole, and casts into no map until half of it
  // shows: a hall just loaded took the sun through its roof.
  if (c < CASCADES && gi_params[gi_slice].tiles.y == 0u) {
    let at = cascade_at(c, p, n, n_dot_l);
    if (at.inside) {
      let open = shadow_read(cascade_rect(c), at.uv, at.depth);
      if (open >= 1.0) { return vec3f(1.0); }
      // What is solid only confirms the map: most rays end with the leaves,
      // and there are none in most of what lies in shadow.
      gi_sorts = GI_THIN;
      let leaves = gi_trace(q, l, gi_params[gi_slice].trace.w, true);
      var through = vec3f(0.0);
      if (leaves.record != 0u && any(leaves.visibility > vec3f(0.0))) {
        gi_sorts = GI_SOLID;
        if (gi_trace(q, l, gi_params[gi_slice].trace.w, true).record == 0u) { through = leaves.visibility; }
      }
      gi_sorts = GI_ALL;
      return mix(through, vec3f(1.0), open);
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

// The rays whose share of the sphere a sampled emitter's light is spread over.
const GI_GLOW_RAYS: f32 = 4.0;

fn gi_glow_spread() -> f32 {
  return GI_GLOW_RAYS * 4.0 * PI / f32(gi_params[gi_slice].slice.y - GI_FIXED_RAYS);
}

// The share of the light of the emitter at `record`, `t` metres off, that the
// rays that meet it bring. All of it where it fills the sphere enough for
// several to; of a small one none, for one ray in many thousands would, with
// thousands of times the room's light, and the few probes it chanced on lit
// the ground round them white, others at every spacing. Those are sampled
// instead (`gi_glows`).
fn gi_met(record: u32, t: f32) -> f32 {
  let glow = gi_bvh[record + 5u];
  if (glow.w <= 0.0 || luma(glow.rgb) * glow.w <= gi_bvh[gi_params[gi_slice].misc.y].y) { return 1.0; }
  let spread = gi_glow_spread();
  return smoothstep(0.125 * spread, 0.5 * spread, glow.w / max(t * t, 1e-6));
}

// How much an outline (gi_scene.rs) shows along `d` of its space.
fn gi_shown(outline: vec4f, d: vec3f) -> f32 {
  let axes = abs(outline.xyz * d);
  return mix(length(axes), axes.x + axes.y + axes.z, outline.w);
}

// What the small emitters send `o` from round `d`: each spread over a few rays'
// share of the sphere, so that some of them bring its light in every update.
// One is picked, by the light it sends, and must be in sight.
fn gi_glows(o: vec3f, d: vec3f, seed: u32) -> vec3f {
  let list = gi_params[gi_slice].misc.y;
  let count = bitcast<u32>(gi_bvh[list].x);
  let spread = gi_glow_spread();
  let rim = 1.0 - spread / (2.0 * PI);
  var rng = seed ^ 0x9e3779b9u;
  var sum = 0.0;
  var light = vec3f(0.0);
  var weight = 0.0;
  var way = vec4f(0.0);
  var picked = 0u;
  for (var i = 0u; i < count; i++) {
    let at = gi_bvh[list + 1u + 2u * i];
    let to = at.xyz - o;
    let t = length(to);
    if (dot(to, d) <= rim * t) { continue; }
    let record = bitcast<u32>(at.w);
    let unmet = 1.0 - gi_met(record, t);
    if (unmet <= 0.0) { continue; }
    let l = to / t;
    let local = vec3f(dot(gi_bvh[record].xyz, l), dot(gi_bvh[record + 1u].xyz, l), dot(gi_bvh[record + 2u].xyz, l));
    let fills = gi_shown(gi_bvh[list + 2u + 2u * i], local) / (t * t);
    let sent = gi_bvh[record + 5u].rgb * (unmet * fills / spread);
    let w = luma(sent);
    sum += w;
    rng = pcg(rng);
    if (f32(rng & 0xffffffu) * (1.0 / 16777216.0) * sum < w) {
      light = sent;
      weight = w;
      way = vec4f(l, t);
      picked = record;
    }
  }
  if (weight <= 0.0 || gi_trace(o, way.xyz, way.w, false).record != picked) { return vec3f(0.0); }
  return light * (sum / weight);
}

// The field's light at a ray's hit (gi_gather). In a frame that lights its
// probes from nothing, the finest entry holding `p` answers alone: those around
// `p` may have no light yet, which is neither the open sky nor what the wide
// cells over it know from outside, and a room would be lit through its walls.
// Its first bounce finds no light at all: what the probes hold then may be of
// before the walls came.
fn gi_gather_hit(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, open: f32) -> GiSample {
  let jump = bitcast<f32>(gi_params[gi_slice].slice.w);
  if (jump == 0.0) { return gi_gather(p, n, v, open, true); }
  if (jump == 1.0) { return GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 1.0); }
  let entries = min(u32(probe_data.v[GI_HEADER_AT].x), GI_ENTRIES);
  for (var c = 0u; c < entries; c++) {
    let e = gi_entry(c, true, p, n, v);
    if (e.edge <= 0.0) { continue; }
    var known = 1.0;
    let s = gi_cascade(e, p, n, true, &known);
    return GiSample(s.r, s.g, s.b, 1.0);
  }
  return GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0);
}

// The sky's light on a surface at `q` (off it along its normal `n`) the probes
// say nothing of: one ray about `n`, by the cosine, tells whether it stands
// open. A wall under the ground past their reach took the whole day.
fn gi_open_air(q: vec3f, n: vec3f, seed: u32) -> vec3f {
  let a = pcg(seed ^ 0x85ebca6bu);
  let z = f32(a & 0xffffffu) * (2.0 / 16777216.0) - 1.0;
  let turn = f32(pcg(a) & 0xffffffu) * (2.0 * PI / 16777216.0);
  let r = sqrt(max(1.0 - z * z, 0.0));
  let d = safe_normalize(n + vec3f(r * cos(turn), r * sin(turn), z), n);
  return sky_irradiance(n) * frame.params.x * gi_trace(q, d, gi_params[gi_slice].trace.w, true).visibility;
}

// The light leaving the surface hit at `p` (unit world normal `n`), `t`
// along `d`, back along it: its albedo times what reaches it, plus its emission.
fn gi_shade(p: vec3<f32>, n: vec3<f32>, d: vec3<f32>, t: f32, record: u32, color: vec3f, seed: u32) -> vec3<f32> {
  let pigment = gi_bvh[record + 4u];
  // Preserve the reflection/transmission ratio and keep the feedback
  // passive even for a white transmitting card.
  let paths = foliage_pigment(min(pigment.rgb * color, vec3f(1.0)), pigment.w);
  let albedo = paths.reflected;
  let through = paths.transmitted;
  let emissive = gi_bvh[record + 5u].rgb * gi_met(record, t);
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
  // The bounces before: the probes' light where the hit is, slightly less
  // than all of it so the feedback converges (Wicked's 0.95); past the
  // probes, the environment's.
  let bounce = gi_gather_hit(p, n, -d, t);
  // Artistic gain can brighten the first bounce but must not amplify
  // the previous frame recursively in a white enclosure.
  let feedback = 0.95 / max(1.0, gi_params[gi_slice].trace.z);
  var indirect = gi_eval(bounce, n) * (feedback * bounce.w);
  if (bounce.w < 1.0) { indirect += gi_open_air(q, n, seed) * (1.0 - bounce.w); }
  let rest = luma(direct / PI + albedo * indirect);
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
      let sent = chosen_contrib * ((w_sum / chosen_w) * (f32(lights) / f32(candidates)));
      // Light too little to tell beside the rest there is asked for its shadow
      // now and then, and counts for the times it was not.
      let odds = clamp(luma(sent) / max(GI_TELLS * PI * rest, 1e-30), 0.0625, 1.0);
      rng = pcg(rng);
      if (f32(rng & 0xffffffu) * (1.0 / 16777216.0) < odds) {
        direct += sent * gi_trace(origin, chosen_lv, chosen_dist, true).visibility / odds;
      }
    }
  }
  var diffuse = direct / PI + albedo * indirect;
  if (pigment.w > 0.0) {
    let back = gi_gather_hit(p, -n, d, 0.0);
    diffuse += through * mix(sky_irradiance(-n) * frame.params.x, gi_eval(back, -n) * feedback, back.w);
  }
  return diffuse * gi_params[gi_slice].trace.z + emissive;
}

// The normal of the face `hit` met in the world: by the inverse transform's
// transpose.
fn gi_face(hit: GiHit) -> vec3<f32> {
  let rec = hit.record;
  return normalize(gi_bvh[rec].xyz * hit.normal.x + gi_bvh[rec + 1u].xyz * hit.normal.y + gi_bvh[rec + 2u].xyz * hit.normal.z);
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
  let key = gi_key(w, counts);
  // Inside geometry it only looks whether it still is, and what those rays see
  // is its first light once it is not (gi_blend.wgsl).
  let asleep = state.w == -key;
  if (asleep && ray >= GI_FIXED_RAYS) { return; }
  let lit = asleep || ray >= GI_FIXED_RAYS;
  let fresh = abs(state.w) != key;
  let offset = select(state.xyz, vec3<f32>(0.0), fresh);
  let o = (vec3<f32>(w) + offset) * gi_params[gi_slice].grid0.w;
  let d = gi_ray_dir(ray, rays, gi_params[gi_slice].rotation);
  // The rays that do not turn meet the same leaves every frame.
  let turn = select(0u, pcg(gi_params[gi_slice].misc.x * 9781u), ray >= GI_FIXED_RAYS);
  gi_ray = pcg((flat * rays + ray) ^ turn);
  let hit = gi_trace(o, d, gi_params[gi_slice].trace.w, false);
  var out = vec4<f32>(gi_sky(d), GI_MISS);
  if (hit.record != 0u) {
    let rec = hit.record;
    var n = gi_face(hit);
    let back = dot(n, d) > 0.0;
    if (back && gi_bvh[rec + 3u].y > 0.0) { n = -n; }
    if (back && gi_bvh[rec + 3u].y < 0.0) {
      // Inside geometry: no light, and the distance marked for the
      // relocation and the classification (gi_blend.wgsl).
      out = vec4<f32>(0.0, 0.0, 0.0, -hit.t);
    } else if (!lit) {
      out = vec4<f32>(0.0, 0.0, 0.0, hit.t);
    } else {
      let linear_id = k * rays + ray;
      let seed = pcg(linear_id ^ pcg(gi_params[gi_slice].misc.x * 9781u));
      out = vec4<f32>(gi_shade(o + d * hit.t, n, d, hit.t, rec, gi_hit_color(hit), seed), hit.t);
    }
  }
  // A crown between a probe and a wall filters its light, which this ray
  // brought, and hides none of the wall: measured to the leaves, no probe
  // round a tree saw the wall behind it, and it was drawn black.
  let range = gi_params[gi_slice].blend.x;
  if (hit.record != 0u && hit.t < range && abs(gi_bvh[hit.record + 3u].y) < 1.0) {
    gi_walls = true;
    let wall = gi_trace(o, d, range, false);
    gi_walls = false;
    let inside = wall.record != 0u && gi_bvh[wall.record + 3u].y < 0.0 && dot(gi_face(wall), d) > 0.0;
    out.w = select(range, select(wall.t, -wall.t, inside), wall.record != 0u);
  }
  if (lit && out.w >= 0.0) {
    out += vec4f(gi_glows(o, d, pcg((k * rays + ray) ^ pcg(gi_params[gi_slice].misc.x * 6271u))), 0.0);
  }
  out = vec4<f32>(clamp(out.rgb, vec3<f32>(0.0), vec3<f32>(6.0e4)), out.w);
  gi_rays[k * rays + ray] = out;
}
