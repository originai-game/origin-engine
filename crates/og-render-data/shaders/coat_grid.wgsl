// The grids a coat's strands leave in the irradiance field's buffer
// (strands_density.wgsl) and how they are read: how many strands there are
// round a point, and along a ray. After `probe_data` (gi_sample.wgsl)
// and coat_code.wgsl.
//
// systems/groom/density.rs `table` lays out how a point finds its coats, and
// the rows of each.

// Where the table is, from gi_common.wgsl's header (0: no hair).
var<private> coat_table: u32;

fn coat_row(at: u32, i: u32) -> vec4<f32> { return probe_data.v[coat_table + at + i]; }

// A world point (w 1) or way (w 0) in the space of the coat at `row`.
fn coat_local(row: u32, p: vec4<f32>) -> vec3<f32> {
  return vec3<f32>(dot(coat_row(row, 0u), p), dot(coat_row(row, 1u), p), dot(coat_row(row, 2u), p));
}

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

// The strands crossed from a point along +x, +y, +z and along -x, -y, -z of a
// coat's axes, and how open each eighth of all ways is between them, two by
// two.
struct Around { up: vec3<f32>, down: vec3<f32>, even: vec4<f32>, odd: vec4<f32> };

fn coat_around(row: u32, p: vec3<f32>) -> Around {
  let lo = coat_row(row, 3u);
  let info = coat_row(row, 4u);
  let first = u32(info.x);
  let sides = coat_sides(info.y);
  let n = vec3<u32>(sides);
  let g = (coat_local(row, vec4<f32>(p, 1.0)) - lo.xyz) / lo.w;
  var o: Around;
  let cells = coat_corners(g - 0.5, sides);
  for (var c = 0u; c < 4u; c++) {
    let at = cells.at[c];
    let two = probe_data.v[first + (at.z * n.y + at.y) * n.x + at.x].xy;
    o.up += shares_of(two.x) * cells.share[c];
    o.down += shares_of(two.y) * cells.share[c];
  }
  o.up = counts_of(o.up);
  o.down = counts_of(o.down);
  let bunch = coat_bunch(sides);
  let blocks = coat_corners(g / bunch - 0.5, sides / bunch);
  let m = vec3<u32>(sides / bunch);
  for (var c = 0u; c < 4u; c++) {
    let at = blocks.at[c];
    let two = probe_data.v[first + n.x * n.y * n.z + (at.z * m.y + at.y) * m.x + at.x];
    let odd = floor(two / 4096.0);
    o.odd += odd * (blocks.share[c] / 4095.0);
    o.even += (two - 4096.0 * odd) * (blocks.share[c] / 4095.0);
  }
  // Nothing is hidden where none is found yet.
  o.even = 1.0 - o.even;
  o.odd = 1.0 - o.odd;
  return o;
}

fn coat_open(o: Around, e: u32) -> f32 { return select(o.even, o.odd, e % 2u == 1u)[e / 2u]; }

// `o`, of the coat at `row`, on the axes of the coat at `onto`.
fn coat_turned(o: Around, row: u32, onto: u32) -> Around {
  var t: Around;
  // `onto`'s axes on `row`'s.
  let scale = coat_row(onto, 4u).z * coat_row(row, 4u).z;
  var axes: mat3x3<f32>;
  for (var a = 0u; a < 3u; a++) {
    let way = coat_local(row, vec4<f32>(coat_row(onto, a).xyz * scale, 0.0));
    axes[a] = way;
    t.up[a] = dot(way * way, select(o.down, o.up, way > vec3<f32>(0.0)));
    t.down[a] = dot(way * way, select(o.up, o.down, way > vec3<f32>(0.0)));
  }
  for (var e = 0u; e < 8u; e++) {
    let on = clamp(0.5 + 0.5 * sqrt(3.0) * (axes * eighth(e)), vec3<f32>(0.0), vec3<f32>(1.0));
    var open = 0.0;
    for (var k = 0u; k < 8u; k++) {
      let share = mix(1.0 - on, on, vec3<f32>(vec3<u32>(k, k >> 1u, k >> 2u) & vec3<u32>(1u)));
      open += coat_open(o, k) * share.x * share.y * share.z;
    }
    if (e % 2u == 0u) { t.even[e / 2u] = open; } else { t.odd[e / 2u] = open; }
  }
  return t;
}

// A ray through a coat's grid, by slices across the main axis of its way
// counted from the grid's corner: where it starts, and where it enters and
// leaves the box round the strands.
struct CoatRay {
  first: u32,             // its cells
  sides: vec3<u32>,
  axis: u32,
  here: f32,
  start: f32,
  end: f32,
  metres: f32,            // of the world in a slice
  g: vec3<f32>,           // the start, in cells
  slope: vec3<f32>,       // and the way, a slice on
  way: vec3<f32>,
};

// From the world's `p` towards `l`, to `far` away.
fn coat_ray(row: u32, p: vec3<f32>, l: vec3<f32>, far: f32) -> CoatRay {
  let scale = coat_row(row, 4u).z;
  return coat_ray_in(row, coat_local(row, vec4<f32>(p, 1.0)), coat_local(row, vec4<f32>(l, 0.0)) * scale, far / scale);
}

