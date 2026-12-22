// The hair around a point of a coat (og.groom): the strands between it and
// the hair's edge along ±x, ±y, ±z and along a ray, from the grids
// strands_density.wgsl leaves after the irradiance field's probes, and the
// contacts under it. After gi_probes.wgsl.
//
// systems/groom/density.rs `table` lays out how a point finds its coats. A
// coat's grid, box and contacts are in its own space, where each of its
// instances looks them up; what they hold counts strands, so a scaled
// instance reads the same.

// Whether the pipeline draws a coat's strands (Batch::coat): false in every
// other physical pipeline, which has none of this code.
override OG_COAT: bool = false;

struct Coat {
  up: vec3<f32>,          // strands crossed along +x, +y, +z
  down: vec3<f32>,        // and along -x, -y, -z
  open: vec3<f32>,        // the light around that comes in, of every way
  way: vec3<f32>,         // where most of it comes from; shorter the more even
  clear: f32,             // how much of it the contacts leave (`coat_around`)
  forward: vec3<f32>,     // what one strand passes on, away from the light
};

// The fragment's, for every light on it.
var<private> coat_here: Coat;
// Between it and the light being shaded (`coat_along`).
var<private> coat_ahead: vec2<f32>;
// Where the table is (0: no hair) and the rows of the coats whose box holds
// the fragment: its own, and what overlaps it (a beard under hair).
var<private> coat_table: u32;
var<private> coat_rows: array<u32, 3>;
var<private> coat_count: u32;
// The hairs a light crosses in one strand, a lock of them drawn as one.
var<private> coat_hairs: f32;

// strands_density.wgsl `packed`.
fn coat_cell(v: f32) -> vec3<f32> {
  let q = floor(vec3<f32>(v, v / 256.0, v / 65536.0));
  let root = (q - 256.0 * vec3<f32>(q.yz, 0.0)) / 255.0;
  return 16.0 * root * root;
}

fn coat_row(at: u32, i: u32) -> vec4<f32> { return probe_data.v[coat_table + at + i]; }

// A world point (w 1) or way (w 0) in the space of the coat at `row`.
fn coat_local(row: u32, p: vec4<f32>) -> vec3<f32> {
  return vec3<f32>(dot(coat_row(row, 0u), p), dot(coat_row(row, 1u), p), dot(coat_row(row, 2u), p));
}

// density.rs `bucket`.
fn coat_bucket(p: vec3<f32>, blocks: f32, buckets: u32) -> u32 {
  let c = vec3<i32>(floor(p * blocks));
  let h = bitcast<u32>((c.x * 73856093) ^ (c.y * 19349663) ^ (c.z * 83492791));
  return (h ^ (h >> 15u)) & (buckets - 1u);
}

// Finds the coats around the fragment at `p`; before all that follows.
fn coat_find(p: vec3<f32>) {
  coat_table = u32(probe_data.v[GI_HEADER_AT + 1u].y);
  coat_count = 0u;
  coat_hairs = 1.0;
  if (coat_table == 0u) { return; }
  let head = coat_row(0u, 0u);
  let held = vec2<u32>(coat_row(u32(head.y), coat_bucket(p, head.z, u32(head.x))).xy);
  for (var k = 0u; k < held.x && coat_count < 3u; k++) {
    let row = u32(coat_row(held.y, k / 4u)[k % 4u]);
    let q = coat_local(row, vec4<f32>(p, 1.0));
    let spare = coat_row(row, 3u).w;
    if (any(q < coat_row(row, 5u).xyz - spare) || any(q > coat_row(row, 6u).xyz + spare)) { continue; }
    coat_rows[coat_count] = row;
    coat_hairs = max(coat_hairs, coat_row(row, 4u).w);
    coat_count++;
  }
}

