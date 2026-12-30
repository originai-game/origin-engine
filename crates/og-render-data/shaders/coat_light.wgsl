// What reaches every instance of a coat, found once for its cells rather than
// at each pixel (systems/groom/density.rs): `follow_sun` and `follow_lamps`
// count the strands the sun and each lamp cross on their way to each cell, and
// `gather` the irradiance field's light in a few of them. All are written apart
// and copied behind the coats' grids, which they read. After coat_grid.wgsl.

@group(0) @binding(0) var<storage, read> probe_data: ProbeWords;
@group(0) @binding(1) var gi_moments: texture_2d_array<f32>;
@group(0) @binding(2) var moments_sampler: sampler;
// Towards the sun.
@group(0) @binding(3) var<uniform> sun: vec4<f32>;
@group(0) @binding(4) var<storage, read_write> lit: array<vec4<f32>>;
// Where those to follow are and how far they reach.
@group(0) @binding(5) var<storage, read> lamps: array<vec4<f32>>;

fn gi_moment_read(uv: vec2<f32>, layer: u32) -> vec2<f32> {
  return textureSampleLevel(gi_moments, moments_sampler, uv, layer, 0.0).rg;
}

// The row of instance `i`, whose rows are in the table's order.
fn row_of(i: u32) -> u32 {
  coat_table = u32(probe_data.v[GI_HEADER_AT + 1u].y);
  return u32(coat_row(0u, 0u).w) + COAT_ROWS * i;
}

// How far into a contact the way from `q` comes, `far` along `way`: from 0, where
// it grazes one, to 1, where the contact hides the light. A way that only leaves
// the contact it starts in grazes it too.
fn solid(row: u32, q: vec3<f32>, way: vec3<f32>, far: f32) -> f32 {
  let first = u32(coat_row(row, 5u).w);
  let count = u32(coat_row(row, 6u).w);
  var into = -32.0;
  for (var k = 0u; k < count; k++) {
    let a = coat_row(first, 2u * k);
    let b = coat_row(first, 2u * k + 1u);
    let axis = b.xyz - a.xyz;
    let size = dot(axis, axis);
    let from_a = q - a.xyz;
    let along = dot(axis, way);
    // The nearest points of the way and the axis.
    let apart = size - along * along;
    var t = 0.0;
    if (apart > 1e-6 * size) { t = clamp((dot(axis, from_a) - along * dot(way, from_a)) / apart, 0.0, 1.0); }
    let ahead = dot(a.xyz + axis * t - q, way);
    let there = way * clamp(ahead, 0.0, far);
    if (size > 0.0) { t = clamp(dot(from_a + there, axis) / size, 0.0, 1.0); }
    let radius = mix(a.w, b.w, t);
    let deep = radius - distance(q + there, a.xyz + axis * t);
    into = max(into, min(deep, 0.5 * ahead) / (0.15 * radius + 1e-6));
  }
  return clamp(into, -32.0, 32.0);
}

// A lamp's strands are counted from this many slices on: the grid blurs a strand
// over a cell and a half, and nearer cannot tell those ahead from a point's own.
const LAMP_CLEAR: f32 = 1.5;

// The strands from `q` on to the hair's edge or the light, `far` along `way`, but
// for those `clear` slices from it, or where that is 0 half of those in the first
// (a cell cannot tell which are ahead); the last slice that holds any; and how
// far under the skin the way comes, from half a cell over it to half a cell
// under.
fn followed(row: u32, q: vec3<f32>, way: vec3<f32>, far: f32, clear: f32) -> f32 {
  let r = coat_ray_in(row, q, way, far);
  var strands = 0.0;
  var last = 0.0;
  var under = COAT_NO_SKIN;
  var before_skin = vec2<f32>(COAT_NO_SKIN);
  let first = floor(r.start + 0.5);
  for (var j = 0u; j < r.sides[r.axis]; j++) {
    let i = first + f32(j);
    let a = max(i - 0.5, r.start) - r.here;
    let b = min(i + 0.5, r.end) - r.here;
    if (b <= a) { break; }
    let slice = coat_slice(r, i);
    let sunk = coat_sinks(&before_skin, slice);
    let own = select(0.5 * max(min(b, 1.0) - max(a, 0.0), 0.0), clamp(clear - a, 0.0, b - a), clear > 0.0);
    strands += slice.x * (b - a - own);
    if (slice.x > 0.02) { last = b; }
    // Not the slice the way starts in, which cannot tell the skin beside it from
    // the skin ahead, nor of a lamp's those each point looks at (`coat_near`).
    if (i > r.here + max(clear, 0.25)) { under = max(under, sunk); }
  }
  // Never 0, which a cell without hair holds.
  return shares(vec3<f32>(1.0 - exp(strands / -8.0), last / COAT_LONGEST, max(0.5 + clamp(under, -0.5, 0.5), 1.0 / 255.0)));
}

