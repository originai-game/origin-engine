// The hair in space (systems/groom/density.rs): a coat's drawn strands counted
// into a grid on the coat's axes, then summed along each axis both ways. A
// cell ends with the strands a ray along ±x, ±y, ±z crosses past it to the
// hair's edge and those one crosses in it, written after the irradiance
// field's probes, where coat_grid.wgsl reads them. The skin the strands grow from
// is counted beside them, each root for its share of it, with its way out;
// `shelter` then takes how much of each eighth of all ways the skin and the
// coat's contacts hide, for every block of cells.

struct Vertex { pn: vec4<f32>, nuv: vec4<f32>, color: vec4<f32>, tangent: vec4<f32> }

// Crossings are counted in this many parts.
const PARTS: f32 = 65536.0;
// And a root's nearness to a cell in this many.
const ROOT: f32 = 1024.0;
// How far over the skin a cell is that lies as much on one side of it as on the
// other, by which its roots' mean depth is out: a thin ear, with hair on both sides.
const BOTH_SIDES: f32 = 0.25;
// Skin goes on past the last roots, under short hair that lies over it: such a
// strand tells of it along its way, for this share of a root,
const SKIN_TOLD: f32 = 0.0625;
// where no root lies this many cells over or under what it would tell: it knows
// the skin's bend only roughly, and a fold's may be far sharper.
const SKIN_SOUGHT: i32 = 4;
// The counts a cell has.
const COUNTS: u32 = 9u;

// The grid's corner and its cell (m); its first record, the strands, their
// segments and the grid's sides (`coat_sides`); the skin a strand stands for (m²),
// its contacts' first row in `field`, how many it has, and of how many strands
// one is counted for all.
@group(0) @binding(0) var<storage, read> coat: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> vertices: array<Vertex>;
// Per cell, the crossings of a ray along x, y and z, then those of the skin,
// each less than none where the skin faces down the axis; what tells of the skin
// near it, how far under that its middle is by each, in cells, and the roots
// among them. Past the cells, how many `skins` there are and whether each block
// holds a strand.
@group(0) @binding(2) var<storage, read_write> crossings: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> field: array<vec4<f32>>;
// Which share of the blocks to `shelter`, then the skin in each block that has any,
// as a disc: its middle and its radius squared, then the way out of it. In
// blocks, from the grid's corner. Past them, what `crossings` has past the
// cells.
@group(0) @binding(4) var<storage, read_write> skins: array<vec4<u32>>;

fn sides() -> vec3<u32> { return vec3<u32>(coat_sides(coat[1].w)); }
fn cell_of(c: vec3<u32>) -> u32 { return (c.z * sides().y + c.y) * sides().x + c.x; }
fn cells() -> u32 { return sides().x * sides().y * sides().z; }

// Shares `crossed` among the eight cells round `p`, in the three counts from
// `first` of each.
fn spread(p: vec3<f32>, crossed: vec3<f32>, first: u32) {
  let g = (p - coat[0].xyz) / coat[0].w - 0.5;
  let base = floor(g);
  let f = g - base;
  for (var k = 0u; k < 8u; k++) {
    let o = vec3<f32>(f32(k & 1u), f32((k >> 1u) & 1u), f32(k >> 2u));
    let at = base + o;
    if (any(at < vec3<f32>(0.0)) || any(at >= coat_sides(coat[1].w))) { continue; }
    let w = mix(vec3<f32>(1.0) - f, f, o);
    let parts = bitcast<vec3<u32>>(vec3<i32>(round(crossed * (w.x * w.y * w.z * PARTS))));
    let i = COUNTS * cell_of(vec3<u32>(at)) + first;
    atomicAdd(&crossings[i], parts.x);
    atomicAdd(&crossings[i + 1u], parts.y);
    atomicAdd(&crossings[i + 2u], parts.z);
  }
}

