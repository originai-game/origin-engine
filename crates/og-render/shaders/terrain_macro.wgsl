// The terrain's macro look (terrain_look.wgsl, the stamps and the far
// bake, terrain_far_bake.wgsl): a layer's slow drift of tone over the
// ground (its macro tint), the macro relief of slopes, and the grain of a
// layer without maps. After terrain_layers.wgsl (hex_hash).
//
// Each reads a value noise of the world's position (the frame's origin
// added back, so it stays put when the origin moves) along the plane that
// faces the surface: the ground's from above, and on steep faces the side
// one facing it, blended over the slope where the side fades in, so a
// cliff takes the noise across its face instead of one row of it
// stretched down the fall line.

fn value_noise(x: vec2<f32>) -> f32 {
  let i = floor(x);
  let f = x - i;
  let u = f * f * (3.0 - 2.0 * f);
  let c = vec2<i32>(i);
  // The cell's four corners' hashes in one loop (one copy of the hash).
  var h = vec4<f32>(0.0);
  for (var j = 0u; j < 4u; j++) {
    h[j] = hex_hash(c + vec2<i32>(i32(j & 1u), i32(j >> 1u))).x;
  }
  return mix(mix(h.x, h.y, u.x), mix(h.z, h.w, u.x), u.y);
}

// Value noise and its slope along x and y (`value_noise`'s, with
// derivatives).
fn value_noise_d(x: vec2<f32>) -> vec3<f32> {
  let i = floor(x);
  let f = x - i;
  let u = f * f * (3.0 - 2.0 * f);
  let du = 6.0 * f * (1.0 - f);
  let c = vec2<i32>(i);
  var h = vec4<f32>(0.0);
  for (var j = 0u; j < 4u; j++) {
    h[j] = hex_hash(c + vec2<i32>(i32(j & 1u), i32(j >> 1u))).x;
  }
  let k = h.x - h.y - h.z + h.w;
  return vec3<f32>(
    h.x + (h.y - h.x) * u.x + (h.z - h.x) * u.y + k * u.x * u.y,
    du.x * ((h.y - h.x) + k * u.y),
    du.y * ((h.z - h.x) + k * u.x),
  );
}

// Where a surface reads the macro noise: its world position along the
// ground plane (`top`, x and z) and along the side plane facing it
// (`side`: z and y facing x, x and y facing z; `axis` 1 or 2 as
// terrain_layers.wgsl's planes), with the side's share.
struct MacroAt {
  top: vec2<f32>,
  side: vec2<f32>,
  side_w: f32,
  axis: u32,
};

// `world`: the point with the frame's origin added back; `n` its ground's
// normal. The side comes in from about 45° and is whole from 60°.
fn macro_at(world: vec3<f32>, n: vec3<f32>) -> MacroAt {
  var o: MacroAt;
  o.top = world.xz;
  o.axis = select(2u, 1u, abs(n.x) >= abs(n.z));
  o.side = select(world.xy, world.zy, o.axis == 1u);
  o.side_w = smoothstep(0.5, 0.7, 1.0 - abs(n.y));
  return o;
}

// The share an octave of `period` metres keeps under a pixel spanning
// `footprint` metres: whole while it spans 8 pixels, gone under 3 (never
// aliasing; as the ground nears, the finer ones come in).
fn octave_seen(period: f32, footprint: f32) -> f32 {
  return smoothstep(3.0, 8.0, period / max(footprint, 1e-4));
}

// ── Macro tint ──────────────────────────────────────────────────────────
// What keeps a field of one layer from reading as one tint from afar: a
// slow drift of brightness over 5 to 16 of the layer's repeats, and
// patches over 40 of them leaning towards its macroColor.

fn macro_tint_plane(li: u32, at: vec2<f32>, footprint: f32) -> vec3<f32> {
  let m = clamp(terrain.layers[li].look.w, 0.0, 1.0);
  let tile = 1.0 / max(terrain.layers[li].mapping.x, 1e-6);
  let q = at / tile;
  // Three octaves in one loop (one copy of the noise's code): the slow
  // drift's two, then the hue's; an octave a pixel cannot resolve stands
  // at its mean.
  let scale = array<f32, 3>(16.0, 5.0, 40.0);
  let shift = array<vec2<f32>, 3>(vec2<f32>(0.0), vec2<f32>(17.3, 5.1), vec2<f32>(3.1, 41.7));
  var v: array<f32, 3>;
  for (var j = 0u; j < 3u; j++) {
    v[j] = mix(0.5, value_noise(q / scale[j] + shift[j]), octave_seen(scale[j] * tile, footprint));
  }
  let slow = v[0] * 0.65 + v[1] * 0.35;
  let bright = 1.0 + m * 0.6 * (slow - 0.5);
  // The patches lean towards the layer's macroColor, smoothly over the
  // noise's upper half so they read as patches, not a wash.
  let lean = m * smoothstep(0.3, 0.75, v[2]);
  return bright * mix(vec3<f32>(1.0), terrain.layers[li].macro_color.rgb, lean);
}

// Layer `li`'s macro tint at `at` (macro_at) under a pixel spanning
// `footprint` metres.
fn macro_tint(li: u32, at: MacroAt, footprint: f32) -> vec3<f32> {
  if (terrain.layers[li].look.w <= 0.0) { return vec3<f32>(1.0); }
  var t = macro_tint_plane(li, at.top, footprint);
  if (at.side_w > 0.0) {
    t = mix(t, macro_tint_plane(li, at.side, footprint), at.side_w);
  }
  return t;
}