// How far the skin is looked for from a cell without hair, in cells of the grid.
const SKIN_NEAR: i32 = 3;

// Where to follow a light from for the `cell` round `q`, which may be much coarser
// than the grid's own and have its middle under the skin: the middle of the
// strands in it that lie over the skin (what the grid blurs into the skin is no
// strand's), or `q` just over hair that lies on the skin, where points between it
// and that hair are read. w is 0 for any other, as one under the skin.
fn followed_from(row: u32, q: vec3<f32>, cell: vec3<f32>) -> vec4<f32> {
  let lo = coat_row(row, 3u);
  let info = coat_row(row, 4u);
  let first = u32(info.x);
  let sides = coat_sides(info.y);
  let n = vec3<i32>(sides);
  let g = (q - lo.xyz) / lo.w;
  let parts = clamp(ceil(cell / lo.w - 0.01), vec3<f32>(1.0), vec3<f32>(4.0));
  let many = vec3<u32>(parts);
  var middle = vec4<f32>(0.0);
  for (var k = 0u; k < many.x * many.y * many.z; k++) {
    let part = vec3<f32>(vec3<u32>(k % many.x, k / many.x % many.y, k / (many.x * many.y)));
    let at = clamp(floor(g + ((part + 0.5) / parts - 0.5) * cell / lo.w), vec3<f32>(0.0), sides - 1.0);
    let c = vec3<i32>(at);
    let told = probe_data.v[first + u32((c.z * n.y + c.y) * n.x + c.x)].zw;
    if (told.y > 0.0) { continue; }
    middle += dot(own_of(told.x), vec3<f32>(1.0)) * vec4<f32>(at + 0.5, 1.0);
  }
  if (middle.w > 0.0) { return vec4<f32>(lo.xyz + middle.xyz / middle.w * lo.w, 1.0); }
  // The nearest cells that know the skin say which side of it this one is on.
  for (var far = 1; far <= SKIN_NEAR; far++) {
    var under = 0.0;
    for (var k = 0; k < 6; k++) {
      var c = vec3<i32>(floor(g));
      c[k / 2] += select(-far, far, k % 2 == 1);
      if (any(c < vec3<i32>(0)) || any(c >= n)) { continue; }
      let told = probe_data.v[first + u32((c.z * n.y + c.y) * n.x + c.x)].w;
      if (told > 0.5 * COAT_NO_SKIN) { under += told; }
    }
    if (under != 0.0) { return vec4<f32>(q, step(under, 0.0)); }
  }
  return vec4<f32>(0.0);
}

// The light from `source` (a way, or a place where its w is over 0) in the
// `k`th two cells, which share a vec4, of a grid of `sides` over the coat at
// `row`: what `followed` tells of each (0: no hair there), and `solid`.
fn followed_two(row: u32, sides: vec3<f32>, k: u32, source: vec4<f32>) -> vec4<f32> {
  let n = vec3<u32>(sides);
  let c = vec3<u32>(2u * k % n.x, 2u * k / n.x % n.y, 2u * k / (n.x * n.y));
  var two = vec4<f32>(0.0);
  if (c.z >= n.z) { return two; }
  let lo = coat_row(row, 3u);
  let info = coat_row(row, 4u);
  let cell = lo.w * coat_sides(info.y) / sides;
  let placed = source.w > 0.0;
  let to = coat_local(row, vec4<f32>(source.xyz, select(0.0, 1.0, placed)));
  for (var j = 0u; j < 2u; j++) {
    let q = lo.xyz + (vec3<f32>(c) + vec3<f32>(f32(j), 0.0, 0.0) + 0.5) * cell;
    var way = to * info.z;
    var far = 1e9;
    if (placed) {
      far = max(distance(to, q), 1e-6);
      way = (to - q) / far;
    }
    two[2u * j + 1u] = solid(row, q, way, far);
    // Points read between cells how far under the skin the sun comes, which is so
    // only of what each tells from its own middle, be that under the skin. Those of
    // a lamp are too coarse for it, and the points look for the skin themselves.
    var start = vec4<f32>(q, 1.0);
    if (placed) { start = followed_from(row, q, cell); }
    if (start.w > 0.0) { two[2u * j] = followed(row, start.xyz, way, far, select(0.0, LAMP_CLEAR, placed)); }
  }
  return two;
}