// The strands around `p` on the world's axes: along any way, the shares of
// the coat's own axes in it.
fn coat_at(p: vec3<f32>) -> Coat {
  var o: Coat;
  for (var k = 0u; k < coat_count; k++) {
    let row = coat_rows[k];
    let lo = coat_row(row, 3u);
    let info = coat_row(row, 4u);
    let first = u32(info.x);
    let side = u32(info.y);
    let g = (coat_local(row, vec4<f32>(p, 1.0)) - lo.xyz) / lo.w - 0.5;
    let base = clamp(floor(g), vec3<f32>(0.0), vec3<f32>(info.y - 2.0));
    let f = clamp(g - base, vec3<f32>(0.0), vec3<f32>(1.0));
    var up = vec3<f32>(0.0);
    var down = vec3<f32>(0.0);
    // Between the corners of the tetrahedron `f` is in: along the axis it is
    // furthest on, then the next, then the last.
    let most = select(select(vec3<u32>(0u, 0u, 1u), vec3<u32>(0u, 1u, 0u), f.y >= f.z), vec3<u32>(1u, 0u, 0u), f.x >= f.y && f.x >= f.z);
    let least = select(select(vec3<u32>(0u, 0u, 1u), vec3<u32>(0u, 1u, 0u), f.y < f.z), vec3<u32>(1u, 0u, 0u), f.x < f.y && f.x < f.z);
    let on = vec3<f32>(dot(f, vec3<f32>(most)), 0.0, dot(f, vec3<f32>(least)));
    let mid = f.x + f.y + f.z - on.x - on.z;
    let share = vec4<f32>(1.0 - on.x, on.x - mid, mid - on.z, on.z);
    var corners = array<vec3<u32>, 4>(vec3<u32>(0u), most, vec3<u32>(1u) - least, vec3<u32>(1u));
    for (var c = 0u; c < 4u; c++) {
      let at = vec3<u32>(base) + corners[c];
      let i = first + 2u * ((at.z * side + at.y) * side + at.x);
      up += probe_data.v[i].xyz * share[c];
      down += probe_data.v[i + 1u].xyz * share[c];
    }
    let x = coat_row(row, 0u);
    let y = coat_row(row, 1u);
    let z = coat_row(row, 2u);
    for (var a = 0u; a < 3u; a++) {
      let way = vec3<f32>(x[a], y[a], z[a]) * info.z;
      o.up[a] += dot(way * way, select(down, up, way > vec3<f32>(0.0)));
      o.down[a] += dot(way * way, select(up, down, way > vec3<f32>(0.0)));
    }
  }
  return o;
}

// Whether light that crossed `count` strands is spent: under 0.3% is left.
fn coat_spent(count: f32) -> bool {
  let f = coat_here.forward;
  return count * (1.0 - max(f.x, max(f.y, f.z))) > 6.0;
}

// How much of a light has met something before it is `metres` from `p` (the
// sun: on `ray`).
fn coat_met(source: ShadowLight, ray: SunRay, p: vec3<f32>, l: vec3<f32>, metres: f32) -> f32 {
  if (source.sun) { return 1.0 - sun_ray_open(ray, metres); }
  return 1.0 - light_visibility(source, p + l * metres, l, INTEGRATED);
}

