// The terrain's layers, shared by its lit and shadow modules (after
// terrain.wgsl): each layer sampled at a point (its projections and
// hex-tiling, terrain_layers' layer_albedo reading its texture or its
// array layer), and which layers a point blends and by how much. Nothing
// here reads the pass's own group 0, so the lit and shadow passes take
// the same layers at the same point (the drawn displacement,
// terrain_vertex.wgsl, is the same in both).

fn layer_albedo(i: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
  switch i {
    case 0u: { return textureSampleGrad(albedo0, layer_sampler, uv, dx, dy); }
    case 1u: { return textureSampleGrad(albedo1, layer_sampler, uv, dx, dy); }
    case 2u: { return textureSampleGrad(albedo2, layer_sampler, uv, dx, dy); }
    default: { return textureSampleGrad(albedo3, layer_sampler, uv, dx, dy); }
  }
}

fn layer_dimensions(i: u32) -> vec2<f32> {
  switch i {
    case 0u: { return vec2<f32>(textureDimensions(albedo0)); }
    case 1u: { return vec2<f32>(textureDimensions(albedo1)); }
    case 2u: { return vec2<f32>(textureDimensions(albedo2)); }
    default: { return vec2<f32>(textureDimensions(albedo3)); }
  }
}

// xyz: the tangent-space normal, w: the map's alpha (its cell's id,
// `cell_tone`).
fn layer_normal_map(i: u32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
  var t: vec4<f32>;
  switch i {
    case 0u: { t = textureSampleGrad(normal0, layer_sampler, uv, dx, dy); }
    case 1u: { t = textureSampleGrad(normal1, layer_sampler, uv, dx, dy); }
    case 2u: { t = textureSampleGrad(normal2, layer_sampler, uv, dx, dy); }
    default: { t = textureSampleGrad(normal3, layer_sampler, uv, dx, dy); }
  }
  return layer_normal_texel(i, t);
}

// A normal map's texel `t` as layer_normal_map gives it. A map of x and y
// alone (BC5, EAC RG11: what a `kind normal` texture is on an adapter that
// has them; the 4 in mapping.w) reads its blue as 0, so its z is rebuilt
// from them, as pbr_fs.wgsl rebuilds a material's: read as stored it was
// -1, a normal into the ground (no sunlight on a layer read from above)
// and, hex-tiled, a slope twenty times too steep (taps_normal divides by
// z, held at 0.05).
fn layer_normal_texel(i: u32, t: vec4<f32>) -> vec4<f32> {
  var n = t.xyz * 2.0 - 1.0;
  if ((u32(terrain.layers[i].mapping.w) & 4u) != 0u) {
    n.z = sqrt(max(1.0 - dot(n.xy, n.xy), 0.0));
  }
  return vec4<f32>(n, t.w);
}

// The mean slope of layer `i`'s normal map: its smallest mip, the box
// filter's average of the whole map, as a slope (xy over z). A surface that
// repeats has none (its height comes back to where it started, so its
// slopes sum to nothing), so a map that has one carries a tilt its scan
// left in it (Poly Haven's snow_02: 13 degrees), and `taps_normal` takes it
// out: left in, every repeat leans the ground one way under the light, and
// each hexagon of the anti-tiling, turning its copy, leans its own way: a
// honeycomb of lighter and darker cells, plainest from afar, where the
// taps read the map's high mips and little but that mean is left. 0 for a
// map without mips, whose mean is not known.
fn layer_normal_tilt(i: u32) -> vec2<f32> {
  var t = vec4<f32>(0.5, 0.5, 1.0, 1.0);
  switch i {
    case 0u: { t = normal_mean(normal0); }
    case 1u: { t = normal_mean(normal1); }
    case 2u: { t = normal_mean(normal2); }
    default: { t = normal_mean(normal3); }
  }
  return mean_tilt(i, t);
}

fn normal_mean(map: texture_2d<f32>) -> vec4<f32> {
  let levels = textureNumLevels(map);
  if (levels < 2u) { return vec4<f32>(0.5, 0.5, 1.0, 1.0); }
  return textureSampleLevel(map, layer_sampler, vec2<f32>(0.5), f32(levels - 1u));
}