// Each instance has as many invocations and as much of `lit`, for the most
// cells there may be.
@compute @workgroup_size(64)
fn follow_sun(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
  let row = row_of(id.y);
  lit[id.y * 64u * groups.x + id.x] = followed_two(row, coat_sides(coat_row(row, 7u).y), id.x, vec4<f32>(sun.xyz, 0.0));
}

// Whether a light at `p` that reaches `far` lights any of the coat at `row`.
fn reaches(row: u32, p: vec3<f32>, far: f32) -> bool {
  let q = coat_local(row, vec4<f32>(p, 1.0));
  let past = max(max(coat_row(row, 5u).xyz - q, q - coat_row(row, 6u).xyz), vec3<f32>(0.0));
  return length(past) * coat_row(row, 4u).z < far;
}

// And so has each instance for each lamp.
@compute @workgroup_size(64)
fn follow_lamps(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
  let row = row_of(id.y);
  let lamp = lamps[id.z];
  var two = vec4<f32>(0.0);
  if (reaches(row, lamp.xyz, lamp.w)) { two = followed_two(row, coat_sides(coat_row(row, 8u).y), id.x, vec4<f32>(lamp.xyz, 1.0)); }
  lit[(id.z * groups.y + id.y) * 64u * groups.x + id.x] = two;
}

@compute @workgroup_size(4, 4, 4)
fn gather(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
  let most = 4u * groups.y;
  let row = row_of(id.z / most);
  let side = u32(coat_row(row, 7u).w);
  let c = vec3<u32>(id.xy, id.z % most);
  if (any(c >= vec3<u32>(side))) { return; }
  let lo = coat_row(row, 3u);
  let cell = lo.w * coat_sides(coat_row(row, 4u).y) / f32(side);
  let q = lo.xyz + (vec3<f32>(c) + 0.5) * cell;
  // The world's point the coat has there.
  let x = coat_row(row, 0u);
  let y = coat_row(row, 1u);
  let z = coat_row(row, 2u);
  let to = q - vec3<f32>(x.w, y.w, z.w);
  let p = (cross(y.xyz, z.xyz) * to.x + cross(z.xyz, x.xyz) * to.y + cross(x.xyz, y.xyz) * to.z) / dot(x.xyz, cross(y.xyz, z.xyz));
  // Where most light comes from through brown hair.
  let o = coat_around(row, p);
  let up = 1.0 / max(o.up, vec3<f32>(1e-3));
  let down = 1.0 / max(o.down, vec3<f32>(1e-3));
  var open = vec3<f32>(0.0);
  for (var e = 0u; e < 8u; e++) {
    let l = eighth(e);
    open += l * coat_open(o, e) * exp(-0.1 * sqrt(3.0) / dot(select(down, up, l > vec3<f32>(0.0)), vec3<f32>(1.0)));
  }
  let way = safe_normalize(x.xyz * open.x + y.xyz * open.y + z.xyz * open.z, vec3<f32>(0.0, 1.0, 0.0));
  let s = gi_gather(p, way, way, 0.0, true);
  let i = 4u * (id.z / most * (most * most * most) + (c.z * side + c.y) * side + c.x);
  lit[i] = s.r;
  lit[i + 1u] = s.g;
  lit[i + 2u] = s.b;
  lit[i + 3u] = vec4<f32>(s.w, 0.0, 0.0, 0.0);
}
