// The hair in space (systems/groom/density.rs): a coat's drawn strands counted
// into a grid on the coat's axes, then summed along each axis both ways. A
// cell ends with the strands a ray along ±x, ±y, ±z crosses past it to the
// hair's edge and those one crosses in it, written after the irradiance
// field's probes, where coat.wgsl reads them. The skin the strands grow from
// is counted beside them, each root for its share of it, with its way out: a
// ray that leaves the skin is not one that meets it.

struct Vertex { pn: vec4<f32>, nuv: vec4<f32>, color: vec4<f32>, tangent: vec4<f32> }

// Crossings are counted in this many parts.
const PARTS: f32 = 65536.0;
// And a root's nearness to a cell in this many.
const ROOT: f32 = 1024.0;
// The counts a cell has.
const COUNTS: u32 = 8u;

// The grid's corner and its cell (m); its first record, the strands, their
// segments and the grid's side in cells; the skin a strand stands for (m²).
@group(0) @binding(0) var<storage, read> coat: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> vertices: array<Vertex>;
// Per cell, the crossings of a ray along x, y and z, then those of the skin,
// each less than none where the skin faces down the axis; the roots near it,
// and how far under their skin its middle is by each, in cells.
@group(0) @binding(2) var<storage, read_write> crossings: array<atomic<u32>>;
@group(0) @binding(3) var<storage, read_write> field: array<vec4<f32>>;

fn side() -> u32 { return u32(coat[1].w); }
fn cell_of(c: vec3<u32>) -> u32 { return (c.z * side() + c.y) * side() + c.x; }

// Shares `crossed` among the eight cells round `p`, in the three counts from
// `first` of each.
fn spread(p: vec3<f32>, crossed: vec3<f32>, first: u32) {
  let g = (p - coat[0].xyz) / coat[0].w - 0.5;
  let base = floor(g);
  let f = g - base;
  for (var k = 0u; k < 8u; k++) {
    let o = vec3<f32>(f32(k & 1u), f32((k >> 1u) & 1u), f32(k >> 2u));
    let at = base + o;
    if (any(at < vec3<f32>(0.0)) || any(at >= vec3<f32>(coat[1].w))) { continue; }
    let w = mix(vec3<f32>(1.0) - f, f, o);
    let parts = bitcast<vec3<u32>>(vec3<i32>(round(crossed * (w.x * w.y * w.z * PARTS))));
    let i = COUNTS * cell_of(vec3<u32>(at)) + first;
    atomicAdd(&crossings[i], parts.x);
    atomicAdd(&crossings[i + 1u], parts.y);
    atomicAdd(&crossings[i + 2u], parts.z);
  }
}

// Tells the eight cells round the root `p` how far under its skin they are.
fn sink(p: vec3<f32>, out: vec3<f32>) {
  let g = (p - coat[0].xyz) / coat[0].w - 0.5;
  let base = floor(g);
  let f = g - base;
  for (var k = 0u; k < 8u; k++) {
    let o = vec3<f32>(f32(k & 1u), f32((k >> 1u) & 1u), f32(k >> 2u));
    let at = base + o;
    if (any(at < vec3<f32>(0.0)) || any(at >= vec3<f32>(coat[1].w))) { continue; }
    let w = mix(vec3<f32>(1.0) - f, f, o);
    let near = w.x * w.y * w.z * ROOT;
    let i = COUNTS * cell_of(vec3<u32>(at)) + 6u;
    atomicAdd(&crossings[i], u32(round(near)));
    atomicAdd(&crossings[i + 1u], bitcast<u32>(i32(round(dot(f - o, out) * near))));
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
  let hair = id.x + id.y * 65535u * 64u;
  if (hair >= u32(coat[1].y)) { return; }
  let segments = u32(coat[1].z);
  let row = hair * 2u * (segments + 1u);
  let cell = coat[0].w;
  var left = vertices[row].pn.xyz;
  var right = vertices[row + 1u].pn.xyz;
  let out = way_out(u32(vertices[row].tangent.w) - 1u);
  let root = 0.5 * (left + right);
  spread(root, out * (coat[2].x / (cell * cell)), 3u);
  sink(root, out);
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
    let steps = clamp(u32(ceil(2.0 * size / cell)), 1u, 32u);
    // The strand's shadow along each axis over a cell's face.
    let crossed = sqrt(max(vec3<f32>(1.0) - along * along, vec3<f32>(0.0))) * (size / f32(steps) * width / (cell * cell));
    for (var s = 0u; s < steps; s++) {
      spread(mix(a, b, (f32(s) + 0.5) / f32(steps)), crossed, 0u);
    }
  }
}

// A cell's own crossings along x, y and z (each 0 to 16, finer near none) in
// one whole number a float holds exactly (coat.wgsl `coat_cell`).
fn packed(own: vec3<f32>) -> f32 {
  return dot(round(255.0 * sqrt(min(own, vec3<f32>(16.0)) / 16.0)), vec3<f32>(1.0, 256.0, 65536.0));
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

// How far under the skin a cell's middle is, in cells; above it if there is
// none near.
fn depth_in(cell: u32) -> f32 {
  let roots = atomicLoad(&crossings[COUNTS * cell + 6u]);
  if (roots == 0u) { return -1.0; }
  return f32(bitcast<i32>(atomicLoad(&crossings[COUNTS * cell + 7u]))) / f32(roots);
}

// Three shares of one in one whole number.
fn shares(v: vec3<f32>) -> f32 {
  return dot(round(255.0 * clamp(v, vec3<f32>(0.0), vec3<f32>(1.0))), vec3<f32>(1.0, 256.0, 65536.0));
}

// Writes what a ray up or down the axis crosses past `cell`, and how much of
// the skin it goes into from the cell's middle; the axes come in order.
fn past(record: u32, axis: u32, crossed: f32, skin: f32) {
  field[record][axis] = crossed;
  var way = vec3<f32>(0.0);
  way[axis] = skin;
  field[record].w = select(field[record].w, 0.0, axis == 0u) + shares(way);
}

fn sweep(line: vec2<u32>, axis: u32) {
  let first = u32(coat[1].x);
  var above = 0.0;
  var below = 0.0;
  var skin_above = 0.0;
  var skin_below = 0.0;
  let n = side();
  for (var i = 0u; i < n; i++) {
    let high = cell_on(line, n - 1u - i, axis);
    let into_high = max(-skin_in(high, axis), 0.0);
    past(first + 2u * high, axis, above, skin_above + 0.5 * into_high);
    above += crossed_in(high, axis);
    skin_above += into_high;
    let low = cell_on(line, i, axis);
    let into_low = max(skin_in(low, axis), 0.0);
    past(first + 2u * low + 1u, axis, below, skin_below + 0.5 * into_low);
    below += crossed_in(low, axis);
    skin_below += into_low;
    if (axis == 0u) {
      let own = packed(vec3<f32>(crossed_in(low, 0u), crossed_in(low, 1u), crossed_in(low, 2u)));
      let at = 2u * (low % 2u);
      let record = first + 2u * n * n * n + low / 2u;
      field[record][at] = own;
      field[record][at + 1u] = depth_in(low);
    }
  }
}

@compute @workgroup_size(8, 8)
fn sweep_x(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 0u); }
@compute @workgroup_size(8, 8)
fn sweep_y(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 1u); }
@compute @workgroup_size(8, 8)
fn sweep_z(@builtin(global_invocation_id) id: vec3<u32>) { sweep(id.xy, 2u); }
