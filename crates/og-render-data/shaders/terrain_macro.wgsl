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

// The nearest of eight ways, level, to the one a slope of normal `n` faces.
fn nearest_way(n: vec3<f32>) -> vec2<f32> {
  let m = abs(n.xz);
  // (tan 22.5 degrees parts the four along the axes from the diagonals.)
  return normalize(sign(n.xz) * step(vec2<f32>(0.4142), m / max(m.yx, vec2<f32>(1e-6))) + vec2<f32>(0.0, 1e-6));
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
// A layer without maps has them on its walls at every distance, and in depth
// near the eye (`wall_face`).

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

// Where a point lies in its bed and that bed's block, both counted in beds.
struct BedPlace {
  // uneven_cell's, up the pile.
  cell: vec3<f32>,
  // How far the nearest joint of its bed is.
  gap: f32,
  // Whether the block runs along z, or x.
  on_z: bool,
  // The bed's own chances, and the block's.
  h: vec4<f32>,
  block: vec4<f32>,
  // How hard it is, how hard the one above, and how far it stands out here.
  hard: f32,
  over: f32,
  stands: f32,
};

// How far beds about `thick` metres apart lie moved up at `at` (macro_at) by
// the slow dip they share (counted in beds).
fn bed_dip(at: MacroAt, thick: f32, seed: i32) -> f32 {
  return value_noise(at.top / (45.0 * thick) + vec2<f32>(f32(seed) * 7.3, 2.9));
}

// Among the beds about `thick` metres apart at `at` (macro_at) on ground of
// normal `n`, under a pixel spanning `px` of them, `dip` bed_dip's. What moves
// a bed is read over the ground plane: along `at.side` all would step where
// its axis changes. A bare `wall` is seen from near by: its beds break
// straighter, into blocks of more uneven lengths, by joints that lean each its
// own way and do not all run through.
fn bed_place(at: MacroAt, n: vec3<f32>, thick: f32, px: f32, seed: i32, dip: f32, wall: bool) -> BedPlace {
  let top = at.top / thick;
  let up = at.side.y / thick;
  let salt = f32(seed);
  // Rough edges, a slow dip, and a step at each great joint: two sets of
  // them, square to each other, that wind on their way up.
  let rough = select(1.0, 0.5, wall) * (value_noise(top / 0.6 + vec2<f32>(0.0, salt * 3.1)) - 0.5) * (1.0 - smoothstep(0.15, 0.5, px));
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
  let wide = select(1.2 + 2.8 * h.z, 0.9 + 5.0 * h.z * h.z, wall) * max(cell.y + cell.z, 0.6);
  let along = select(top.x, top.y, on_z);
  let height = cell.y / max(cell.y + cell.z, 1e-4);
  let lean = select(0.0, 0.6 * sin(1.7 * along + 50.0 * h.w) * (height - 0.5), wall);
  let across = uneven_cell((along + lean) / wide + h.w * 13.0 + 0.3 * rough, select(0.7, 0.95, wall), bed * 31 + 7 + seed);
  let ends = select(1.0, 0.65 + 0.55 * sin(2.3 * along + 70.0 * h.x), wall);
  let gap = min(across.y, across.z) * wide + 0.5 * smoothstep(ends, ends + 0.2, height);
  let block = hex_hash(vec2<i32>(i32(across.x), bed * 31 + seed));
  // No bed stands out all along.
  let stands = smoothstep(0.12, 0.34, value_noise(top / 5.0 + h.zw * 97.0) + 0.5 * (block.z - 0.5));
  return BedPlace(cell, gap, on_z, h, block, hard, over, stands);
}

fn bed_row(at: MacroAt, n: vec3<f32>, thick: f32, px: f32, seed: i32, wall: bool) -> BedRow {
  let b = bed_place(at, n, thick, px, seed, bed_dip(at, thick, seed), wall);
  let e = max(0.04, 0.5 * px);
  let shade = b.over * (1.0 - 0.3 * b.hard) * (1.0 - smoothstep(0.0, 0.16 + 0.3 * b.block.w + e, b.cell.z));
  let lip = b.hard * (1.0 - smoothstep(0.1, 0.1 + 2.0 * e, b.cell.y));
  let bench = b.hard * (1.0 - smoothstep(0.1, 0.22 + e, b.cell.z));
  let joint = b.hard * b.block.w * b.block.w * (1.0 - smoothstep(0.02, 0.02 + 1.6 * e, b.gap));
  let bright = (1.0 + 0.5 * (b.h.y - 0.5) + b.stands * (0.34 * b.hard * (b.block.x - 0.5) - 0.3 * (1.0 - b.hard)))
    * (1.0 - 0.75 * b.stands * shade) * (1.0 - 0.5 * b.stands * joint) * (1.0 - 0.25 * b.stands * lip);
  let warm = 0.12 * (b.h.w - 0.5);
  let along = b.stands * 1.3 * b.hard * (b.block.z - 0.5);
  return BedRow(
    bright * vec3<f32>(1.0 + warm, 1.0, 1.0 - warm),
    vec3<f32>(select(along, 0.0, b.on_z), b.stands * (bench - shade + 0.7 * b.hard * (b.block.y - 0.5)), select(0.0, along, b.on_z)),
  );
}

// Whether layer `li` has no maps: loose ground on the level, and rock with
// beds of its own from where that no longer lies (`wall_share`).
fn unmapped(li: u32) -> bool {
  return (u32(terrain.layers[li].mapping.w) & 3u) == 0u;
}

// How much of ground of normal `n` in a layer without maps is rock: loose
// ground lies no steeper than some 41 degrees, and from 45 all is, roofs too.
fn wall_share(n: vec3<f32>) -> f32 {
  return smoothstep(0.245, 0.293, 1.0 - n.y);
}

// ── A wall's depth ──────────────────────────────────────────────────────
// The beds of a layer without maps stand out of its wall and lie back in it.
// The clipmap's points lie apart by their distance over the ground, metres
// down a steep face, and cannot carry a bed; so each pixel follows its ray
// into the rock to the bed it meets, which the near ones hide behind
// themselves and shift against as the eye moves. The wall's outline, its depth
// and what it casts stay the ground's.

// Where along its way in a ray looks for the rock.
const WALL_STEPS: u32 = 7u;

// How far a wall whose beds are `thick` metres apart is drawn in depth,
// `across` metres to a pixel: none where it would shift them by less than a few.
fn wall_depth(thick: f32, across: f32) -> f32 {
  return 1.0 - smoothstep(0.012, 0.03, across / max(thick, 1e-4));
}

struct WallFace {
  at: MacroAt,
  // How far back it lies, 0 the outermost to 1.
  sunk: f32,
};

// How far a bed about `thick` metres high lies back at `at` (macro_at), 0 the
// outermost to 1: hard ones stand out by their blocks, no two alike, soft ones
// are worn back between them.
fn bed_sunk(at: MacroAt, n: vec3<f32>, thick: f32, px: f32, dip: f32) -> f32 {
  let b = bed_place(at, n, thick, px, 0, dip, true);
  let worn = max(0.05, 1.5 * px);
  let edge = smoothstep(0.0, worn, min(b.cell.y, b.cell.z));
  let joint = smoothstep(0.0, worn, b.gap);
  let out = mix(-0.35, (0.25 + 0.4 * b.block.x) * (0.4 + 0.6 * joint), b.hard);
  return 0.65 - (0.35 + 0.65 * b.stands) * edge * out;
}

// Where the ray to `eye` (a direction) from `world` on a wall of normal `n`
// in layer `li` meets its rock, `across` metres to a pixel.
fn wall_face(li: u32, world: vec3<f32>, at: MacroAt, n: vec3<f32>, eye: vec3<f32>, across: f32, share: f32) -> WallFace {
  var o = WallFace(at, 0.0);
  let thick = terrain.layers[li].shape.z;
  let px = across / max(thick, 1e-4);
  let k = share * wall_share(n) * wall_depth(thick, across);
  if (!unmapped(li) || k <= 0.0) { return o; }
  // Bounded where the wall is seen aslant, and flat at its outline: there the
  // ray would run along the beds and smear them.
  let facing = max(dot(eye, n), 0.3);
  let deep = 0.45 * min(thick, 1.6) * k * smoothstep(0.08, 0.5, dot(eye, n));
  let run = (eye - n * dot(eye, n)) * (-deep / facing);
  let dip = bed_dip(at, thick, 0);
  var last = 0.0;
  var last_over = -1.0;
  for (var j = 1u; j <= WALL_STEPS; j++) {
    let t = f32(j) / f32(WALL_STEPS);
    let here = macro_at(world + run * t, n);
    let over = t - bed_sunk(here, n, thick, px, dip);
    if (over >= 0.0 || j == WALL_STEPS) {
      // Between the last point before the rock and the first in it.
      let hit = mix(last, t, clamp(last_over / min(last_over - over, -1e-4), 0.0, 1.0));
      o.at = macro_at(world + run * hit, n);
      o.sunk = k * hit;
      break;
    }
    last = t;
    last_over = over;
  }
  return o;
}

// Layer `li`'s beds at `at` (macro_at) on ground of normal `n`, a pixel
// spanning `footprint` metres on the ground and `across` metres across the
// view (how near the eye is, whichever way a face turns), `share` of them.
fn bedding(li: u32, at: MacroAt, n: vec3<f32>, footprint: f32, across: f32, share: f32) -> Bedded {
  var o = Bedded(vec3<f32>(1.0), vec3<f32>(0.0));
  let thick = terrain.layers[li].shape.z;
  let bare = unmapped(li);
  let off = select(1.0 - smoothstep(60.0, 110.0, thick / max(across, 1e-4)), 1.0, bare);
  let k = share * off * select(smoothstep(0.06, 0.24, 1.0 - abs(n.y)), wall_share(n), bare);
  if (thick <= 0.0 || k <= 0.0) { return o; }
  var turn = vec3<f32>(0.0);
  // In a bare wall's beds lie thinner ones.
  var each = select(thick, 0.25 * thick, bare);
  for (var j = select(0, -1, bare); j < 2; j++) {
    // Nor its banks of four where the beds themselves stand out.
    let bank = select(1.0, 1.0 - wall_depth(thick, across), bare && j == 1);
    let seen = k * bank * octave_seen(each, footprint);
    if (seen > 0.0) {
      let row = bed_row(at, n, each, footprint / each, j, bare);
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

// The grain and pits of any rock (terrain/rock_detail.rs), all layers' alike:
// red how light it is, green and blue its slope along the map's axes.
@group(1) @binding(11) var rock_map: texture_2d<f32>;

// Layer `li`'s fine grain at `at` in a rock's plane, `strength` of it: the map
// repeated `detail` times in one of the layer's. Every patch of wall some two
// repeats wide reads another part of it, so none is seen to come back.
fn rock_detail(li: u32, at: vec2<f32>, footprint: f32, strength: f32) -> vec3<f32> {
  let repeat = 1.0 / max(terrain.layers[li].mapping.x * terrain.layers[li].shape.x, 1e-6);
  // Its widest grain is some twentieth of a repeat.
  let seen = strength * octave_seen(repeat / 16.0, footprint);
  if (seen <= 0.0) { return vec3<f32>(0.0); }
  let uv = at / repeat;
  let level = log2(max(footprint / repeat * f32(textureDimensions(rock_map).x), 1.0));
  let part = 9.0 * value_noise(uv * 0.6 + vec2<f32>(f32(li) * 3.7, 19.1));
  // Each patch is as rough as it has weathered; where two meet, nothing so
  // small shows the join.
  let h = hex_hash(vec2<i32>(i32(round(part)), 613));
  let read = textureSampleLevel(rock_map, layer_sampler, uv + h.xy, level).xyz - 0.5;
  // (The slopes are held over 1.5.)
  return seen * (0.7 + 0.55 * h.z) * read * vec3<f32>(2.0, 3.0, 3.0);
}

// A wall's: bare weathered rock, whatever the layer is on the level. Five
// octaves from two of its repeats down to a 40th. The broader are ridged,
// each slid along the ridges of the one before, so they run together into
// ledges and hollows; the finer are its grain. All shade its colour as much as
// they turn its normal, since a wall away from the sun shows its colour alone.
// Water has run down it in dark streaks, where it is `upright` (0 a level one, to 1).
fn rock_plane(li: u32, at: vec2<f32>, footprint: f32, upright: f32) -> Grain {
  let tile = 1.0 / max(terrain.layers[li].mapping.x, 1e-6);
  let period = array<f32, 5>(2.0, 0.6, 0.21, 0.075, 0.026);
  let amount = array<f32, 5>(0.4, 0.33, 0.3, 0.3, 0.4);
  let steep = array<f32, 5>(0.0, 0.26, 0.32, 0.32, 0.2);
  let flat_beds = vec2<f32>(1.0, 1.35);
  var shade = 1.0;
  var warm = 0.0;
  var slope = vec2<f32>(0.0);
  var slide = 0.0;
  // Where water has run: the second octave's own patches.
  var wet = 0.0;
  for (var j = 0u; j < 5u; j++) {
    let each = period[j] * tile;
    let seen = octave_seen(each, footprint);
    // The rest are finer still.
    if (seen <= 0.0) { break; }
    let q = at * flat_beds + slide * each * vec2<f32>(1.2, -0.8);
    let v = octave_noise(q, each, j, vec2<f32>(f32(j) * 31.7 + f32(li) * 7.9, f32(j) * 11.3));
    if (j == 1u) { wet = v.x; }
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
  let run = upright * octave_seen(0.11 * tile, footprint);
  if (run > 0.0) {
    let streak = value_noise(at / (tile * vec2<f32>(0.11, 1.7)));
    shade *= 1.0 + run * (0.030 - 0.38 * smoothstep(0.45, 0.95, streak) * smoothstep(0.4, 0.8, wet));
  }
  return Grain(shade * vec3<f32>(1.0 + warm, 1.0, 1.0 - warm), slope);
}

struct LayerGrain {
  tint: vec3<f32>,
  // Its normal (`rock_grain`: what turns it).
  normal: vec3<f32>,
};

// The grain of bare rock at `at` (macro_at), read in a plane that lies as the
// rock does: along the nearest of eight ways to its strike, and up a wall or up
// a slope of 45 degrees (or one that hangs over as far), whichever `n` is nearer
// to. A level top's or roof's plane is level. Where `n` is near two of any, one runs into
// the other: rock that bends would part there. Read along x or z and straight up,
// a slope that faces between those drew its grain out to nearly twice its length.
// The finest (`rock_detail`, `fine` of it) is read once, in the nearest plane.
fn rock_grain(li: u32, at: MacroAt, n: vec3<f32>, footprint: f32, fine: f32) -> LayerGrain {
  let p = vec3<f32>(at.top.x, at.side.y, at.top.y);
  // In eighths of a turn.
  let way = atan2(n.z, n.x) * 1.2732395;
  let past = smoothstep(0.45, 0.55, fract(way));
  // (sin 22.5 degrees.)
  let sloped = smoothstep(0.35, 0.42, abs(n.y));
  let lean = select(0.70711, -0.70711, n.y >= 0.0);
  var o = LayerGrain(vec3<f32>(0.0), vec3<f32>(0.0));
  let nearest = round(way) * 0.7853982;
  var right = vec3<f32>(-sin(nearest), 0.0, cos(nearest));
  var rise = vec3<f32>(0.0, 1.0, 0.0);
  if (sloped > 0.5) { rise = vec3<f32>(lean * right.z, 0.70711, -lean * right.x); }
  if (abs(n.y) > 0.92) {
    right = vec3<f32>(1.0, 0.0, 0.0);
    rise = vec3<f32>(0.0, 0.0, 1.0);
  }
  let d = rock_detail(li, vec2<f32>(dot(p, right), dot(p, rise)), footprint, fine);
  let bend = d.y * right + d.z * rise;
  let level = smoothstep(0.87, 0.97, abs(n.y));
  if (level > 0.0) {
    let g = rock_plane(li, p.xz, footprint, 0.0);
    o = LayerGrain(level * g.tint, -level * vec3<f32>(g.slope.x, 0.0, g.slope.y));
  }
  for (var j = 0u; j < 4u; j++) {
    let next = (j & 1u) == 1u;
    let k = (1.0 - level) * select(1.0 - past, past, next) * select(1.0 - sloped, sloped, j > 1u);
    if (k <= 0.0) { continue; }
    let turn = (way - fract(way) + select(0.0, 1.0, next)) * 0.7853982;
    let out = vec2<f32>(cos(turn), sin(turn));
    let along = vec3<f32>(-out.y, 0.0, out.x);
    let up = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(lean * out.x, 0.70711, lean * out.y), j > 1u);
    let g = rock_plane(li, vec2<f32>(dot(p, along), dot(p, up)), footprint, 1.0);
    o.tint += k * g.tint;
    o.normal -= k * (g.slope.x * along + g.slope.y * up);
  }
  o.tint *= max(1.0 + d.x, 0.2);
  o.normal -= bend;
  return o;
}

// The grain of layer `li` at `at` (macro_at) on ground of normal `n`, laid as
// `lay` says, with `fine` of the detail near the eye.
fn layer_grain(li: u32, at: MacroAt, n: vec3<f32>, lay: Lay, footprint: f32, fine: f32) -> LayerGrain {
  var tint = vec3<f32>(0.0);
  var bend = vec3<f32>(0.0);
  let wall = mix(wall_share(n), 1.0, lay.rock);
  if (wall < 1.0) {
    let g = grain_plane(li, at.top, footprint);
    tint += g.tint * (1.0 - wall);
    bend += vec3<f32>(-g.slope.x, 0.0, -g.slope.y) * (1.0 - wall);
  }
  if (wall > 0.0) {
    // Down to a pixel and a half, as the stones: walls are seen aslant too.
    let g = rock_grain(li, at, lay.n, 0.5 * footprint, fine);
    tint += g.tint * wall;
    bend += g.normal * wall;
  }
  return LayerGrain(tint, normalize(n + bend - n * dot(bend, n)));
}
