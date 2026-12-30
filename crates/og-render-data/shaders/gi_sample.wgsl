// The irradiance field's sampling (field.rs), after gi_common.wgsl: what
// the lit modules (gi_probes.wgsl, through the frame group's bindings 8
// and 4), the probe GI's trace and the screen GI (ssgi.wgsl, through the
// effect group's bindings 7 and 9) read of it. Each declares
// `probe_data` over the field's buffer and `gi_moment_read`, one bilinear
// read of the moments atlas.
//
// A gather weighs the 8 probes around a point in one entry (a region, else
// the finest cascade holding the point) and returns their weighted
// harmonics (GiSample), which are linear in the direction: the caller
// evaluates them along the normal for the diffuse light and along the
// reflected ray for the reflections' stand-in for the sky, and the screen GI takes
// from them exactly what its rays' hits replace.

struct ProbeWords { v: array<vec4<f32>> };

// The probes' irradiance over π around a point, `[c1.xyz, c0]` per
// channel (E/π along n is c0 + c1·n), and w how much of it to take (0
// outside every entry).
struct GiSample {
  r: vec4<f32>,
  g: vec4<f32>,
  b: vec4<f32>,
  w: f32,
};

// `s`'s irradiance over π along `n`, never negative (the harmonics were
// deringed when they were written; a weighted sum of them stays so along
// a unit n). `n` need not be unit: the screen GI evaluates the share its
// rays missed along a shortened direction.
fn gi_eval(s: GiSample, n: vec3<f32>) -> vec3<f32> {
  return max(vec3<f32>(s.r.w + dot(s.r.xyz, n), s.g.w + dot(s.g.xyz, n), s.b.w + dot(s.b.xyz, n)), vec3<f32>(0.0));
}

// The moments a live probe sees along `dir`: one bilinear read of its
// tile `tile` (gi_common.wgsl), whose border folds the octahedron's edges.
fn gi_moments_along(tile: u32, dir: vec3<f32>) -> vec2<f32> {
  let o = gi_tile_origin(tile);
  let texel = vec2<f32>(o.xy) + 1.0 + (oct_encode(dir) * 0.5 + 0.5) * f32(GI_MOMENTS);
  return gi_moment_read(texel / f32(GI_TILES_ROW * GI_TILE), o.z);
}

// Entry `c` of the field seen from `p` for normal `n` along `v` (towards
// the eye): its header rows, the biased point the probes are weighed
// from (off the surface along its normal and towards the eye, so a probe
// test is never made at the surface, where shadowed and lit meet), that
// point in the entry's cells and the entry's weight there (`edge`: 0
// outside it; 1 two cells inside its faces, or one where it is `last`: a
// region, whose box that is, and the cascade that no other lies under).
struct GiEntry {
  r0: vec4<f32>,
  r1: vec4<f32>,
  tile: f32,
  biased: vec3<f32>,
  g: vec3<f32>,
  edge: f32,
};

fn gi_entry(c: u32, last: bool, p: vec3<f32>, n: vec3<f32>, v: vec3<f32>) -> GiEntry {
  let head = probe_data.v[GI_HEADER_AT];
  let at = GI_HEADER_AT + 2u + GI_ENTRY_ROWS * c;
  let r0 = probe_data.v[at];
  let r1 = probe_data.v[at + 1u];
  let tile = probe_data.v[at + 2u].x;
  let biased = p + (n * head.z + v * head.w) * r0.w;
  let g = biased / r0.w - r0.xyz;
  let cmax = r1.xyz - vec3<f32>(1.0);
  let inside = min(min(g.x, min(g.y, g.z)), min(cmax.x - g.x, min(cmax.y - g.y, cmax.z - g.z)));
  let edge = clamp(inside * select(0.5, 1.0, last), 0.0, 1.0);
  return GiEntry(r0, r1, tile, biased, g, edge);
}

// A little light is very visible: a probe's weight with the tiny ones
// crushed, keeping the curve continuous, before the trilinear weights.
fn gi_crushed(weight: f32) -> f32 {
  let crush = 0.2;
  return select(weight, weight * weight * weight / (crush * crush), weight < crush);
}