fn mean_tilt(i: u32, t: vec4<f32>) -> vec2<f32> {
  let m = layer_normal_texel(i, t).xyz;
  return m.xy / max(m.z, 0.05);
}

// The weight of a rule over [lo, hi] faded over `fade` on both sides.
fn band(x: f32, lo: f32, hi: f32, fade: f32) -> f32 {
  let f = max(fade, 1e-4);
  return smoothstep(lo - f, lo, x) * (1.0 - smoothstep(hi, hi + f, x));
}

struct LayerSample {
  albedo: vec4<f32>,   // rgb colour, a: height
  normal: vec3<f32>,   // world normal with the layer's detail
};

// ── Projections ─────────────────────────────────────────────────────────
// A layer is sampled by three projections blended by the normal
// (`triplanar`), or by the two facing the surface most (biplanar, after
// Quílez, "Biplanar mapping", 2020: two taps instead of three, and never
// the projection seen edge-on, whose texels smear into streaks on a
// steep face whatever the filtering). Its weights give the projection
// from above alone while the normal's other components stay under 1/√3
// (ground up to about 35°), so gentle ground takes one tap and a steep
// face the side projection faded in. Planes: 0 xz (seen along y), 1 zy
// (along x), 2 xy (along z). Every projection's normal is whiteout
// blended about its plane's axis.
struct Projection {
  planes: vec4<u32>,
  w: vec4<f32>,
  count: u32,
};

// The plane seen along axis `a` (0 x, 1 y, 2 z).
fn axis_plane(a: u32) -> u32 {
  return select(select(2u, 0u, a == 1u), 1u, a == 0u);
}

// How a layer's maps are laid on a face: the normal its projections are
// chosen by, and `under`: how much of the point is under the ground's
// surface (a stamp's face in a cave, 0 to 1), where surface-only layers
// do not show.
struct Lay {
  n: vec3<f32>,
  under: f32,
};

// The height field's own: by its normal `n`.
fn ground_lay(n: vec3<f32>) -> Lay {
  return Lay(n, 0.0);
}

fn layer_projection(li: u32, lay: Lay) -> Projection {
  let n = lay.n;
  var o: Projection;
  o.planes = vec4<u32>(0u);
  o.w = vec4<f32>(0.0);
  o.count = 0u;
  if (terrain.layers[li].mapping.y > 0.5) {
    let n2 = n * n;
    var w = n2 * n2;
    w = w / max(w.x + w.y + w.z, 1e-5);
    o.planes = vec4<u32>(1u, 0u, 2u, 0u);
    o.w = vec4<f32>(w, 0.0);
    o.count = 3u;
    return o;
  }
  let a = abs(n);
  let major = select(select(2u, 1u, a.y >= a.z), 0u, a.x >= a.y && a.x >= a.z);
  let o1 = (major + 1u) % 3u;
  let o2 = (major + 2u) % 3u;
  let median = select(o2, o1, a[o1] >= a[o2]);
  // Quílez's weights: each projection from where it starts to matter
  // (the normal's component past 1/√3), normalised.
  var bw = clamp((vec2<f32>(a[major], a[median]) - 0.5773) / (1.0 - 0.5773), vec2<f32>(0.0), vec2<f32>(1.0));
  bw = bw / max(bw.x + bw.y, 1e-5);
  o.planes[0] = axis_plane(major);
  o.w[0] = bw.x;
  o.count = 1u;
  if (bw.y > 0.0) {
    o.planes[1] = axis_plane(median);
    o.w[1] = bw.y;
    o.count = 2u;
  }
  return o;
}

fn plane_of(v: vec3<f32>, plane: u32) -> vec2<f32> {
  if (plane == 1u) { return v.zy; }
  if (plane == 2u) { return v.xy; }
  return v.xz;
}

