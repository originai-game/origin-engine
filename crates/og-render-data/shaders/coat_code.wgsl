// How a coat's grids hold their numbers (coat_grid.wgsl): three in each whole
// number a float holds exactly, a byte each.

// The rows an instance has in the table (density.rs `ROWS`).
const COAT_ROWS: u32 = 9u;

// The hairs a light crosses in a strand a metre wide (density.rs).
const HAIRS_PER_METRE: f32 = 5000.0;

// Three shares of one.
fn shares(v: vec3<f32>) -> f32 {
  return dot(round(255.0 * clamp(v, vec3<f32>(0.0), vec3<f32>(1.0))), vec3<f32>(1.0, 256.0, 65536.0));
}

fn shares_of(v: f32) -> vec3<f32> {
  let q = floor(vec3<f32>(v, v / 256.0, v / 65536.0));
  return (q - 256.0 * vec3<f32>(q.yz, 0.0)) / 255.0;
}

// The strands crossed three ways, finest near none: a light is spent long
// before 40. `counts_of` takes the shares, between cells too.
fn counted(strands: vec3<f32>) -> f32 { return shares(1.0 - exp(strands / -8.0)); }
fn counts_of(shares: vec3<f32>) -> vec3<f32> { return -8.0 * log(max(1.0 - shares, vec3<f32>(1.0 / 512.0))); }
fn count_of(share: f32) -> f32 { return -8.0 * log(max(1.0 - share, 1.0 / 512.0)); }

// The strands a cell holds itself along x, y and z (each 0 to 16), finer near
// none.
fn packed(own: vec3<f32>) -> f32 { return shares(sqrt(min(own, vec3<f32>(16.0)) / 16.0)); }
fn own_of(v: f32) -> vec3<f32> {
  let root = shares_of(v);
  return 16.0 * root * root;
}

// How far under the skin a cell with none near it is said to be: over it, by
// more than any other.
const COAT_NO_SKIN: f32 = -8.0;

// A grid's sides in cells, each a multiple of 4 and 192 at most (density.rs
// `Fitted::sides`).
const COAT_LONGEST: f32 = 192.0;

fn coat_sides(v: f32) -> vec3<f32> {
  let q = floor(vec3<f32>(v, v / 64.0, v / 4096.0));
  return 4.0 * (q - 64.0 * vec3<f32>(q.yz, 0.0));
}

// How many cells a block of a grid is across: what hides the ways out of it
// is found block by block.
fn coat_bunch(sides: vec3<f32>) -> f32 { return select(2.0, 4.0, max(sides.x, max(sides.y, sides.z)) > 96.0); }

// A grid's four corners round a point `g` cells from its first cell's middle:
// those of the tetrahedron the point is in, and its share of each.
struct Corners { at: array<vec3<u32>, 4>, share: vec4<f32> };

fn coat_corners(g: vec3<f32>, sides: vec3<f32>) -> Corners {
  let base = clamp(floor(g), vec3<f32>(0.0), sides - 2.0);
  let f = clamp(g - base, vec3<f32>(0.0), vec3<f32>(1.0));
  // Along the axis it is furthest on, then the next, then the last.
  let most = select(select(vec3<u32>(0u, 0u, 1u), vec3<u32>(0u, 1u, 0u), f.y >= f.z), vec3<u32>(1u, 0u, 0u), f.x >= f.y && f.x >= f.z);
  let least = select(select(vec3<u32>(0u, 0u, 1u), vec3<u32>(0u, 1u, 0u), f.y < f.z), vec3<u32>(1u, 0u, 0u), f.x < f.y && f.x < f.z);
  let on = vec3<f32>(dot(f, vec3<f32>(most)), 0.0, dot(f, vec3<f32>(least)));
  let mid = f.x + f.y + f.z - on.x - on.z;
  let b = vec3<u32>(base);
  return Corners(array<vec3<u32>, 4>(b, b + most, b + vec3<u32>(1u) - least, b + vec3<u32>(1u)), vec4<f32>(1.0 - on.x, on.x - mid, mid - on.z, on.z));
}

// The middle of an eighth of all ways.
fn eighth(e: u32) -> vec3<f32> {
  return (vec3<f32>(vec3<u32>(e, e >> 1u, e >> 2u) & vec3<u32>(1u)) * 2.0 - 1.0) / sqrt(3.0);
}
