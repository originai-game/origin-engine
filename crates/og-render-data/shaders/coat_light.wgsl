// What reaches every instance of a coat, found once for its cells rather than
// at each pixel (systems/groom/density.rs): `follow_sun` counts the strands
// the sun crosses on its way to each cell, and `gather` the irradiance
// field's light in a few of them. Both are written apart and copied behind
// the coats' grids, which they read. After coat_grid.wgsl.

@group(0) @binding(0) var<storage, read> probe_data: ProbeWords;
@group(0) @binding(1) var gi_moments: texture_2d_array<f32>;
@group(0) @binding(2) var moments_sampler: sampler;
// Towards the sun.
@group(0) @binding(3) var<uniform> sun: vec4<f32>;
@group(0) @binding(4) var<storage, read_write> lit: array<vec4<f32>>;

fn gi_moment_read(uv: vec2<f32>, layer: u32) -> vec2<f32> {
  return textureSampleLevel(gi_moments, moments_sampler, uv, layer, 0.0).rg;
}

// The row of instance `i`, whose rows are in the table's order.
fn row_of(i: u32) -> u32 {
  coat_table = u32(probe_data.v[GI_HEADER_AT + 1u].y);
  return u32(coat_row(0u, 0u).w) + 8u * i;
}

// The strands from `q` on to the hair's edge, half of those in the first slice
// (a cell cannot tell which are ahead); the last slice that holds any; and how
// far under the skin the way comes, from half a cell over it to half a cell
// under.
fn followed(row: u32, q: vec3<f32>) -> f32 {
  let scale = coat_row(row, 4u).z;
  let r = coat_ray_in(row, q, coat_local(row, vec4<f32>(sun.xyz, 0.0)) * scale, 1e9);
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
    let sunk = coat_sinks(&before_skin, slice.y);
    strands += slice.x * (b - a - 0.5 * max(min(b, 1.0) - max(a, 0.0), 0.0));
    if (slice.x > 0.02) { last = b; }
    // Not the cell's own slice: its middle, where the way starts, is a whole
    // number of slices on but for rounding, which would let some rows in.
    if (i > r.here + 0.25) { under = max(under, sunk); }
  }
  return shares(vec3<f32>(1.0 - exp(strands / -8.0), last / COAT_LONGEST, 0.5 + clamp(under, -0.5, 0.5)));
}

// Four cells an invocation, which share a vec4. Each instance has as many
// invocations and as much of `lit`, for the most cells there may be.
@compute @workgroup_size(64)
fn follow_sun(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) groups: vec3<u32>) {
  let own = row_of(id.y);
  let sides = coat_sides(coat_row(own, 7u).y);
  let n = vec3<u32>(sides);
  let c = vec3<u32>(4u * id.x % n.x, 4u * id.x / n.x % n.y, 4u * id.x / (n.x * n.y));
  if (c.z >= n.z) { return; }
  let lo = coat_row(own, 3u);
  let cell = lo.w * coat_sides(coat_row(own, 4u).y) / sides;
  let at = vec3<f32>(c) + 0.5;
  var four = vec4<f32>(0.0);
  for (var k = 0u; k < 4u; k++) { four[k] = followed(own, lo.xyz + (at + vec3<f32>(f32(k), 0.0, 0.0)) * cell); }
  lit[id.y * 64u * groups.x + id.x] = four;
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
  let s = gi_gather(p, way, way, true);
  let i = 4u * (id.z / most * (most * most * most) + (c.z * side + c.y) * side + c.x);
  lit[i] = s.r;
  lit[i + 1u] = s.g;
  lit[i + 2u] = s.b;
  lit[i + 3u] = vec4<f32>(s.w, 0.0, 0.0, 0.0);
}