// ── Anti-tiling ─────────────────────────────────────────────────────────
// Hex-tiling (Mikkelsen, "Practical Real-Time Hex-Tiling", JCGT 11(2),
// 2022; ported from mmikk/hextile-demo's hextiling.h, MIT, licence in
// third_party/hextile/): the plane is cut into a lattice of hexagons, each
// a copy of the texture turned and moved by its own hash, every point
// blending the three hexagons around it by its barycentric weights to the
// seventh power, scaled towards the brighter tap so the seams do not go
// grey. Differences from the demo: the hash is pcg2d on integer cell ids
// (not sin) and the turn comes from it, and the lattice is placed from
// the world's zero by f64 values the CPU computes per frame
// (TerrainLayerGpu.hex, hex_base), so the hexagons stay where they are
// on the ground when the frame's origin moves.

const HEX_SCALE: f32 = 3.4641016; // 2√3: the demo's hexagons per repeat

// Jarzynski & Olano, "Hash Functions for GPU Rendering" (JCGT 2020): pcg2d.
fn pcg2d(v: vec2<u32>) -> vec2<u32> {
  var u = v * 1664525u + 1013904223u;
  u.x += u.y * 1664525u;
  u.y += u.x * 1664525u;
  u = u ^ (u >> vec2<u32>(16u));
  u.x += u.y * 1664525u;
  u.y += u.x * 1664525u;
  u = u ^ (u >> vec2<u32>(16u));
  return u;
}

// Four numbers in [0, 1) from a cell's ids.
fn hex_hash(v: vec2<i32>) -> vec4<f32> {
  let a = pcg2d(bitcast<vec2<u32>>(v));
  let b = pcg2d(a ^ vec2<u32>(0x9e3779b9u, 0x85ebca6bu));
  return vec4<f32>(vec4<u32>(a, b) >> vec4<u32>(8u)) / 16777216.0;
}

// A lattice vertex (skewed ids) as a point of uv.
fn hex_centre(v: vec2<f32>) -> vec2<f32> {
  return vec2<f32>(v.x + 0.5 * v.y, 0.8660254 * v.y) / HEX_SCALE;
}

fn turn2(v: vec2<f32>, c: vec2<f32>) -> vec2<f32> {
  return vec2<f32>(c.x * v.x - c.y * v.y, c.y * v.x + c.x * v.y);
}

// The taps one plane takes of a layer's maps: one (plain) or three
// (hex-tiling), with the uv `far` times coarser (the distance blend).
struct PlaneTaps {
  uv: array<vec2<f32>, 3>,
  dx: array<vec2<f32>, 3>,
  dy: array<vec2<f32>, 3>,
  turn: array<vec2<f32>, 3>,  // each tap's turn: cos, sin
  seed: vec3<f32>,            // each tap's own number in [0, 1) (0 without hex-tiling)
  w: vec3<f32>,               // the barycentric weights (hex), or (1, 0, 0)
  n: u32,
  coarse_uv: vec2<f32>,
  coarse_dx: vec2<f32>,
  coarse_dy: vec2<f32>,
};

struct HexTap {
  uv: vec2<f32>,
  dx: vec2<f32>,
  dy: vec2<f32>,
  turn: vec2<f32>,
  seed: f32,
};

// The most a hexagon of a side projection (zy, xy) turns, in radians:
// 5°, so a layer's horizontal bedding, courses and strata stay level
// across the face instead of breaking into a pinwheel of patches.
const HEX_BEDDED_TURN: f32 = 0.08726646;

