// What wheels, feet and bodies have pressed into a terrain's soft ground
// (og_env::marks), after terrain_layers.wgsl. The renderer lays the marks
// about the camera as words (terrain/marks.rs): a grid of blocks of cells,
// each cell with the marks that touch it, oldest first. Every reader makes the
// ground's height from the same marks at its own point: the corner cache the
// drawn surface (terrain_corners.wgsl), the lit pass and the prepass each
// pixel's slope, so a tread is as fine as the pixels and nothing is stored at
// a resolution.

// The words, four a row (`mark_row`, from `marks_first`): the grid's corner
// (x, z from the frame's origin), its block (m) and blocks a side (0: no
// marks), the frame's origin (x, z, whole 1024 m dropped); then where each
// block begins (0: no mark touches it); then the marks, four rows each; then
// the blocks: each its cells, a cell its first name past the block's
// beginning and cells << 8 | how many, and the names, each a mark's first row
// (terrain/marks.rs `Laid`).
const MARKS_HEAD: u32 = 8u;
// Cells a side of a block.
const MARKS_BLOCK: u32 = 16u;

// How far a track's side runs at least, in halves of its width, and at most
// (m) (`row` in terrain/marks.rs).
const MARKS_ROUND: f32 = 1.2;
const MARKS_ROUND_MOST: f32 = 0.15;

// False in the lit passes of a frame without marks (pipeline_features).
override OG_MARKS: bool = true;

// The marks' work at a point. `h` is how far the ground's surface moves (m),
// `slope` that height's change along the world's x and z.
struct Marked {
  h: f32,
  slope: vec2<f32>,
  pressed: f32,  // how much of a mark's packed bed this is
  loose: f32,    // how much of the rim thrown up beside one
  deep: f32,     // how deep it is pressed (m)
};

fn mark_word(i: u32) -> u32 {
  return mark_row(marks_first() + (i >> 2u))[i & 3u];
}

fn mark_floats(row: u32) -> vec4<f32> {
  return bitcast<vec4<f32>>(mark_row(row));
}

// Value noise of `cells` lattice cells a metre, the same again every 1024 m:
// at `at`, and `step` further along x and along z by its slope there.
fn marks_noise(at: vec2<f32>, cells: f32, step: f32) -> vec3<f32> {
  let p = at * cells;
  let i = floor(p);
  let f = p - i;
  let u = f * f * (3.0 - 2.0 * f);
  let du = 6.0 * f * (1.0 - f) * cells * step;
  let c = vec2<i32>(i);
  let wrap = vec2<i32>(i32(cells) * 1024 - 1);
  let a = hex_hash(c & wrap).x;
  let b = hex_hash((c + vec2<i32>(1, 0)) & wrap).x;
  let d = hex_hash((c + vec2<i32>(0, 1)) & wrap).x;
  let e = hex_hash((c + vec2<i32>(1, 1)) & wrap).x;
  let near = mix(a, b, u.x);
  let far = mix(d, e, u.x);
  let h = mix(near, far, u.y);
  return vec3<f32>(h, h + du.x * mix(b - a, e - d, u.y), h + du.y * (far - near));
}

// 1 over the middle `duty` of every whole step of `x`, its edges `soft` wide.
fn mark_bars(x: f32, duty: f32, soft: f32) -> f32 {
  let d = abs(fract(x) - 0.5);
  return 1.0 - smoothstep(0.5 * duty - soft, 0.5 * duty + soft, d);
}

// The lines something dragged over the ground scores in it, `x` metres across
// them: ridges a few centimetres apart, none like the next.
fn mark_streaks(x: f32) -> f32 {
  let u = x * 45.0;
  let i = floor(u);
  let f = u - i;
  let a = hex_hash(vec2<i32>(i32(i), 11)).x;
  let b = hex_hash(vec2<i32>(i32(i) + 1, 11)).x;
  return mix(a, b, f * f * (3.0 - 2.0 * f));
}