// Tells the eight cells round `p`, on the skin, how far under it they are, as
// `share` of a root.
fn sink(p: vec3<f32>, out: vec3<f32>, share: f32) {
  let g = (p - coat[0].xyz) / coat[0].w - 0.5;
  let base = floor(g);
  let f = g - base;
  for (var k = 0u; k < 8u; k++) {
    let o = vec3<f32>(f32(k & 1u), f32((k >> 1u) & 1u), f32(k >> 2u));
    let at = base + o;
    if (any(at < vec3<f32>(0.0)) || any(at >= coat_sides(coat[1].w))) { continue; }
    let w = mix(vec3<f32>(1.0) - f, f, o);
    let near = w.x * w.y * w.z * ROOT * share;
    let i = COUNTS * cell_of(vec3<u32>(at)) + 6u;
    atomicAdd(&crossings[i], u32(round(near)));
    atomicAdd(&crossings[i + 1u], bitcast<u32>(i32(round(dot(f - o, out) * near))));
    if (share == 1.0) { atomicAdd(&crossings[i + 2u], u32(round(near))); }
  }
}

// The way out of the skin at a strand's root (strands.wgsl `skin`).
fn way_out(code: u32) -> vec3<f32> {
  let flat = vec2<f32>(vec2<u32>(code, code >> 11u) & vec2<u32>(2047u)) / 2047.0 * 2.0 - 1.0;
  let z = 1.0 - abs(flat.x) - abs(flat.y);
  return normalize(vec3<f32>(flat - sign(flat) * max(-z, 0.0), z));
}

@compute @workgroup_size(64)
fn deposit(@builtin(global_invocation_id) id: vec3<u32>) {
  let every = coat[2].w;
  let hair = (id.x + id.y * 65535u * 64u) * u32(every);
  if (hair >= u32(coat[1].y)) { return; }
  let segments = u32(coat[1].z);
  let row = hair * 2u * (segments + 1u);
  let cell = coat[0].w;
  var left = vertices[row].pn.xyz;
  var right = vertices[row + 1u].pn.xyz;
  let out = way_out(u32(vertices[row].tangent.w) - 1u);
  let root = 0.5 * (left + right);
  spread(root, out * (every * coat[2].x / (cell * cell)), 3u);
  sink(root, out, 1.0);
  for (var j = 1u; j <= segments; j++) {
    let l = vertices[row + 2u * j].pn.xyz;
    let r = vertices[row + 2u * j + 1u].pn.xyz;
    let a = 0.5 * (left + right);
    let b = 0.5 * (l + r);
    let width = 0.5 * (length(right - left) + length(r - l));
    left = l;
    right = r;
    let size = length(b - a);
    if (size <= 1e-7) { continue; }
    let along = (b - a) / size;
    // A cell apart, each shared among eight, they fill the line evenly.
    let steps = clamp(u32(ceil(size / cell)), 1u, 32u);
    // The strand's shadow along each axis over a cell's face.
    let crossed = sqrt(max(vec3<f32>(1.0) - along * along, vec3<f32>(0.0))) * (every * size / f32(steps) * width / (cell * cell));
    for (var s = 0u; s < steps; s++) {
      spread(mix(a, b, (f32(s) + 0.5) / f32(steps)), crossed, 0u);
    }
  }
}

// Whether a root lies near the line through `p` along `out`.
fn rooted(p: vec3<f32>, out: vec3<f32>) -> bool {
  let g = (p - coat[0].xyz) / coat[0].w;
  for (var k = -SKIN_SOUGHT; k <= SKIN_SOUGHT; k++) {
    let at = floor(g + out * f32(k));
    if (any(at < vec3<f32>(0.0)) || any(at >= coat_sides(coat[1].w))) { continue; }
    if (atomicLoad(&crossings[COUNTS * cell_of(vec3<u32>(at)) + 8u]) > 0u) { return true; }
  }
  return false;
}