// One hexagon's tap: `v` its vertex relative to the origin's cell,
// `base` that cell's ids, `u` the point's uv from the origin, `mf` the
// origin's offset from its cell's centre and `c` that centre's uv. On a
// side projection (`bedded`, its uv's y the world's up) a hexagon turns
// by HEX_BEDDED_TURN at most and moves only along the face, so a bed
// carries on at its own height from one hexagon into the next.
fn hex_tap(v: vec2<f32>, base: vec2<i32>, u: vec2<f32>, mf: vec2<f32>, c: vec2<f32>, strength: f32, gx: vec2<f32>, gy: vec2<f32>, bedded: bool) -> HexTap {
  let h = hex_hash(vec2<i32>(v) + base);
  let reach = select(PI, HEX_BEDDED_TURN, bedded);
  let angle = (h.x * 2.0 - 1.0) * reach * strength;
  let turn = vec2<f32>(cos(angle), sin(angle));
  let back = vec2<f32>(turn.x, -turn.y);
  let cen = hex_centre(v);
  let shift = select(h.zw, vec2<f32>(h.z, 0.0), bedded);
  var o: HexTap;
  o.uv = turn2(u + mf - cen, back) + c + cen + shift;
  o.dx = turn2(gx, back);
  o.dy = turn2(gy, back);
  o.turn = turn;
  o.seed = h.y;
  return o;
}

const HEX_PRUNE: f32 = 0.002;

fn hex_pow7(w: vec3<f32>) -> vec3<f32> {
  let w2 = w * w;
  return w2 * w2 * w2 * w;
}

fn plane_taps(li: u32, plane: u32, p: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>) -> PlaneTaps {
  let k = terrain.layers[li].mapping.x;
  let u = plane_of(p, plane) * k;
  let gx = plane_of(dpx, plane) * k;
  let gy = plane_of(dpy, plane) * k;
  var t: PlaneTaps;
  let coarse = 1.0 / max(terrain.layers[li].fine.y, 1.0);
  t.coarse_uv = u * coarse + plane_of(terrain.layers[li].coarse.xyz, plane);
  t.coarse_dx = gx * coarse;
  t.coarse_dy = gy * coarse;
  if (terrain.layers[li].look.x <= 0.0) {
    t.n = 1u;
    t.uv[0] = u + plane_of(terrain.layers[li].offset.xyz, plane);
    t.dx[0] = gx;
    t.dy[0] = gy;
    t.turn[0] = vec2<f32>(1.0, 0.0);
    t.seed = vec3<f32>(0.0);
    t.w = vec3<f32>(1.0, 0.0, 0.0);
    return t;
  }
  let hf = terrain.layers[li].hex[plane];
  var base = terrain.layers[li].hex_base[0].xy;
  if (plane == 1u) { base = terrain.layers[li].hex_base[0].zw; }
  if (plane == 2u) { base = terrain.layers[li].hex_base[1].xy; }
  // The demo's TriangleGrid, from the origin's cell.
  let st = u * HEX_SCALE;
  let sk = vec2<f32>(st.x - 0.57735027 * st.y, 1.15470054 * st.y) + hf.xy;
  let id = floor(sk);
  let f = sk - id;
  let z = 1.0 - f.x - f.y;
  let s = step(0.0, -z);
  let s2 = 2.0 * s - 1.0;
  let bary = max(vec3<f32>(-z * s2, s - f.y * s2, s - f.x * s2), vec3<f32>(0.0));
  let w7 = hex_pow7(bary);
  var w = w7 / max(w7.x + w7.y + w7.z, 1e-12);
  t.n = 3u;
  let mf = hex_centre(hf.xy);
  let strength = clamp(terrain.layers[li].look.x, 0.0, 1.0);
  // The three hexagons in one loop: one copy of the tap's code (DXC
  // inlines every call, so three calls compiled three copies). Taps with
  // normalized w^7 weight below HEX_PRUNE contribute < 0.5% even after
  // luminance modulation and skip hex ALU and texture fetches altogether.
  let cells = array<vec2<f32>, 3>(vec2<f32>(s, s), vec2<f32>(s, 1.0 - s), vec2<f32>(1.0 - s, s));
  for (var j = 0u; j < 3u; j++) {
    if (w[j] < HEX_PRUNE) {
      w[j] = 0.0;
      t.uv[j] = vec2<f32>(0.0);
      t.dx[j] = vec2<f32>(0.0);
      t.dy[j] = vec2<f32>(0.0);
      t.turn[j] = vec2<f32>(1.0, 0.0);
      t.seed[j] = 0.0;
      continue;
    }
    let h = hex_tap(id + cells[j], base, u, mf, hf.zw, strength, gx, gy, plane != 0u);
    t.uv[j] = h.uv;
    t.dx[j] = h.dx;
    t.dy[j] = h.dy;
    t.turn[j] = h.turn;
    t.seed[j] = h.seed;
  }
  t.w = w / max(w.x + w.y + w.z, 1e-12);
  return t;
}