// The strands the light of `source` (towards `l`, `far` away) crosses on its
// way to `p`, and how far from `p` it enters the hair (m). Summed slice by
// slice of the grid across the ray's main axis. A cell is coarser than the
// hair's edge: where the light has a shadow map (`mapped`), a slice counts as
// far as the map holds something before it, the first strands the light
// meets. Without one the sum starts half a cell on, as a cell cannot tell
// which strands are ahead of the one at `p`.
fn coat_along(source: ShadowLight, mapped: bool, p: vec3<f32>, l: vec3<f32>, far: f32) -> vec2<f32> {
  var o = vec2<f32>(0.0);
  var ray: SunRay;
  if (mapped && source.sun) { ray = sun_ray(p); }
  for (var k = 0u; k < coat_count; k++) {
    let row = coat_rows[k];
    let lo = coat_row(row, 3u);
    let info = coat_row(row, 4u);
    let side = u32(info.y);
    let cells = u32(info.x) + 2u * side * side * side;
    // In the coat's space, where a metre of the world is 1 / info.z.
    let q = coat_local(row, vec4<f32>(p, 1.0));
    let way = coat_local(row, vec4<f32>(l, 0.0)) * info.z;
    let size = abs(way);
    var a = 0u;
    if (size.y > size.x) { a = 1u; }
    if (size.z > size[a]) { a = 2u; }
    let b = (a + 1u) % 3u;
    let c = (a + 2u) % 3u;
    let ahead = sign(way[a]);
    let slope = way / size[a];
    let over = 1.0 / select(way, vec3<f32>(1e-9), size < vec3<f32>(1e-9));
    // In and out of the box round the strands.
    let near_side = (coat_row(row, 5u).xyz - q) * over;
    let far_side = (coat_row(row, 6u).xyz - q) * over;
    let enter = min(near_side, far_side);
    let leave = max(near_side, far_side);
    let g = (q - lo.xyz) / lo.w - 0.5;
    // Slices are counted along the ray from the grid's corner.
    let here = g[a] * ahead;
    let slice = lo.w / size[a];
    let metres = slice * info.z;
    let start = here + max(max(enter.x, max(enter.y, enter.z)) / slice, select(0.5, 0.0, mapped));
    let out = min(min(leave.x, min(leave.y, leave.z)), far / info.z) / slice;
    let edge = out * metres;
    let end = here + out;
    let first = floor(start + 0.5);
    var met = 1.0;
    for (var j = 0u; j < side; j++) {
      let i = first + f32(j);
      let from_here = max(i - 0.5, start) - here;
      let share = min(i + 0.5, end) - here - from_here;
      if (share <= 0.0 || coat_spent(o.x)) { break; }
      if (mapped) {
        met = coat_met(source, ray, p, l, (from_here + 0.5 * share) * metres);
        // Nothing from here to the light, or something past all the hair.
        if (met <= 0.0 || (j == 1u && coat_met(source, ray, p, l, edge) >= 1.0)) {
          o.y = max(o.y, edge);
          break;
        }
      }
      let at = g + slope * (i - here);
      let base = clamp(floor(at), vec3<f32>(0.0), vec3<f32>(info.y - 2.0));
      let f = clamp(at - base, vec3<f32>(0.0), vec3<f32>(1.0));
      var corner = vec3<u32>(base);
      corner[a] = u32(clamp(round(at[a]), 0.0, info.y - 1.0));
      var own = vec3<f32>(0.0);
      // Between three of the slice's cells, as in `coat_at`.
      let most = max(f[b], f[c]);
      let least = min(f[b], f[c]);
      let parts = vec3<f32>(1.0 - most, most - least, least);
      for (var n = 0u; n < 3u; n++) {
        let i = (corner.z * side + corner.y) * side + corner.x;
        own += coat_cell(probe_data.v[cells + i / 4u][i % 4u]) * parts[n];
        corner[select(c, b, (f[b] >= f[c]) == (n == 0u))] += 1u;
      }
      let crossed = dot(way * way, own) / size[a];
      if (crossed > 0.02) { o.y = max(o.y, (from_here + share) * metres); }
      o.x += crossed * share * met;
    }
  }
  return o;
}

// How much of a light towards `l`, `far` away, the coats' contacts leave a
// point: the head under the hair. A cell is too coarse for a solid's outline.
fn coat_clear(p: vec3<f32>, l: vec3<f32>, far: f32) -> f32 {
  var clear = 1.0;
  for (var c = 0u; c < coat_count; c++) {
    let row = coat_rows[c];
    let first = u32(coat_row(row, 5u).w);
    let count = u32(coat_row(row, 6u).w);
    if (count == 0u) { continue; }
    let scale = coat_row(row, 4u).z;
    let q = coat_local(row, vec4<f32>(p, 1.0));
    let way = coat_local(row, vec4<f32>(l, 0.0)) * scale;
    for (var k = 0u; k < count; k++) {
      let a = coat_row(first, 2u * k);
      let b = coat_row(first, 2u * k + 1u);
      let axis = b.xyz - a.xyz;
      let size = dot(axis, axis);
      let from_a = q - a.xyz;
      let along = dot(axis, way);
      // The nearest points of the ray and the axis.
      let apart = size - along * along;
      var t = 0.0;
      if (apart > 1e-6 * size) { t = clamp((dot(axis, from_a) - along * dot(way, from_a)) / apart, 0.0, 1.0); }
      let s = clamp(dot(a.xyz + axis * t - q, way), 0.0, far / scale);
      if (size > 0.0) { t = clamp(dot(from_a + way * s, axis) / size, 0.0, 1.0); }
      // A ray that only leaves the contact it starts on is clear of it.
      if (s <= 0.0) { continue; }
      let radius = mix(a.w, b.w, t);
      clear *= 1.0 - smoothstep(0.0, 0.15 * radius + 1e-6, radius - distance(q + way * s, a.xyz + axis * t));
    }
  }
  return clear;
}