// Entry `e`'s harmonics at `p` for normal `n`, with `visibility` the live
// probes' distance test (Wicked's ddgi_sample_irradiance, the bias of
// RTXGI's DDGIGetSurfaceBias, which the paper's section 5 describes; a
// baked region's probes take none), normalised; w the entry's edge
// weight, 0 where no probe around p holds its cell yet or every one lies
// inside geometry. `known` is how far the probes see p: under 1 the light
// is faded by it.
fn gi_cascade(e: GiEntry, p: vec3<f32>, n: vec3<f32>, visibility: bool, known: ptr<function, f32>) -> GiSample {
  *known = 1.0;
  var out = GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0);
  let spacing = e.r0.w;
  let counts = vec3<i32>(e.r1.xyz);
  let first = u32(e.r1.w);
  let tested = visibility && e.tile >= 0.0;
  let tile = u32(max(e.tile, 0.0));
  let base = vec3<i32>(floor(e.r0.xyz + floor(e.g)));
  let alpha = fract(e.g);
  // gi_slot and gi_key of the base cell, once: the other corners are one
  // cell further along an axis, wrapping to slot 0 and the next key there
  // (integer division is slow, and eight corners did it eight times).
  let base_slot = gi_slot(base, counts);
  let base_wrap = (base - base_slot) / counts;
  let inv_range = 1.0 / (GI_DEPTH_RANGE * spacing);
  var total = 0.0;
  var seen = 0.0;
  for (var i = 0u; i < 8u; i++) {
    let o = vec3<i32>(vec3<u32>(i, i >> 1u, i >> 2u) & vec3<u32>(1u));
    let w = base + o;
    let past = (base_slot + o) >= counts;
    let slot = select(base_slot + o, vec3<i32>(0), past);
    let cycle = (base_wrap + select(vec3<i32>(0), vec3<i32>(1), past)) & vec3<i32>(255);
    let key = f32(cycle.x + cycle.y * 256 + cycle.z * 65536 + 1);
    let flat = gi_flat(slot, counts);
    let at = first + flat * GI_RECORD;
    let state = probe_data.v[at];
    // A slot holding another cell (the grid just scrolled over it), never
    // traced, or a probe inside geometry is left out.
    if (state.w != key) { continue; }
    let probe = (vec3<f32>(w) + state.xyz) * spacing;
    let trilinear = mix(1.0 - alpha, alpha, vec3<f32>(o));
    var weight = 1.0;
    // The smooth backface test: wrap shading of the direction to the
    // probe, so the probes behind a small detail still count a little.
    let to_probe = safe_normalize(probe - p, n);
    let wrap = (dot(to_probe, n) + 1.0) * 0.5;
    weight *= wrap * wrap + 0.2;
    // One behind the surface's plane lights its other side: past an eighth
    // of a cell it only stands in where nothing in front is seen.
    weight *= clamp(1.0 + 8.0 * dot(probe - p, n) / spacing, 0.05, 1.0);
    var sees = 1.0;
    if (tested) {
      // A texel straddling a window sees both the reveal and the room.
      // Fade on the near side over that spread rather than cutting a hard
      // outline at the mean. On the far side keep the tenth-depth cap:
      // a wide spread must not carry daylight through a roof.
      let from_probe = e.biased - probe;
      let dist = length(from_probe);
      let m = gi_moments_along(tile + flat, from_probe / max(dist, 1e-5));
      let deviation = sqrt(abs(m.y - m.x * m.x));
      let far = max(min(deviation, 0.1 * m.x), 1e-4);
      sees = 1.0 - smoothstep(-1.5 * deviation, far, dist * inv_range - m.x);
      weight *= sees;
    }
    let near = trilinear.x * trilinear.y * trilinear.z;
    seen += gi_crushed(sees) * near;
    // Less than any probe that sees the point, however far behind.
    weight = gi_crushed(max(weight, 0.001)) * near;
    out.r += probe_data.v[at + GI_SH_AT] * weight;
    out.g += probe_data.v[at + GI_SH_AT + 1u] * weight;
    out.b += probe_data.v[at + GI_SH_AT + 2u] * weight;
    total += weight;
  }
  if (total <= 1e-12) { return GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0); }
  // Eight hidden probes still sum to 2.5e-8 after crushing. Normalising
  // that to full strength lights the wall from outside. Fade an unsupported
  // gather to black, keeping its coverage so the sky cannot fill it in. (By
  // what the probes see alone: a leaf turned to a wall has every probe that
  // sees it behind its plane, and is lit by them.)
  *known = select(1.0, min(seen / 0.0005, 1.0), tested);
  let support = *known / total;
  return GiSample(out.r * support, out.g * support, out.b * support, e.edge);
}

// The field's harmonics at `p` for `n` seen along `v`: a region holding p,
// else the finest cascade holding it, each fading into what lies under it
// (the next entry; past the last, the caller's own light) over its outer
// cells, where the two blend. The caller's own is the whole sky's, which a
// cave's roof must not take, so the last cascade fades over its outermost cell
// alone.
//
// A gap narrower than the probes stand apart holds none, and none outside
// sees into it: the strip of roof between two houses was drawn black. What
// is known of it is that `open` metres from p along `v` are clear (to the
// eye, or to the probe whose ray met p; 0: nothing is known), so its light
// is read further out along them, less of it the further it is to come. No
// wall lies between, so a room keeps its own dark.
fn gi_gather(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, open: f32, visibility: bool) -> GiSample {
  var out = GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0);
  let entries = min(u32(probe_data.v[GI_HEADER_AT].x), GI_ENTRIES);
  let regions = u32(probe_data.v[GI_HEADER_AT + 1u].x);
  for (var c = 0u; c < entries; c++) {
    let last = c < regions || c + 1u == entries;
    let e = gi_entry(c, last, p, n, v);
    if (e.edge <= 0.0) { continue; }
    var known = 1.0;
    var s = gi_cascade(e, p, n, visibility, &known);
    if (s.w <= 0.0) { continue; }
    for (var cells = 0.5; known < 1.0 && cells <= 1.5 && cells * e.r0.w <= open; cells += 0.5) {
      let q = p + v * (cells * e.r0.w);
      let further = gi_entry(c, last, q, n, v);
      if (further.edge <= 0.0) { break; }
      var there = 1.0;
      let light = gi_cascade(further, q, n, visibility, &there);
      let share = (1.0 - known) / (1.0 + cells * cells);
      s.r += light.r * share;
      s.g += light.g * share;
      s.b += light.b * share;
      known += (1.0 - known) * there;
    }
    // Under what the entries before it took (front to back).
    let take = s.w * (1.0 - out.w);
    out = GiSample(out.r + s.r * take, out.g + s.g * take, out.b + s.b * take, out.w + take);
    if (out.w >= 0.999) { break; }
  }
  if (out.w <= 0.0) { return out; }
  // Stopped just short of whole, it is whole: a thousandth of the sky is more
  // than all the light deep in a cave, and drew lines there where entries end.
  return GiSample(out.r / out.w, out.g / out.w, out.b / out.w, select(out.w, 1.0, out.w >= 0.999));
}