// The hexagons' weights from their barycentric ones alone (no albedo to
// weigh by): already sharpened to w^7 and pruned in `plane_taps`.
fn hex_weights(t: PlaneTaps) -> vec3<f32> {
  return t.w;
}

struct TapsAlbedo {
  albedo: vec4<f32>,
  w: vec3<f32>,  // the hexagons' final weights, which the normal taps reuse
};

// A plane's albedo (and height in alpha): its taps blended, then the
// coarse tap (`far`) mixed in by `coarse`.
fn taps_albedo(i: u32, t: PlaneTaps, coarse: f32) -> TapsAlbedo {
  // The taps' reads (up to 3, skipping pruned weights), then the
  // coarse one (3, where `coarse` asks), in one loop (one copy
  // of the read: DXC inlines every call).
  var c: array<vec4<f32>, 4>;
  let taps = select(3u, 1u, t.n == 1u);
  for (var j = 0u; j < 4u; j++) {
    if (j == 3u && coarse <= 0.0) { break; }
    if (j >= taps && j < 3u) { continue; }
    if (j < 3u && t.w[j] <= 0.0) {
      c[j] = vec4<f32>(0.0);
      continue;
    }
    let k = min(j, 2u);
    let far = j == 3u;
    c[j] = layer_albedo(i, select(t.uv[k], t.coarse_uv, far), select(t.dx[k], t.coarse_dx, far), select(t.dy[k], t.coarse_dy, far));
  }
  var o: TapsAlbedo;
  if (t.n == 1u) {
    o.albedo = c[0];
    o.w = vec3<f32>(1.0, 0.0, 0.0);
  } else {
    let c0 = c[0];
    let c1 = c[1];
    let c2 = c[2];
    let lum = vec3<f32>(luma(c0.rgb), luma(c1.rgb), luma(c2.rgb));
    var w = mix(vec3<f32>(1.0), lum, 0.6) * t.w;
    w = w / max(w.x + w.y + w.z, 1e-12);
    o.albedo = c0 * w.x + c1 * w.y + c2 * w.z;
    o.w = w;
  }
  if (coarse > 0.0) {
    o.albedo = mix(o.albedo, c[3], 0.5 * coarse);
  }
  return o;
}

// Layer `i`'s height (its albedo's alpha) at world point `p` of normal
// `n`, over the footprint `dpx`, `dpy` (its projections and hexagons as
// the lit pass samples them, without the distant quarter-frequency
// blend, which depends on the eye); -1 without an albedo map.
fn layer_height(i: u32, p: vec3<f32>, n: vec3<f32>, dpx: vec3<f32>, dpy: vec3<f32>) -> f32 {
  if ((u32(terrain.layers[i].mapping.w) & 1u) == 0u) { return -1.0; }
  let proj = layer_projection(i, ground_lay(n));
  var a = 0.0;
  for (var k = 0u; k < proj.count; k++) {
    let t = plane_taps(i, proj.planes[k], p, dpx, dpy);
    a += taps_albedo(i, t, 0.0).albedo.a * proj.w[k];
  }
  return a;
}

// A cell's tone (`TerrainLayer::cell_variation` `s`): its id `c` (the
// normal map's alpha) turned into a brightness and a warmth, each a
// whole number of periods over 0 to 1, so a map without ids (opaque, 1)
// or a cell given 0 keeps its colour, and a texel filtered between two
// cells takes a tone between theirs (an id hashed into a tone flickered
// along every joint the filter blended). Per-cell variation, as
// stochastic tile shaders give each tile of a sampled layout its own
// tone (Substance's tile sampler and Unreal's per-instance random, keyed
// by the tile's id texture): a field of setts, flags or tiles laid in
// one texture reads as stones of different quarries.
fn cell_tone(c: f32, s: f32) -> vec3<f32> {
  let a = 2.0 * PI * c;
  let bright = 1.0 + s * 0.25 * sin(3.0 * a);
  let warm = s * 0.2 * sin(5.0 * a);
  return bright * vec3<f32>(1.0 + warm, 1.0 + 0.3 * warm, 1.0 - warm);
}