// Tells of the skin under short strands past the last roots, once all roots are
// counted.
@compute @workgroup_size(64)
fn tell(@builtin(global_invocation_id) id: vec3<u32>) {
  let hair = (id.x + id.y * 65535u * 64u) * u32(coat[2].w);
  if (hair >= u32(coat[1].y)) { return; }
  let segments = u32(coat[1].z);
  let row = hair * 2u * (segments + 1u);
  let cell = coat[0].w;
  let root = 0.5 * (vertices[row].pn.xyz + vertices[row + 1u].pn.xyz);
  let out = way_out(u32(vertices[row].tangent.w) - 1u);
  // The skin is taken for that of a ball as wide as the grid. It falls a cell
  // from the plane at the root in as many cells as the root of its width: a
  // longer strand may hang clear of it.
  let end = row + 2u * segments;
  let n = coat_sides(coat[1].w);
  let wide = max(n.x, max(n.y, n.z)) * cell;
  if (distance(0.5 * (vertices[end].pn.xyz + vertices[end + 1u].pn.xyz), root) >= sqrt(wide * cell)) { return; }
  var a = root;
  for (var j = 1u; j <= segments; j++) {
    let b = 0.5 * (vertices[row + 2u * j].pn.xyz + vertices[row + 2u * j + 1u].pn.xyz);
    let steps = clamp(u32(ceil(distance(a, b) / cell)), 1u, 32u);
    for (var s = 0u; s < steps; s++) {
      let p = mix(a, b, (f32(s) + 0.5) / f32(steps)) - root;
      let up = dot(p, out);
      let aside = p - out * up;
      let over = up + dot(aside, aside) / wide;
      if (abs(over) >= cell) { continue; }
      let skin = root + p - out * over;
      let there = normalize(out + aside * (2.0 / wide));
      if (!rooted(skin, there)) { sink(skin, there, SKIN_TOLD); }
    }
    a = b;
  }
}

fn cell_on(line: vec2<u32>, i: u32, axis: u32) -> u32 {
  if (axis == 0u) { return cell_of(vec3<u32>(i, line)); }
  if (axis == 1u) { return cell_of(vec3<u32>(line.x, i, line.y)); }
  return cell_of(vec3<u32>(line, i));
}

fn crossed_in(cell: u32, axis: u32) -> f32 {
  return f32(atomicLoad(&crossings[COUNTS * cell + axis])) / PARTS;
}

fn skin_in(cell: u32, axis: u32) -> f32 {
  return f32(bitcast<i32>(atomicLoad(&crossings[COUNTS * cell + 3u + axis]))) / PARTS;
}

// How far under the skin a cell's middle is, in cells. Of a thin ear's roots
// those on either side say how far it is under their own, so by their mean it is
// hardly under, on both sides of the ear: the less their ways out agree, the less
// that is true.
fn depth_in(cell: u32) -> f32 {
  let all = atomicLoad(&crossings[COUNTS * cell + 6u]);
  if (all == 0u) { return COAT_NO_SKIN; }
  let under = f32(bitcast<i32>(atomicLoad(&crossings[COUNTS * cell + 7u]))) / f32(all);
  let roots = atomicLoad(&crossings[COUNTS * cell + 8u]);
  if (roots == 0u) { return under; }
  let out = vec3<f32>(skin_in(cell, 0u), skin_in(cell, 1u), skin_in(cell, 2u));
  // As `spread` counts a root's skin (`deposit`).
  let alike = length(out) * ROOT * coat[0].w * coat[0].w / (f32(roots) * coat[2].w * coat[2].x);
  return under - BOTH_SIDES * (1.0 - min(alike, 1.0));
}

// Writes what a ray up or down the axis crosses past each cell of a line, beside
// the axes' before it, and what each holds.
fn sweep(line: vec2<u32>, axis: u32) {
  let first = u32(coat[1].x);
  let n = sides()[axis];
  let across = select(select(sides().xy, sides().xz, axis == 1u), sides().yz, axis == 0u);
  if (any(line >= across)) { return; }
  // What each cell holds, and what lies above it.
  var held: array<vec2<f32>, u32(COAT_LONGEST)>;
  var above = 0.0;
  for (var i = n; i > 0u; i--) {
    let own = crossed_in(cell_on(line, i - 1u, axis), axis);
    held[i - 1u] = vec2<f32>(own, above);
    above += own;
  }
  var below = 0.0;
  for (var i = 0u; i < n; i++) {
    let cell = cell_on(line, i, axis);
    var up = vec3<f32>(0.0);
    var down = vec3<f32>(0.0);
    up[axis] = held[i].y;
    down[axis] = below;
    below += held[i].x;
    let past = vec2<f32>(counted(up), counted(down));
    if (axis == 0u) {
      let own = packed(vec3<f32>(held[i].x, crossed_in(cell, 1u), crossed_in(cell, 2u)));
      field[first + cell] = vec4<f32>(past, own, depth_in(cell));
    } else {
      let told = field[first + cell];
      field[first + cell] = vec4<f32>(told.xy + past, told.zw);
    }
  }
}