// How much of the light around `p` the contacts leave it: each hides the
// share of all directions its nearest sphere spans, half of them at its
// surface.
fn coat_around(p: vec3<f32>) -> f32 {
  var clear = 1.0;
  for (var c = 0u; c < coat_count; c++) {
    let row = coat_rows[c];
    let first = u32(coat_row(row, 5u).w);
    let count = u32(coat_row(row, 6u).w);
    let at = coat_local(row, vec4<f32>(p, 1.0));
    for (var k = 0u; k < count; k++) {
      let a = coat_row(first, 2u * k);
      let b = coat_row(first, 2u * k + 1u);
      let axis = b.xyz - a.xyz;
      let t = clamp(dot(at - a.xyz, axis) / max(dot(axis, axis), 1e-12), 0.0, 1.0);
      let q = mix(a.w, b.w, t) / max(distance(at, a.xyz + axis * t), 1e-6);
      clear *= 0.5 + 0.5 * sqrt(max(1.0 - q * q, 0.0));
    }
  }
  return clear;
}

// Dual scattering (Zinke et al., 2008): of the light that crossed `count`
// strands, x..z what they passed on forwards, coloured by each (`forward` of
// coat_here), and w what met none of them. `count` is a mean: the rays to
// a point meet more strands or fewer, spread as Poisson's, and those that
// meet few carry most of the light. The mean of forward^strands over them is
// exp(-count * (1 - forward)), far less coloured than forward^count.
fn coat_light(count: f32) -> vec4<f32> {
  let straight = exp(-count);
  return vec4<f32>(exp(-count * (vec3<f32>(1.0) - coat_here.forward)) - straight, straight);
}

// How much of the light around comes in along `way`.
fn coat_toward(way: vec3<f32>) -> vec3<f32> {
  let c = coat_light(dot(way * way, select(coat_here.down, coat_here.up, way > vec3<f32>(0.0))));
  return (c.xyz + c.w) * coat_here.clear;
}

// What light met on its way through strands leaves one of them by, towards
// `v`: `l` is where it came from, `root` the strand. Crossing strands turns
// it round them but not back (Zinke's forward half), so it reaches this one
// from the half round `l`, evenly. What the strand reflects and scatters
// goes back over that half; what passes through it leaves on the far side,
// seen against the light: 0 beside it, 2 facing it, 1 across.
fn coat_spread(h: Hair, root: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
  let sin_l = clamp(dot(root, l), -1.0, 1.0);
  let across = cross(root, v);
  let size = length(across) * length(cross(root, l));
  let turn = dot(across, cross(root, l)) / max(size, 1e-6) * smoothstep(0.0, HAIR_TILT, size);
  return hair_scatter(h.scatter + h.front, sin_l, turn * 2.0 / PI)
    + hair_scatter(h.through * 2.0 * smoothstep(1.0, -1.0, turn), sin_l, 0.0);
}

// What stands round the strand at `p` that leaves light by `h`, after
// coat_find: what comes in from around, the mean over the six ways, and its way.
fn coat_enter(p: vec3<f32>, h: Hair) {
  coat_here = coat_at(p);
  // Each of its hairs passes on what goes through it and half of what it
  // reflects. (`scatter` stands for light other hairs have passed already.)
  coat_here.forward = pow(pow(h.through, vec3<f32>(1.0 / coat_hairs)) + 0.5 * h.front, vec3<f32>(coat_hairs));
  var sum = vec3<f32>(0.0);
  for (var a = 0u; a < 3u; a++) {
    let u = coat_light(coat_here.up[a]);
    let d = coat_light(coat_here.down[a]);
    sum += u.xyz + u.w + d.xyz + d.w;
    coat_here.way[a] = dot(u.xyz + u.w - d.xyz - d.w, vec3<f32>(1.0 / 3.0));
  }
  coat_here.clear = coat_around(p);
  coat_here.open = sum / 6.0 * coat_here.clear;
}