struct TapsNormal {
  normal: vec3<f32>,  // tangent space
  tone: vec3<f32>,    // the taps' cells' tones (`cell_tone`), blended
};

// A plane's tangent-space normal: its taps' slopes turned back with their
// hexagons and blended by `w`, and its cells' tones, each hexagon's id
// moved by its own number (so the copies of one cell differ).
fn taps_normal(i: u32, t: PlaneTaps, w: vec3<f32>) -> TapsNormal {
  let s = clamp(terrain.layers[i].coarse.w, 0.0, 1.0);
  // The taps' reads (up to 3, skipping pruned weights) in one loop.
  var m: array<vec4<f32>, 3>;
  let taps = select(3u, 1u, t.n == 1u);
  for (var j = 0u; j < taps; j++) {
    if (j < 3u && w[j] <= 0.0) {
      m[j] = vec4<f32>(0.0, 0.0, 1.0, 1.0);
      continue;
    }
    m[j] = layer_normal_map(i, t.uv[j], t.dx[j], t.dy[j]);
  }
  // The map's own tilt (layer_normal_tilt), taken out of every tap's slope
  // in the map's frame, before its hexagon turns it.
  let tilt = layer_normal_tilt(i);
  var o: TapsNormal;
  if (t.n == 1u) {
    o.normal = vec3<f32>(m[0].xy - tilt * m[0].z, m[0].z);
    o.tone = cell_tone(m[0].w, select(s, 0.0, m[0].w == 1.0));
    return o;
  }
  var d = vec2<f32>(0.0);
  var tone = vec3<f32>(0.0);
  for (var j = 0u; j < 3u; j++) {
    let wj = w[j];
    if (wj <= 0.0) { continue; }
    let mj = m[j];
    d += turn2(mj.xy / max(mj.z, 0.05) - tilt, t.turn[j]) * wj;
    tone += cell_tone(mj.w + t.seed[j], select(s, 0.0, mj.w == 1.0)) * wj;
  }
  o.normal = normalize(vec3<f32>(d, 1.0));
  o.tone = tone;
  return o;
}

// A plane's tangent-space normal `m` as a world normal about `n`:
// whiteout blending about the plane's axis.
fn plane_normal(plane: u32, m: vec3<f32>, n: vec3<f32>, strength: f32) -> vec3<f32> {
  if (plane == 1u) {
    let t = vec3<f32>(m.xy * strength + n.zy, abs(m.z) * n.x);
    return t.zyx;
  }
  if (plane == 2u) {
    return vec3<f32>(m.xy * strength + n.xy, abs(m.z) * n.z);
  }
  let t = vec3<f32>(m.xy * strength + n.xz, abs(m.z) * n.y);
  return t.xzy;
}


// The four layers a pixel blends: the strongest raw weights (control map
// times the slope and altitude rules, a surface-only layer's times the
// share of the point over the ground), ties to the lower layer, and those
// weights; with four layers or fewer, every layer. Where nothing shows
// (no weight past the height blend's floor, or a sum near 0), the first
// layer alone (`fallback`).
struct LayerPick {
  ids: vec4<u32>,
  w: vec4<f32>,
  n: u32,
  fallback: bool,
};