@compute @workgroup_size(8, 8)
fn sweep_x(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 0u); }
@compute @workgroup_size(8, 8)
fn sweep_y(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 1u); }
@compute @workgroup_size(8, 8)
fn sweep_z(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 2u); }

fn bunch() -> u32 { return u32(coat_bunch(coat_sides(coat[1].w))); }
fn blocks() -> vec3<u32> { return sides() / bunch(); }
fn block_of(b: vec3<u32>) -> u32 { return (b.z * blocks().y + b.y) * blocks().x + b.x; }
fn past_cells() -> u32 { return COUNTS * cells(); }

@compute @workgroup_size(4, 4, 4)
fn find_skin(@builtin(global_invocation_id) id: vec3<u32>) {
  let n = bunch();
  if (any(id >= blocks())) { return; }
  var out = vec3<f32>(0.0);
  var middle = vec3<f32>(0.0);
  var held = 0.0;
  var strands = 0u;
  for (var k = 0u; k < n * n * n; k++) {
    let o = vec3<u32>(k % n, k / n % n, k / (n * n));
    let cell = cell_of(n * id + o);
    for (var a = 0u; a < 3u; a++) { strands |= atomicLoad(&crossings[COUNTS * cell + a]); }
    out += vec3<f32>(skin_in(cell, 0u), skin_in(cell, 1u), skin_in(cell, 2u));
    // By the roots near it, which spread as their skin does.
    let roots = f32(atomicLoad(&crossings[COUNTS * cell + 8u]));
    middle += roots * (vec3<f32>(o) + 0.5);
    held += roots;
  }
  atomicStore(&crossings[past_cells() + 1u + block_of(id)], strands);
  // Of a block's face.
  let area = length(out) / f32(n * n);
  if (area < 1e-3) { return; }
  let i = 1u + 2u * atomicAdd(&crossings[past_cells()], 1u);
  skins[i] = bitcast<vec4<u32>>(vec4<f32>(vec3<f32>(id) + middle / (held * f32(n)), area / radians(180.0)));
  skins[i + 1u] = bitcast<vec4<u32>>(vec4<f32>(normalize(out), 0.0));
}

fn told(i: u32) -> u32 {
  let all = blocks().x * blocks().y * blocks().z;
  return skins[1u + 2u * all + i / 4u][i % 4u];
}

// Whether a strand is near enough the block to read it (coat_grid.wgsl
// `coat_open`).
fn near_strands(block: vec3<u32>) -> bool {
  let most = vec3<i32>(blocks()) - 1;
  for (var k = 0; k < 27; k++) {
    let b = vec3<i32>(block) + vec3<i32>(k % 3, (k / 3) % 3, k / 9) - 1;
    if (any(b < vec3<i32>(0)) || any(b > most)) { continue; }
    if (told(1u + block_of(vec3<u32>(b))) > 0u) { return true; }
  }
  return false;
}