// How much of a tread's groove lies at `along` metres of its mover's way and
// `v` (-1 to 1) across it: ground stands up into a groove. `t`: the place
// along a sole, 0 its heel to 1 its toe. `blur`: how far its edges ran.
fn mark_groove(pattern: u32, along: f32, v: f32, pitch: f32, t: f32, blur: f32) -> f32 {
  let u = along / pitch;
  if (pattern == 1u) {
    // Two rows of blocks, leaning and half a step apart, a rib of ground
    // left between them, and shoulder blocks at the edges.
    let row = select(0.0, 0.5, v > 0.0);
    let block = mark_bars(u + row + abs(v) * 0.45, 0.62, 0.1 + blur);
    let rib = smoothstep(0.05, 0.13, abs(v)) * (1.0 - 0.8 * mark_bars(abs(v) * 0.5 + 0.21, 0.07, 0.03));
    return 1.0 - block * rib;
  }
  if (pattern == 2u) { return 1.0 - mark_bars(u, 0.55, 0.12 + blur); }
  if (pattern == 3u) {
    let waist = smoothstep(0.26, 0.32, t) * (1.0 - smoothstep(0.38, 0.44, t));
    return max(waist, 1.0 - mark_bars(u, 0.6, 0.12 + blur));
  }
  return 0.0;
}

// What a reader of the marks asks for: the ground's height, of the marks a
// mesh of its spacing can draw; its slope without the finest of it, for the
// prepass; or all.
const MARKS_HEIGHT: u32 = 0u;
const MARKS_SLOPE: u32 = 1u;
const MARKS_LOOK: u32 = 2u;