fn pick_layers(p: vec3<f32>, n: vec3<f32>, c: array<vec4<f32>, 4>, under: f32) -> LayerPick {
  let count = min(u32(terrain.origin.w), 16u);
  // A face turned past vertical (a stamp's overhang, the underside of an
  // arch) is as steep as a slope rule can name: it takes what a vertical
  // face takes, never the fallback's first layer.
  let angle = min(degrees(acos(clamp(n.y, -1.0, 1.0))), 90.0);
  let altitude = p.y - terrain.origin.y;
  var pick: LayerPick;
  pick.ids = vec4<u32>(0u, 1u, 2u, 3u);
  pick.w = vec4<f32>(-1.0);
  var top = 0.0;
  var sum = 0.0;
  for (var i = 0u; i < count; i++) {
    let slope = terrain.layers[i].slope;
    let alt = terrain.layers[i].altitude;
    let surface = (u32(terrain.layers[i].mapping.w) & 8u) != 0u;
    let w = c[i / 4u][i % 4u] * band(angle, slope.x, slope.y, slope.z) * band(altitude, alt.x, alt.y, alt.z)
      * select(1.0, 1.0 - under, surface);
    top = max(top, w);
    sum += w;
    // Insert below every weight at least as large (ties keep the lower layer first).
    var at = 4u;
    for (var k = 0u; k < 4u; k++) {
      if (at == 4u && w > pick.w[k]) { at = k; }
    }
    if (at < 4u) {
      for (var k = 3u; k > at; k--) {
        pick.w[k] = pick.w[k - 1u];
        pick.ids[k] = pick.ids[k - 1u];
      }
      pick.w[at] = w;
      pick.ids[at] = i;
    }
  }
  pick.n = min(count, 4u);
  pick.w = max(pick.w, vec4<f32>(0.0));
  let hb = terrain.params.x;
  pick.fallback = select((sum < 1e-4), (top <= 1e-3), (hb > 0.0));
  if (pick.fallback) {
    pick.ids = vec4<u32>(0u, 1u, 2u, 3u);
    pick.w = vec4<f32>(1.0, 0.0, 0.0, 0.0);
    pick.n = min(count, 1u);
  }
  return pick;
}

// The picked layers' weights (summing to 1), sharpened by their heights:
// each layer keeps what its weight plus its height (times the terrain's
// height blend) reaches within its window of the highest, the window
// 0.15 narrowed by the layer's height contrast (to a tenth at 1). A
// cover layer's height leans (by its `cover`) to the inverse of the
// others' weighted height, so it fills their hollows before their
// crests, as snow, silt and puddles settle (the height-lerp layering
// of Frostbite's terrain, Andersson 2007, and Unreal's height blends,
// with the base height inverted for accumulation).
fn blend_weights(pick: LayerPick, heights_of: vec4<f32>) -> vec4<f32> {
  var w = pick.w;
  let hb = terrain.params.x;
  if (hb > 0.0 && !pick.fallback) {
    // What a cover settles into: the other layers' height, weighted.
    var under = 0.0;
    var under_w = 0.0;
    for (var k = 0u; k < 4u; k++) {
      if (k < pick.n && w[k] > 1e-3) {
        let o = 1.0 - clamp(terrain.layers[pick.ids[k]].look.z, 0.0, 1.0);
        under += heights_of[k] * w[k] * o;
        under_w += w[k] * o;
      }
    }
    under = select(0.5, under / under_w, under_w > 1e-4);
    var ha = vec4<f32>(-1e9);
    var top = -1e9;
    for (var k = 0u; k < 4u; k++) {
      if (k < pick.n && w[k] > 1e-3) {
        let cover = clamp(terrain.layers[pick.ids[k]].look.z, 0.0, 1.0);
        ha[k] = w[k] + mix(heights_of[k], 1.0 - under, cover) * hb;
        top = max(top, ha[k]);
      }
    }
    for (var k = 0u; k < 4u; k++) {
      let contrast = clamp(terrain.layers[pick.ids[k]].look.y, 0.0, 1.0);
      w[k] = max(ha[k] - (top - 0.15 * (1.0 - 0.9 * contrast)), 0.0);
    }
  }
  let sum = w.x + w.y + w.z + w.w;
  if (sum < 1e-4) { return vec4<f32>(1.0, 0.0, 0.0, 0.0); }
  return w / sum;
}

