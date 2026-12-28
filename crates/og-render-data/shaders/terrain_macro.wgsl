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

// Each octave's turn (cos, sin of 0.3 + 1.13 j radians): each turned
// off the last and off the axes, so value noise's lattice never lines up
// into rows and squares.
const OCTAVE_TURNS: array<vec2<f32>, 6> = array<vec2<f32>, 6>(
  vec2<f32>(0.9553365, 0.2955202), vec2<f32>(0.1403316, 0.9901046), vec2<f32>(-0.8355888, 0.5493554), vec2<f32>(-0.8533559, -0.5213288), vec2<f32>(0.1074034, -0.9942155), vec2<f32>(0.9450054, -0.3270548),
);

// Value noise (and its slope along the plane's own axes) of octave `j` at
// `at` over `period` metres, offset by `seed`.
fn octave_noise(at: vec2<f32>, period: f32, j: u32, seed: vec2<f32>) -> vec3<f32> {
  var turns = OCTAVE_TURNS;
  let c = turns[min(j, 5u)];
  let q = vec2<f32>(c.x * at.x - c.y * at.y, c.y * at.x + c.x * at.y) / period;
  let v = value_noise_d(q + seed);
  return vec3<f32>(v.x, c.x * v.y + c.y * v.z, -c.y * v.y + c.x * v.z);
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
  // Only the planes that show: a wall takes nothing from above.
  if (at.side_w >= 1.0) { return macro_tint_plane(li, at.side, footprint); }
  let t = macro_tint_plane(li, at.top, footprint);
  if (at.side_w <= 0.0) { return t; }
  return mix(t, macro_tint_plane(li, at.side, footprint), at.side_w);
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
fn relief_plane(at: vec2<f32>, footprint: f32, parallax: vec2<f32>) -> vec3<f32> {
  var height = 0.0;
  var slope = vec2<f32>(0.0);
  var ridge = 0.0;
  var seen_sum = 0.0;
  var period = 96.0;
  let octaves = u32(terrain.quality.y);
  for (var j = 0u; j < octaves; j++) {
    let seen = octave_seen(period, footprint);
    if (seen > 0.0) {
      // Project fine rock onto the coarser ridges along the eye ray.
      // The first octave stays anchored to the measured mountain.
      let v = octave_noise(at + height * parallax, period, j, vec2<f32>(f32(j) * 17.13, f32(j) * 5.71));
      // Ridged: spurs where the noise is at its middle, gullies at its
      // ends. A height of a tenth of the period, so every octave adds as
      // much slope. Ease the normal through the crest: a sign flip
      // draws a hard lighting seam across otherwise smooth ground.
      let side = clamp((v.x - 0.5) * 8.0, -1.0, 1.0);
      slope += seen * 0.2 * -side * v.yz;
      let crest = 1.0 - abs(2.0 * v.x - 1.0);
      ridge += seen * crest;
      height += seen * (crest - 0.5) * (0.1 * period);
      seen_sum += seen;
    }
    period *= 0.5;
  }
  if (seen_sum <= 0.0) { return vec3<f32>(0.0, 0.0, 0.5); }
  return vec3<f32>(slope, ridge / seen_sum);
}

// At `at` (macro_at) on ground of normal `n`, a pixel spanning `footprint`
// metres, the layers' blended macro relief `m`.
fn macro_relief(at: MacroAt, n: vec3<f32>, footprint: f32, m: f32, eye: vec3<f32>) -> MacroRelief {
  var o = MacroRelief(vec3<f32>(0.0), 1.0);
  let steep = 1.0 - clamp(abs(n.y), 0.0, 1.0);
  let k = clamp(m, 0.0, 1.0) * smoothstep(0.03, 0.3, steep);
  if (k <= 0.0 || terrain.quality.y < 0.5) { return o; }
  // Bound the tangent offset at grazing angles to avoid stretching the skyline.
  let facing = dot(eye, n);
  let ray = (eye - n * facing) * (k / (1.0 + abs(facing)));
  var bend = vec3<f32>(0.0);
  var ridge = 0.0;
  if (at.side_w < 1.0) {
    let r = relief_plane(at.top, footprint, ray.xz);
    bend += vec3<f32>(-r.x, 0.0, -r.y) * (1.0 - at.side_w);
    ridge += r.z * (1.0 - at.side_w);
  }
  // Across a cliff's face at half the strength: the face's own layers
  // carry its rock near the eye, and the full relief read as melted clay.
  if (at.side_w > 0.0) {
    let r = relief_plane(at.side, footprint, select(ray.xy, ray.zy, at.axis == 1u) * 0.5);
    let b = select(vec3<f32>(-r.x, -r.y, 0.0), vec3<f32>(0.0, -r.y, -r.x), at.axis == 1u);
    bend += b * (0.5 * at.side_w);
    ridge += (0.5 + 0.5 * (r.z - 0.5)) * at.side_w;
  }
  bend *= 3.0 * k;
  o.bend = bend - n * dot(bend, n);
  o.shade = 1.0 + 1.4 * k * (ridge - 0.5);
  return o;
}

// ── Bedding ─────────────────────────────────────────────────────────────
// Far off a layer's maps are one mean colour, and rock on a slope reads as
// sand. A layer with beds (TerrainLayer::bedding) is laid in near level
// ones, thick and thin: hard ones broken into blocks, each turned its own
// way, their tops catching the sky; soft ones worn back, in the shade of
// the hard one above. Four beds together make a bank of the same kind,
// which still shows where a pixel no longer resolves one. None on ground
// gentle enough for soil, and none near the eye, where the layer's maps are
// its rock: a bed there, metres thick on ground that has no such ledge, is a
// patch with a hard edge. They fade in as one shrinks from 110 pixels to 60.

struct Bedded {
  tint: vec3<f32>,
  // What turns the normal (across it).
  bend: vec3<f32>,
};

struct BedRow {
  tint: vec3<f32>,
  // How far the surface turns, up and along the slope.
  turn: vec3<f32>,
};

// The uneven cell `x` falls in, its bounds the whole numbers each moved on
// by up to `sway` of a hash of `row`: its number, and how far `x` is past
// its start and short of its end.
fn uneven_cell(x: f32, sway: f32, row: i32) -> vec3<f32> {
  let c = i32(floor(x));
  let f = x - floor(x);
  let own = sway * hex_hash(vec2<i32>(c, row)).x;
  let side = select(1, -1, f < own);
  let other = sway * hex_hash(vec2<i32>(c + side, row)).x + f32(side);
  return vec3<f32>(f32(c + min(side, 0)), f - min(own, other), max(own, other) - f);
}

// The beds about `thick` metres apart at `at` (macro_at) on ground of normal
// `n`, under a pixel spanning `px` of them. What moves a bed is read over the
// ground plane: along `at.side` all would step where its axis changes.
fn bed_row(at: MacroAt, n: vec3<f32>, thick: f32, px: f32, seed: i32) -> BedRow {
  let top = at.top / thick;
  let up = at.side.y / thick;
  let salt = f32(seed);
  // Rough edges, a slow dip, and a step at each great joint: two sets of
  // them, square to each other, that wind on their way up.
  let rough = (value_noise(top / 0.6 + vec2<f32>(0.0, salt * 3.1)) - 0.5) * (1.0 - smoothstep(0.15, 0.5, px));
  let dip = value_noise(top / 45.0 + vec2<f32>(salt * 7.3, 2.9));
  let great = vec2<f32>(0.9 * top.x + 0.44 * top.y, 0.9 * top.y - 0.44 * top.x) / 4.0
    + 0.16 * sin(vec2<f32>(1.3, 0.9) * up + 9.0 * dip) + 0.2 * rough;
  let step = hex_hash(vec2<i32>(floor(great)) + vec2<i32>(51 + seed, 0)).x - 0.5;
  let cell = uneven_cell(up + 1.5 * dip + 0.45 * step + 0.34 * rough, 0.75, 911 + seed);
  let bed = i32(cell.x);
  let h = hex_hash(vec2<i32>(bed, 477 + seed));
  let hard = smoothstep(0.3, 0.5, h.y);
  let over = smoothstep(0.3, 0.5, hex_hash(vec2<i32>(bed + 1, 477 + seed)).y);
  // Its blocks, counted along x or z, each bed changing over at its own place.
  let on_z = abs(n.x) + 0.7 * (h.x - 0.5) >= abs(n.z);
  let wide = (1.2 + 2.8 * h.z) * max(cell.y + cell.z, 0.6);
  let across = uneven_cell(select(top.x, top.y, on_z) / wide + h.w * 13.0 + 0.3 * rough, 0.7, bed * 31 + 7 + seed);
  let block = hex_hash(vec2<i32>(i32(across.x), bed * 31 + seed));
  // No bed stands out all along.
  let stands = smoothstep(0.12, 0.34, value_noise(top / 5.0 + h.zw * 97.0) + 0.5 * (block.z - 0.5));
  let e = max(0.04, 0.5 * px);
  let shade = over * (1.0 - 0.3 * hard) * (1.0 - smoothstep(0.0, 0.16 + 0.3 * block.w + e, cell.z));
  let lip = hard * (1.0 - smoothstep(0.1, 0.1 + 2.0 * e, cell.y));
  let bench = hard * (1.0 - smoothstep(0.1, 0.22 + e, cell.z));
  let joint = hard * block.w * block.w * (1.0 - smoothstep(0.02, 0.02 + 1.6 * e, min(across.y, across.z) * wide));
  let bright = (1.0 + 0.5 * (h.y - 0.5) + stands * (0.34 * hard * (block.x - 0.5) - 0.3 * (1.0 - hard)))
    * (1.0 - 0.75 * stands * shade) * (1.0 - 0.5 * stands * joint) * (1.0 - 0.25 * stands * lip);
  let warm = 0.12 * (h.w - 0.5);
  let along = stands * 1.3 * hard * (block.z - 0.5);
  return BedRow(
    bright * vec3<f32>(1.0 + warm, 1.0, 1.0 - warm),
    vec3<f32>(select(along, 0.0, on_z), stands * (bench - shade + 0.7 * hard * (block.y - 0.5)), select(0.0, along, on_z)),
  );
}

// Layer `li`'s beds at `at` (macro_at) on ground of normal `n`, a pixel
// spanning `footprint` metres on the ground and `across` metres across the
// view (how near the eye is, whichever way a face turns), `share` of them.
fn bedding(li: u32, at: MacroAt, n: vec3<f32>, footprint: f32, across: f32, share: f32) -> Bedded {
  var o = Bedded(vec3<f32>(1.0), vec3<f32>(0.0));
  let thick = terrain.layers[li].shape.z;
  let off = 1.0 - smoothstep(60.0, 110.0, thick / max(across, 1e-4));
  let k = share * off * smoothstep(0.06, 0.24, 1.0 - abs(n.y));
  if (thick <= 0.0 || k <= 0.0) { return o; }
  var turn = vec3<f32>(0.0);
  var each = thick;
  for (var j = 0; j < 2; j++) {
    let seen = k * octave_seen(each, footprint);
    if (seen > 0.0) {
      let row = bed_row(at, n, each, footprint / each, j);
      o.tint *= mix(vec3<f32>(1.0), row.tint, seen);
      turn += seen * row.turn;
    }
    each *= 4.0;
  }
  o.bend = 0.7 * (turn - n * dot(turn, n));
  return o;
}

// ── A layer without maps ────────────────────────────────────────────────
// Its colour alone would read as paint: it takes a grain instead. A value
// noise in four octaves from two of its repeats down to a twentieth of one
// (patches, then clods) shades its colour (the broadest leaning warmer or
// cooler) and bends its normal by the slopes of all but the broadest. On it
// lie loose stones in three sizes, down to a 480th of a repeat, gathered in
// drifts. Each octave and size fades out as a pixel stops resolving it (so
// the far bake's mean colour is the layer's own). A steep face is rock instead
// (`rock_plane`).

struct Grain {
  tint: vec3<f32>,
  // The slope it adds along the plane's axes.
  slope: vec2<f32>,
};

struct Stones {
  // How much of the pixel is stone, and of the ground under one's edge.
  cover: f32,
  under: f32,
  // Its own tone, -1 to 1, and its face's slope.
  tone: f32,
  slope: vec2<f32>,
};

// Broken stones, at most one to a cell of `period` metres, a `share` of the
// cells having one. Each has five straight sides at uneven distances, a flat
// top that lies its own way and a steep edge, so light alone tells them apart.
// The middle size (`j` 4) reach less than a cell from their cell's middle: the
// nearest four hold every one over the point. The others keep inside their
// cell, for a quarter of the price: the large are too few to show its rows, the
// finest too small.
fn stones(at: vec2<f32>, period: f32, j: u32, share: f32, footprint: f32) -> Stones {
  var turns = OCTAVE_TURNS;
  let c = turns[j];
  let q = vec2<f32>(c.x * at.x - c.y * at.y, c.y * at.x + c.x * at.y) / period + vec2<f32>(31.7, 11.3) * f32(j);
  let apart = j != 4u;
  let first = floor(q - select(0.5, 0.0, apart));
  var o = Stones(0.0, 0.0, 0.0, vec2<f32>(0.0));
  for (var k = 0u; k < select(4u, 1u, apart); k++) {
    let cell = first + vec2<f32>(f32(k & 1u), f32(k >> 1u));
    let h = hex_hash(vec2<i32>(cell));
    if (h.z >= share) { continue; }
    let own = h.z / share;
    let radius = select(0.2, 0.12, apart) + select(0.3, 0.22, apart) * h.w * h.w;
    let off = q - (cell + 0.5 + select(0.8, 1.0 - 2.2 * radius, apart) * (h.xy - 0.5));
    // Past its furthest corner and the dark under it.
    if (dot(off, off) > 6.0 * radius * radius) { continue; }
    let turn = 2.0 * PI * fract(h.w * 64.0);
    let t = vec2<f32>(cos(turn), sin(turn));
    let p = vec2<f32>(dot(t, off), (t.x * off.y - t.y * off.x) / (0.55 + 0.45 * own)) / radius;
    // The side it is nearest to: how far out (1 its edge), and which way.
    var side = vec3<f32>(p.x * (1.0 + 0.35 * h.x), 1.0, 0.0);
    let b = vec3<f32>(-0.6 * p.x + 0.8 * p.y * (1.0 + 0.3 * h.y), -0.6, 0.8);
    if (b.x > side.x) { side = b; }
    let d = vec3<f32>(-0.6 * p.x - 0.8 * p.y * (1.25 - 0.3 * h.x), -0.6, -0.8);
    if (d.x > side.x) { side = d; }
    let e = vec3<f32>(0.45 * p.x + 0.95 * p.y, 0.45, 0.95);
    if (e.x > side.x) { side = e; }
    let g = vec3<f32>(0.45 * p.x - 0.95 * p.y * (0.85 + 0.3 * h.y), 0.45, -0.95);
    if (g.x > side.x) { side = g; }
    let soft = max(footprint / (period * radius), 0.08);
    let cover = 1.0 - smoothstep(1.0 - soft, 1.0 + 0.5 * soft, side.x);
    let edge = smoothstep(0.45, 0.75, side.x);
    let fall = vec2<f32>(t.x * side.y - t.y * side.z, t.y * side.y + t.x * side.z);
    let slope = 1.2 * (1.0 - 0.6 * edge) * (h.xy - 0.5) - 0.9 * edge * fall;
    o.under = max(o.under, 1.0 - smoothstep(1.0, 1.6, side.x));
    o.tone = mix(o.tone, 2.0 * own - 1.0, cover);
    o.slope = mix(o.slope, slope, cover);
    o.cover = max(o.cover, cover);
  }
  o.under *= 1.0 - o.cover;
  o.slope = vec2<f32>(c.x * o.slope.x + c.y * o.slope.y, -c.y * o.slope.x + c.x * o.slope.y);
  return o;
}

fn grain_plane(li: u32, at: vec2<f32>, footprint: f32) -> Grain {
  let tile = 1.0 / max(terrain.layers[li].mapping.x, 1e-6);
  let period = array<f32, 4>(2.0 * tile, 0.5 * tile, tile / 6.0, tile / 20.0);
  let amount = array<f32, 4>(0.16, 0.12, 0.09, 0.07);
  // A bump a twelfth of the period high, the finer ones steeper.
  let steep = array<f32, 4>(0.0, 0.1, 0.1, 0.14);
  var shade = 1.0;
  var warm = 0.0;
  var bare = 0.0;
  var gather = 0.5;
  var slope = vec2<f32>(0.0);
  for (var j = 0u; j < 4u; j++) {
    let seen = octave_seen(period[j], footprint);
    // The rest are finer still.
    if (seen <= 0.0) { break; }
    let v = octave_noise(at, period[j], j, vec2<f32>(f32(j) * 31.7 + f32(li) * 7.9, f32(j) * 11.3));
    shade += seen * amount[j] * 2.0 * (v.x - 0.5);
    if (j == 0u) { warm = seen * 0.12 * (v.x - 0.5) * 2.0; }
    if (j == 2u) { gather = v.x; }
    slope += seen * steep[j] * v.yz;
  }
  let size = array<f32, 3>(tile / 45.0, tile / 170.0, tile / 480.0);
  let share = array<f32, 3>(0.34, 0.55, 0.6);
  for (var j = 0u; j < 3u; j++) {
    // Down to a pixel and a half: ground seen aslant is blurred by its longer
    // side, and the finest go with the frame's own filter.
    let seen = octave_seen(size[j], 0.5 * footprint);
    if (seen <= 0.0) { break; }
    let s = stones(at, size[j], j + 3u, share[j] * (0.35 + 1.3 * gather), footprint);
    shade += seen * (0.18 * s.tone * s.cover - 0.16 * s.under);
    slope = mix(slope, 0.8 * s.slope, seen * s.cover);
    bare = max(bare, seen * s.cover);
  }
  // A stone is as light as the ground and mostly grey: it is green on no meadow.
  let own = max(terrain.layers[li].color.rgb, vec3<f32>(1e-3));
  let tint = mix(vec3<f32>(1.0), luma(own) / own, 0.7 * bare);
  return Grain(shade * tint * vec3<f32>(1.0 + warm, 1.0, 1.0 - warm), slope);
}

// A wall's: bare weathered rock, whatever the layer is on the level. Seven
// octaves from two of its repeats down to a 330th. The broader are ridged,
// each slid along the ridges of the one before, so they run together into
// ledges and hollows; the finer are its grain. All shade its colour as much as
// they turn its normal, since a wall away from the sun shows its colour alone.
// Water has run down it in dark streaks.
fn rock_plane(li: u32, at: vec2<f32>, footprint: f32) -> Grain {
  let tile = 1.0 / max(terrain.layers[li].mapping.x, 1e-6);
  let period = array<f32, 7>(2.0, 0.6, 0.21, 0.075, 0.026, 0.009, 0.003);
  let amount = array<f32, 7>(0.4, 0.33, 0.3, 0.3, 0.4, 0.36, 0.28);
  let steep = array<f32, 7>(0.0, 0.26, 0.32, 0.32, 0.2, 0.2, 0.18);
  let flat_beds = vec2<f32>(1.0, 1.35);
  var shade = 1.0;
  var warm = 0.0;
  var slope = vec2<f32>(0.0);
  var slide = 0.0;
  for (var j = 0u; j < 7u; j++) {
    let each = period[j] * tile;
    let seen = octave_seen(each, footprint);
    // The rest are finer still.
    if (seen <= 0.0) { break; }
    let q = at * flat_beds + slide * each * vec2<f32>(1.2, -0.8);
    let v = octave_noise(q, each, j, vec2<f32>(f32(j) * 31.7 + f32(li) * 7.9, f32(j) * 11.3));
    let turn = seen * steep[j] * v.yz * flat_beds;
    if (j == 0u || j > 3u) {
      shade *= 1.0 + seen * amount[j] * (v.x - 0.5);
      slope += turn;
      slide = select(0.0, v.x - 0.5, j == 0u);
      if (j == 0u) { warm = seen * 0.2 * (v.x - 0.5); }
    } else {
      let crest = 1.0 - abs(2.0 * v.x - 1.0);
      shade *= 1.0 + seen * amount[j] * (crest - 0.64);
      slope -= turn * clamp((v.x - 0.5) * 6.0, -1.0, 1.0);
      slide = crest - 0.5;
    }
  }
  let run = octave_seen(0.11 * tile, footprint);
  if (run > 0.0) {
    let streak = value_noise(at / (tile * vec2<f32>(0.11, 1.7)));
    let wet = value_noise(at / (tile * vec2<f32>(0.45, 1.1)) + vec2<f32>(7.0, 3.0));
    shade *= 1.0 + run * (0.030 - 0.38 * smoothstep(0.45, 0.95, streak) * smoothstep(0.4, 0.8, wet));
  }
  return Grain(shade * vec3<f32>(1.0 + warm, 1.0, 1.0 - warm), slope);
}

struct LayerGrain {
  tint: vec3<f32>,
  normal: vec3<f32>,
};

// The grain of layer `li` at `at` (macro_at) on ground of normal `n`.
// Loose ground lies no steeper than some 45 degrees: from there to 53 it gives
// way to rock.
fn layer_grain(li: u32, at: MacroAt, n: vec3<f32>, footprint: f32) -> LayerGrain {
  var tint = vec3<f32>(0.0);
  var bend = vec3<f32>(0.0);
  let wall = smoothstep(0.29, 0.4, 1.0 - abs(n.y));
  if (wall < 1.0) {
    let g = grain_plane(li, at.top, footprint);
    tint += g.tint * (1.0 - wall);
    bend += vec3<f32>(-g.slope.x, 0.0, -g.slope.y) * (1.0 - wall);
  }
  if (wall > 0.0) {
    // Down to a pixel and a half, as the stones: walls are seen aslant too.
    let g = rock_plane(li, at.side, 0.5 * footprint);
    tint += g.tint * wall;
    bend += select(vec3<f32>(-g.slope.x, -g.slope.y, 0.0), vec3<f32>(0.0, -g.slope.y, -g.slope.x), at.axis == 1u) * wall;
  }
  return LayerGrain(tint, normalize(n + bend - n * dot(bend, n)));
}