// ── Macro relief ────────────────────────────────────────────────────────
// Far off, a slope keeps only its height field's shape: its layers' maps
// filter down to their mean colour and a flat normal, and a mountain reads
// as smooth clay. Its layers' macro relief lays gullies and spurs over it:
// a ridged value noise in up to six octaves (RenderQuality.terrain: 96 m
// down to 3 m; 96 to 24 m at medium; none at low), each faded in while
// its period spans several pixels, bending the normal by its slope and
// shading the albedo lighter on its spurs, darker in its gullies. Not on
// level ground, where fields and floors lie; on a cliff along its face.

struct MacroRelief {
  // What turns the normal (across it).
  bend: vec3<f32>,
  // What multiplies the albedo.
  shade: f32,
};

// The ridged octaves' slope (xy, along the plane's axes) and their mean
// ridge (z), over a plane's coordinates `at`.
fn relief_plane(at: vec2<f32>, footprint: f32) -> vec3<f32> {
  var slope = vec2<f32>(0.0);
  var ridge = 0.0;
  var seen_sum = 0.0;
  var period = 96.0;
  let octaves = u32(terrain.quality.y);
  for (var j = 0u; j < octaves; j++) {
    let seen = octave_seen(period, footprint);
    if (seen > 0.0) {
      let v = value_noise_d(at / period + vec2<f32>(f32(j) * 17.13, f32(j) * 5.71));
      // Ridged: spurs where the noise is at its middle, gullies at its
      // ends. A height of a tenth of the period, so every octave adds as
      // much slope.
      let side = select(-1.0, 1.0, v.x >= 0.5);
      slope += seen * 0.2 * -side * v.yz;
      ridge += seen * (1.0 - abs(2.0 * v.x - 1.0));
      seen_sum += seen;
    }
    period *= 0.5;
  }
  if (seen_sum <= 0.0) { return vec3<f32>(0.0, 0.0, 0.5); }
  return vec3<f32>(slope, ridge / seen_sum);
}

// At `at` (macro_at) on ground of normal `n`, a pixel spanning `footprint`
// metres, the layers' blended macro relief `m`.
fn macro_relief(at: MacroAt, n: vec3<f32>, footprint: f32, m: f32) -> MacroRelief {
  var o = MacroRelief(vec3<f32>(0.0), 1.0);
  let steep = 1.0 - clamp(abs(n.y), 0.0, 1.0);
  let k = clamp(m, 0.0, 1.0) * smoothstep(0.03, 0.3, steep);
  if (k <= 0.0 || terrain.quality.y < 0.5) { return o; }
  var bend = vec3<f32>(0.0);
  var ridge = 0.0;
  if (at.side_w < 1.0) {
    let r = relief_plane(at.top, footprint);
    bend += vec3<f32>(-r.x, 0.0, -r.y) * (1.0 - at.side_w);
    ridge += r.z * (1.0 - at.side_w);
  }
  if (at.side_w > 0.0) {
    let r = relief_plane(at.side, footprint);
    let b = select(vec3<f32>(-r.x, -r.y, 0.0), vec3<f32>(0.0, -r.y, -r.x), at.axis == 1u);
    bend += b * at.side_w;
    ridge += r.z * at.side_w;
  }
  bend *= 5.0 * k;
  o.bend = bend - n * dot(bend, n);
  o.shade = 1.0 + 1.4 * k * (ridge - 0.5);
  return o;
}

// ── A layer without maps ────────────────────────────────────────────────
// Its colour alone would read as paint: it takes a grain instead, a value
// noise in three octaves at two, a half and a sixth of its repeat (clods
// and patches, then grit), shading its colour by up to a fifth either way
// and bending its normal by the finer two's slopes, each octave fading out
// as a pixel stops resolving it (so the far bake's mean colour is the
// layer's own).

struct Grain {
  shade: f32,
  // The slope it adds along the plane's axes.
  slope: vec2<f32>,
};

fn grain_plane(li: u32, at: vec2<f32>, footprint: f32) -> Grain {
  let tile = 1.0 / max(terrain.layers[li].mapping.x, 1e-6);
  let period = array<f32, 3>(2.0 * tile, 0.5 * tile, tile / 6.0);
  let amount = array<f32, 3>(0.18, 0.12, 0.1);
  var o = Grain(1.0, vec2<f32>(0.0));
  for (var j = 0u; j < 3u; j++) {
    let seen = octave_seen(period[j], footprint);
    if (seen <= 0.0) { continue; }
    let v = value_noise_d(at / period[j] + vec2<f32>(f32(j) * 31.7 + f32(li) * 7.9, f32(j) * 11.3));
    o.shade += seen * amount[j] * 2.0 * (v.x - 0.5);
    if (j > 0u) {
      // A bump a twentieth of the period high.
      o.slope += seen * 0.05 * v.yz;
    }
  }
  return o;
}

// The grain of layer `li` at `at` (macro_at) on ground of normal `n`: x
// the albedo's shade, yzw the world normal.
fn layer_grain(li: u32, at: MacroAt, n: vec3<f32>, footprint: f32) -> vec4<f32> {
  var shade = 0.0;
  var bend = vec3<f32>(0.0);
  if (at.side_w < 1.0) {
    let g = grain_plane(li, at.top, footprint);
    shade += g.shade * (1.0 - at.side_w);
    bend += vec3<f32>(-g.slope.x, 0.0, -g.slope.y) * (1.0 - at.side_w);
  }
  if (at.side_w > 0.0) {
    let g = grain_plane(li, at.side, footprint);
    shade += g.shade * at.side_w;
    bend += select(vec3<f32>(-g.slope.x, -g.slope.y, 0.0), vec3<f32>(0.0, -g.slope.y, -g.slope.x), at.axis == 1u) * at.side_w;
  }
  return vec4<f32>(shade, normalize(n + bend - n * dot(bend, n)));
}