// Writes how hidden each eighth of all ways is from a block's middle, for one
// share of the blocks at a time: every other of the cubes of four a side along a
// diagonal, so a coat that lies flat across any axis has as much in each. The discs of skin
// that face it hide what they take up of it, by the angle they fill (Bunnell,
// 2005), and the contacts each a round outline. Both fade with distance, so
// the skin's edge casts no line on the hair that hangs past it.
@compute @workgroup_size(4, 4, 4)
fn shelter(@builtin(global_invocation_id) on: vec3<u32>) {
  let cube = vec2<u32>(2u * (on.x / 4u) + skins[0].x % 2u, on.y / 4u);
  let share = (skins[0].x / 2u + cube.x + cube.y) % ((blocks().z + 3u) / 4u);
  let id = vec3<u32>(4u * cube.x + on.x % 4u, on.y, on.z + 4u * share);
  if (any(id >= blocks())) { return; }
  let at = vec3<f32>(id) + 0.5;
  var hidden: array<f32, 8>;
  var flat: array<f32, 8>;
  var open: array<f32, 8>;
  for (var e = 0u; e < 8u; e++) { open[e] = 1.0; }
  if (near_strands(id)) {
    let discs = told(0u);
    for (var k = 0u; k < discs; k++) {
      let disc = bitcast<vec4<f32>>(skins[1u + 2u * k]);
      let out = bitcast<vec3<f32>>(skins[2u * k + 2u].xyz);
      let to = disc.xyz - at;
      let size = disc.w;
      // From a little behind it, a point level with the disc is over it.
      let way = to - out * (0.5 * sqrt(size));
      let l = way / max(length(way), 1e-6);
      let filled = 4.0 * (1.0 - length(to) / sqrt(dot(to, to) + size)) * max(-dot(l, out), 0.0);
      // By threes a point is over skin nearer than a block in shares that
      // add up to one, and to half at its edge.
      let over = max(1.0 - abs(to), vec3<f32>(0.0));
      let level = over.x * over.y * over.z;
      if (filled < 1e-4 && level <= 0.0) { continue; }
      // Opposite eighths have opposite cosines. Only the positive one
      // takes a share, in proportion to its sixth power. Their common
      // factor cancels, so the four diagonals need no normalisation.
      let d = vec4<f32>(-l.x-l.y-l.z, l.x-l.y-l.z, -l.x+l.y-l.z, l.x+l.y-l.z);
      let cubed = d * d * d;
      let power = cubed * cubed;
      let share = power * (filled / max(dot(power, vec4<f32>(1.0)), 1e-12));
      for (var e = 0u; e < 4u; e++) {
        hidden[e] += select(0.0, share[e], d[e] > 0.0);
        hidden[7u - e] += select(share[e], 0.0, d[e] > 0.0);
      }
      if (level > 0.0) {
        for (var e = 0u; e < 4u; e++) {
          let above = smoothstep(-0.5, 0.5, -dot(out, eighth(e)));
          flat[e] += level * above;
          flat[7u - e] += level * (1.0 - above);
        }
      }
    }
    let p = coat[0].xyz + at * (f32(bunch()) * coat[0].w);
    let first = u32(coat[2].y);
    for (var k = 0u; k < u32(coat[2].z); k++) {
      let a = field[first + 2u * k];
      let b = field[first + 2u * k + 1u];
      let axis = b.xyz - a.xyz;
      let t = clamp(dot(p - a.xyz, axis) / max(dot(axis, axis), 1e-12), 0.0, 1.0);
      let to = a.xyz + axis * t - p;
      let away = max(length(to), 1e-6);
      let q = min(mix(a.w, b.w, t) / away, 1.0);
      let edge = sqrt(1.0 - q * q);
      for (var e = 0u; e < 8u; e++) { open[e] *= 1.0 - smoothstep(edge - 0.5, edge + 0.5, dot(eighth(e), to) / away); }
    }
    // A contact may be the same skin.
    for (var e = 0u; e < 8u; e++) { open[e] = min(open[e], 1.0 - min(max(hidden[e], flat[e]), 1.0)); }
  }
  // Two in one whole number a float holds exactly (coat_grid.wgsl `coat_open`).
  var two: vec4<f32>;
  for (var k = 0u; k < 4u; k++) { two[k] = round(4095.0 * (1.0 - open[2u * k])) + 4096.0 * round(4095.0 * (1.0 - open[2u * k + 1u])); }
  field[u32(coat[1].x) + cells() + block_of(id)] = two;
}