// The ground at frame point `p`, read over `footprint` metres. Its slope is
// taken from three points a pixel apart: what differs between them is worked
// out for the three, and all else once, at the first.
fn ground_marks(p: vec3<f32>, footprint: f32, asks: u32) -> Marked {
  var out = Marked(0.0, vec2<f32>(0.0), 0.0, 0.0, 0.0);
  if (!OG_MARKS) { return out; }
  let first = marks_first();
  let grid = mark_floats(first);
  let side = grid.w;
  if (side < 1.0) { return out; }
  let g = (p.xz - grid.xy) / grid.z;
  if (any(g < vec2<f32>(0.0)) || any(g >= vec2<f32>(side))) { return out; }
  let block = mark_word(MARKS_HEAD + u32(g.y) * u32(side) + u32(g.x));
  if (block == 0u) { return out; }
  let within_block = min(vec2<u32>(fract(g) * f32(MARKS_BLOCK)), vec2<u32>(MARKS_BLOCK - 1u));
  let cell = mark_word(block + within_block.y * MARKS_BLOCK + within_block.x);
  let count = cell & 255u;
  if (count == 0u) { return out; }
  let about = mark_row(first + 1u);
  let list = block + MARKS_BLOCK * MARKS_BLOCK + (cell >> 8u);
  let fine = asks != MARKS_HEIGHT;
  let step = max(0.7 * footprint, 0.003);
  var deep = vec3<f32>(0.0);
  var rims = vec3<f32>(0.0);
  var tread = vec3<f32>(0.0);
  // How much of the ground no tread looked at yet has printed whole.
  var bare = vec3<f32>(1.0);
  // What makes it uneven, each point its own: how it goes along half a metre
  // at a time, and its lumps, a hand's breadth and a finger's.
  var waves = vec3<f32>(0.0);
  var wave = vec3<f32>(0.0);
  var broad = vec3<f32>(0.5);
  var small = vec3<f32>(0.5);
  var rough = false;
  // From the newest back: what it pressed hides most of what lay there.
  for (var k = count; k > 0u; k--) {
    let m = first + mark_word(list + k - 1u);
    // Most of a cell lies beside its marks: only ground one reaches asks more.
    let line = mark_floats(m);
    let size = mark_floats(m + 1u);
    let way = line.zw;
    let long = size.x;
    let hw = size.y;
    let off = p.xz - line.xy;
    let went = dot(off, way);
    let aside = dot(off, vec2<f32>(-way.y, way.x));
    let beside = size.z + 3.0 * footprint;
    if (abs(aside) > beside || went < -beside || went > long + beside) { continue; }
    // A mesh too coarse for its width leaves it to the shading.
    let drawn = select(1.0 - smoothstep(0.35, 0.8, footprint / hw), 1.0, fine);
    if (drawn <= 0.0) { continue; }
    let bed = mark_floats(m + 2u);
    let made = mark_row(m + 3u);
    let bits = made.z;
    let sink = bed.xy;
    let deepest = max(sink.x, sink.y);
    // On a newer one's bed an older shows only where it goes deeper: its
    // tread is printed over and its rim pressed flat (`h` below).
    let sunk = min(deep.x, min(deep.y, deep.z));
    let hidden = asks != MARKS_LOOK || max(bare.x, max(bare.y, bare.z)) <= 0.0;
    if (hidden && deepest <= sunk && 1.3 * size.w + 0.004 <= sunk) { continue; }
    let at = clamp(went / max(long, 1e-3), 0.0, 1.0);
    if (abs(p.y - mix(bed.z, bed.w, at)) > 1.0 + deepest) { continue; }
    if (!rough) {
      rough = true;
      let world = p.xz + bitcast<vec2<f32>>(about.xy);
      let bumps = marks_noise(world, 2.0, step);
      waves = 1.0 - 0.16 * smoothstep(vec3<f32>(0.4), vec3<f32>(0.8), bumps);
      // Its rim comes and goes.
      wave = smoothstep(vec3<f32>(0.27), vec3<f32>(0.66), bumps);
      if (footprint < 0.12) { broad = mix(marks_noise(world, 8.0, step), broad, smoothstep(0.06, 0.12, footprint)); }
      if (footprint < 0.04 && asks != MARKS_SLOPE) { small = mix(marks_noise(world, 32.0, step), small, smoothstep(0.012, 0.04, footprint)); }
    }
    let along = went + step * vec3<f32>(0.0, way.x, way.y);
    let across = aside + step * vec3<f32>(0.0, -way.y, way.x);
    let pattern = bits & 3u;
    let starts = (bits & 4u) != 0u;
    let stops = (bits & 8u) != 0u;
    var wide = hw;
    var corner = min(0.35 * hw, 0.05);
    if (pattern == 3u) {
      // A boot: its heel narrower than its ball, its waist narrower still.
      wide = hw * (0.78 - 0.2 * smoothstep(0.2, 0.36, at) + 0.42 * smoothstep(0.4, 0.68, at));
      corner = 0.9 * hw;
    }
    // Metres outside its outline (below 0 inside).
    var e = abs(across) - wide;
    if (starts || stops) {
      let beyond = max(select(vec3<f32>(-1e3), -along, starts), select(vec3<f32>(-1e3), along - long, stops)) + corner;
      let out_side = e + corner;
      let rounded = vec3<f32>(length(max(vec2<f32>(out_side.x, beyond.x), vec2<f32>(0.0))),
        length(max(vec2<f32>(out_side.y, beyond.y), vec2<f32>(0.0))),
        length(max(vec2<f32>(out_side.z, beyond.z), vec2<f32>(0.0))));
      e = rounded + min(max(out_side, beyond), vec3<f32>(0.0)) - corner;
    }
    // Where another stretch goes on, a little over the join (a bend's
    // outside opens there), fading: the next may be wider.
    let over = max(0.3 * hw, 0.12);
    let past = max(select(-along, vec3<f32>(0.0), starts), select(along - long, vec3<f32>(0.0), stops));
    let there = drawn * (1.0 - smoothstep(vec3<f32>(0.0), vec3<f32>(over), past));
    // It is made of its depth here, which the next stretch goes on from: a
    // join shows in nothing.
    let s = mix(sink.x, sink.y, at);
    let stands = size.w * s / max(deepest, 1e-4);
    // Its walls run as far out for their height as its ground stands steeply,
    // softer where a pixel cannot show them. A deep mark's lean outwards
    // (`flare`): its bed keeps its width. Its rim falls off over a few times
    // its height.
    // A shallow track is a round trough, pressed by a tyre's shoulders: as
    // steep as a deep one, its side took no low sun at all and drew a black
    // line along it like a crack. A sole's edge cuts.
    let own = f32(bits >> 24u) * (4.0 / 255.0) * s;
    let trough = select(min(MARKS_ROUND * hw, MARKS_ROUND_MOST), 0.0, pattern == 3u);
    let runs = max(own, trough);
    let give = hw * (0.45 + 0.5 * saturate(1.0 - own / max(trough, 1e-4)));
    let wall = max(clamp(runs, 0.005, give), footprint);
    let flare = max(runs - wall, 0.15 * wall);
    let throws = clamp(5.0 * stands, 0.03, 0.5) + footprint;
    // How far lumps push its outline about. More, for their size, would
    // fold it into islands.
    let clods = f32((bits >> 16u) & 255u) / 1020.0;
    // Ground without lumps breaks off in none, nor by more than it is deep.
    let ragged = min(0.5 * wall + 0.12 * throws + 1.2 * clods, min(3.0 * clods, s));
    let x = e + (broad - 0.5) * min(ragged, 0.08) + (small - 0.5) * min(0.3 * ragged, 0.018);
    // Which way the tread slid here, along its way and across.
    let slides = unpack4x8snorm(made.w);
    let slide = mix(slides.xy, slides.zw, at);
    // Small lumps lie on the large ones, which alone make a wet edge.
    let lumpy = 0.35 + 0.45 * smoothstep(0.015, 0.1, clods);
    let lump = mix(small, broad, lumpy);
    if (max(x.x, max(x.y, x.z)) > -0.4 * wall) {
      // Its rim is heaped where the tread slid to: as much wider as higher.
      // Lumps lie on it at their own size, however high it is, or they would
      // stand up as spikes.
      let heap = sqrt(max(1.0 + 1.4 * slide.y * sign(aside), 0.05));
      let reach = throws * heap * (0.55 + 0.45 * wave);
      let high = max(stands * heap * (0.1 + 1.2 * wave) + (lump - 0.5) * ((0.3 + 1.5 * wave) * min(clods, stands)), vec3<f32>(0.0));
      let top = flare + 0.2 * reach;
      rims = max(rims, there * high * smoothstep(vec3<f32>(-0.4 * wall), top, x)
        * (1.0 - smoothstep(top, flare + reach, x)));
    }
    // Past its walls there is no more of it.
    if (min(x.x, min(x.y, x.z)) >= flare) { continue; }
    let depths = sink.x + (sink.y - sink.x) * clamp(along / max(long, 1e-3), vec3<f32>(0.0), vec3<f32>(1.0));
    let d = there * depths * waves * (1.0 - smoothstep(vec3<f32>(-wall), vec3<f32>(flare), x));
    deep = max(deep, d);
    let print = d / max(s, 1e-4);
    out.pressed = max(out.pressed, smoothstep(0.1, 0.6, print.x) * smoothstep(0.0, 0.012, s));
    if (asks != MARKS_LOOK) { continue; }
    // The last to come over it leaves its tread, which runs into the one
    // before where a stretch gives out, never breaks off.
    let shape = 4.0 * unpack2x16unorm(made.y);
    let printed = bare * smoothstep(vec3<f32>(0.2), vec3<f32>(0.8), print);
    if (shape.y > 0.0) { bare *= 1.0 - smoothstep(vec3<f32>(0.2), vec3<f32>(0.8), print); }
    if (shape.y > 0.0 && max(printed.x, max(printed.y, printed.z)) > 0.0) {
      // Rolling, it prints its pattern as clearly as the ground takes it;
      // sliding, it wipes that out along its slide.
      let pitch = shape.x;
      let takes = f32((bits >> 8u) & 255u) / 255.0;
      let slid = length(slide);
      let smear = smoothstep(0.1, 0.45, slid);
      let shown = 1.0 - smoothstep(0.2 * pitch, 0.5 * pitch, footprint);
      var marks = vec3<f32>(0.0);
      let clear = takes * shown * (1.0 - smear);
      if (clear > 0.0) {
        let blur = 0.22 * (1.0 - takes) + 0.25 * smear;
        let run = bitcast<f32>(made.x) + along;
        let v = across / wide;
        let patchy = 0.35 + 0.6 * (1.0 - takes);
        marks = clear * (1.0 - patchy + patchy * smoothstep(vec3<f32>(0.25), vec3<f32>(0.6), lump)) * vec3<f32>(mark_groove(pattern, run.x, v.x, pitch, at, blur),
          mark_groove(pattern, run.y, v.y, pitch, at, blur),
          mark_groove(pattern, run.z, v.z, pitch, at, blur));
      }
      if (smear > 0.0 && footprint < 0.016) {
        let score = (across * slide.x - along * slide.y) / max(slid, 1e-3);
        marks += smear * mix(0.35, 0.8, takes) * (1.0 - smoothstep(0.006, 0.016, footprint))
          * vec3<f32>(mark_streaks(score.x), mark_streaks(score.y), mark_streaks(score.z));
      }
      tread += printed * min(shape.y, 0.6 * s) * marks;
    }
  }
  if (!rough) { return out; }
  // Gone before the grid ends.
  let rim_of_grid = max(abs(g.x / side - 0.5), abs(g.y / side - 0.5));
  let within = 1.0 - smoothstep(0.42, 0.49, rim_of_grid);
  // A rim another mark has gone through is pressed with the rest.
  let h = within * (rims * (1.0 - smoothstep(vec3<f32>(0.0), 0.6 * rims + 0.004, deep)) - deep + tread);
  out.h = h.x;
  out.deep = within * deep.x;
  out.pressed *= within;
  out.loose = within * (1.0 - out.pressed) * smoothstep(0.002, 0.012, rims.x);
  let slope = (h.yz - h.x) / step;
  out.slope = slope * min(1.0, 2.5 / max(length(slope), 1e-6));
  return out;
}