// In the coat's own space.
fn coat_ray_in(row: u32, q: vec3<f32>, way: vec3<f32>, far: f32) -> CoatRay {
  let lo = coat_row(row, 3u);
  var o = coat_ray_from(coat_row(row, 4u), (q - lo.xyz) / lo.w - 0.5, way);
  let over = 1.0 / select(way, vec3<f32>(1e-9), abs(way) < vec3<f32>(1e-9));
  let near_side = (coat_row(row, 5u).xyz - q) * over;
  let far_side = (coat_row(row, 6u).xyz - q) * over;
  let enter = min(near_side, far_side);
  let leave = max(near_side, far_side);
  let slice = lo.w / abs(way[o.axis]);
  o.metres = slice * coat_row(row, 4u).z;
  o.start = o.here + max(enter.x, max(enter.y, max(enter.z, 0.0))) / slice;
  o.end = o.here + min(min(leave.x, min(leave.y, leave.z)), far) / slice;
  return o;
}

// The same from `g` of the grid of row 4 `info`, but for where the hair is.
fn coat_ray_from(info: vec4<f32>, g: vec3<f32>, way: vec3<f32>) -> CoatRay {
  var o: CoatRay;
  o.first = u32(info.x);
  o.sides = vec3<u32>(coat_sides(info.y));
  o.way = way;
  let size = abs(way);
  if (size.y > size.x) { o.axis = 1u; }
  if (size.z > size[o.axis]) { o.axis = 2u; }
  let main = size[o.axis];
  o.slope = way / main;
  o.g = g;
  o.here = g[o.axis] * sign(way[o.axis]);
  return o;
}

// The strands the ray crosses in the whole of slice `i`, and how far under
// the skin it is there (cells; COAT_NO_SKIN: none near), by what share of its
// cells.
fn coat_slice(r: CoatRay, i: f32) -> vec3<f32> {
  let b = (r.axis + 1u) % 3u;
  let c = (r.axis + 2u) % 3u;
  let most_cell = vec3<f32>(r.sides) - 1.0;
  let at = r.g + r.slope * (i - r.here);
  let base = clamp(floor(at), vec3<f32>(0.0), most_cell - 1.0);
  let f = clamp(at - base, vec3<f32>(0.0), vec3<f32>(1.0));
  var corner = vec3<u32>(base);
  corner[r.axis] = u32(clamp(round(at[r.axis]), 0.0, most_cell[r.axis]));
  var own = vec3<f32>(0.0);
  // Only cells near the skin tell how far it is: those further in know no more
  // of it than those out in the hair.
  var under = 0.0;
  var told = 0.0;
  // Between three of the slice's cells, as in `coat_corners`.
  let most = max(f[b], f[c]);
  let least = min(f[b], f[c]);
  let parts = vec3<f32>(1.0 - most, most - least, least);
  for (var n = 0u; n < 3u; n++) {
    let cell = probe_data.v[r.first + (corner.z * r.sides.y + corner.y) * r.sides.x + corner.x].zw;
    own += own_of(cell.x) * parts[n];
    let tells = parts[n] * step(0.5 * COAT_NO_SKIN, cell.y);
    under += cell.y * tells;
    told += tells;
    corner[select(c, b, (f[b] >= f[c]) == (n == 0u))] += 1u;
  }
  // Exact for strands along an axis: a light down hanging hair crosses few, but
  // as the sine of the angle between them, not its square.
  return vec3<f32>(length(r.way * own) / abs(r.way[r.axis]), select(COAT_NO_SKIN, under / told, told > 1e-4), told);
}

// How far under the skin a ray is in `slice` (`coat_slice`), after how far it was
// told to be in the two before (the nearer first), which it moves on. Where few of
// a slice's cells know the skin, the others count as one over it, up to half of
// all: a fold's far side would shade its near one. But a ray that was sinking goes
// on as it came, as deep as those cells say or, where none does, once it is under:
// the cells that know the skin are one or two deep, and it may meet just one.
fn coat_sinks(before: ptr<function, vec2<f32>>, slice: vec3<f32>) -> f32 {
  let near = (*before).x;
  let grown = near - (*before).y;
  *before = vec2<f32>(slice.y, near);
  let sinking = near > 0.5 * COAT_NO_SKIN && grown > 0.0 && grown < 2.0;
  if (slice.y == COAT_NO_SKIN) { return select(COAT_NO_SKIN, near + grown, sinking && near > 0.0); }
  let over = max(0.5 - slice.z, 0.0);
  let under = (slice.y * slice.z - over) / (slice.z + over);
  return select(under, max(under, min(slice.y, near + grown)), sinking);
}

// A cell knows the skin's place to about this much of itself.
const COAT_UNDER: f32 = 0.25;

// What a light keeps that comes as far `under` the skin.
fn coat_bare(under: f32) -> f32 { return 1.0 - smoothstep(-COAT_UNDER, COAT_UNDER, under); }
