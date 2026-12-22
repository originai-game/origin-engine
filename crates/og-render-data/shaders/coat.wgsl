// The hair around a point of a coat (og.groom): the strands between it and
// the hair's edge along its coat's axes and along a ray, and how much of the
// light around it the skin and the contacts leave, from the grids
// strands_density.wgsl fills after the irradiance field's probes
// (coat_grid.wgsl). After gi_probes.wgsl.
//
// A coat's grid, box and contacts are in its own space, where each of its
// instances looks them up; what they hold counts strands, so a scaled
// instance reads the same.

// Whether the pipeline draws a coat's strands (Batch::coat): false in every
// other physical pipeline, which has none of this code.
override OG_COAT: bool = false;

struct Coat {
  lit: vec3<f32>,         // what the strand gives back of an even light around
  glint: f32,             // how much of that light meets it before any other
  way: vec3<f32>,         // where most of it comes from; shorter the more even
  spent: vec3<f32>,       // what a light loses in each strand it crosses
  on: vec3<f32>,          // what each scatters on, past its highlights
};

// The fragment's, for every light on it.
var<private> coat_here: Coat;
// Between it and the light being shaded (`coat_along`).
var<private> coat_ahead: vec3<f32>;
// The rows of the coats whose box holds the fragment: its own, and what
// overlaps it (a beard under hair).
var<private> coat_rows: array<u32, 3>;
var<private> coat_count: u32;
// The hairs a light crosses in one strand, a lock of them drawn as one.
var<private> coat_hairs: f32;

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

// Whether light that crossed `count` strands is spent: under 0.3% is left.
fn coat_spent(count: f32) -> bool {
  let s = coat_here.spent;
  return count * min(s.x, min(s.y, s.z)) > 6.0;
}

// The strands the light of `source` (towards `l`, `far` away) crosses on its
// way to `p`, how far from `p` it enters the hair (m) and how much of it the
// skin on its way leaves: the shadow map cannot tell skin from hair, and is
// read past both. A cell is coarser than the hair's edge: where the light has
// a shadow map (`mapped`), strands count as far as the map holds something
// before them, the first the light meets. Without one the sum starts half a
// cell on, as a cell cannot tell which strands are ahead of the one at `p`.
fn coat_along(source: ShadowLight, mapped: bool, p: vec3<f32>, l: vec3<f32>, far: f32) -> vec3<f32> {
  var o = vec3<f32>(0.0, 0.0, -1.0);
  for (var k = 0u; k < coat_count; k++) {
    let r = coat_ray(coat_rows[k], p, l, far);
    var met = 1.0;
    var past = 0u;
    var last = -1.0;
    let start = r.start + select(0.5, 0.0, mapped);
    let first = floor(start + 0.5);
    for (var j = 0u; j < r.side; j++) {
      let i = first + f32(j);
      let from_here = max(i - 0.5, start) - r.here;
      let share = min(i + 0.5, r.end) - r.here - from_here;
      if (share <= 0.0 || coat_spent(o.x) || o.z >= COAT_UNDER) { break; }
      if (mapped && met > 0.0) {
        met = 1.0 - light_visibility(source, p + l * ((from_here + 0.5 * share) * r.metres), l, INTEGRATED);
        // Nothing from here to the light.
        if (met <= 0.0) { o.y = max(o.y, (r.end - r.here) * r.metres); }
      }
      let slice = coat_slice(r, i);
      if (slice.x > 0.02) { o.y = max(o.y, (from_here + share) * r.metres); }
      o.x += slice.x * share * met;
      // The slice nearest `p` may lie behind it.
      if (i <= r.here) { continue; }
      o.z = max(o.z, slice.y);
      // The casters' bias has the map clear up to a few slices before a skin
      // the light grazes: on for as long as it nears one.
      if (met <= 0.0) {
        past++;
        if (slice.y <= last || past == 3u) { break; }
      }
      last = slice.y;
    }
  }
  return vec3<f32>(o.xy, coat_bare(o.z));
}

// `coat_along` for the sun, whose way through a coat coat_light.wgsl has
// followed from every cell: the strands in the first slice of the grid, in
// the next two and past them, how far the last ones are, and how far under the
// skin the way comes. That is read between cells before it is judged: what the
// skin leaves of each cell's light would blur its edge over a cell.
fn coat_sun(mapped: bool, p: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
  var o = vec3<f32>(0.0, 0.0, 1.0);
  var ray: SunRay;
  if (mapped) { ray = sun_ray(p); }
  for (var k = 0u; k < coat_count; k++) {
    let row = coat_rows[k];
    let lo = coat_row(row, 3u);
    let info = coat_row(row, 4u);
    let lit = coat_row(row, 7u);
    let side = u32(lit.y);
    let g = (coat_local(row, vec4<f32>(p, 1.0)) - lo.xyz) / (lo.w * info.y / lit.y) - 0.5;
    let cells = coat_corners(g, lit.y);
    var strands = vec3<f32>(0.0);
    var way = vec3<f32>(0.0);
    for (var c = 0u; c < 4u; c++) {
      let at = cells.at[c];
      let i = (at.z * side + at.y) * side + at.x;
      let two = probe_data.v[u32(lit.x) + i / 2u];
      let cell = select(two.xy, two.zw, i % 2u == 1u);
      strands += shares_of(cell.x) * cells.share[c];
      way += shares_of(cell.y) * cells.share[c];
    }
    strands = counts_of(strands);
    let size = abs(coat_local(row, vec4<f32>(l, 0.0)) * info.z);
    let metres = lo.w / max(size.x, max(size.y, size.z)) * info.z;
    let last = 64.0 * way.x + 1.0;
    o.y = max(o.y, last * metres);
    let bare = coat_bare(way.y - 0.5);
    if (!mapped) {
      o.x += dot(strands, vec3<f32>(0.5, 1.0, 1.0));
      o.z = min(o.z, bare);
      continue;
    }
    let near = 1.0 - sun_ray_open(ray, 0.5 * metres);
    if (near > 0.0) {
      o.x += strands.x * near;
      let next = 1.0 - sun_ray_open(ray, 2.0 * metres);
      if (next > 0.0) {
        o.x += strands.y * next;
        // As many of the far ones as lie before where the map clears, halfway
        // on from the last read that holds something.
        if (strands.z > 0.02) {
          let held = 1.0 - sun_ray_open(ray, 0.5 * (3.0 + max(last, 3.0)) * metres);
          o.x += strands.z * (0.25 * next + 0.5 * held);
        }
      }
    }
    o.z = min(o.z, bare);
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

// The colour one hair passes on across its middle in a coat of `color`. Light
// leaves a coat after many hairs, so each takes far less of it than the coat
// does (Chiang et al., 2016, at a hair's mean roughness round itself): a hair
// that took the coat's colour would leave the coat a fifth as bright.
fn coat_pigment(color: vec3<f32>) -> vec3<f32> { return exp(-4.0 * coat_absorbs(color)); }

// What such a hair absorbs a radius of the way through it.
fn coat_absorbs(color: vec3<f32>) -> vec3<f32> {
  let depth = log(clamp(color, vec3<f32>(1e-5), vec3<f32>(1.0))) / 5.888;
  return depth * depth;
}

// What a light loses in each strand of `coat_hairs` hairs it crosses, that
// absorb `absorbed` of it, and what the strand scatters on. The rates are
// fitted to light traced through the real hairs of heads and pelts, of six
// colours: of one way (`BEAM`), which other strands send back to a lit one, and
// from all around (`AROUND`).
const COAT_BEAM: vec2<f32> = vec2<f32>(20.0, 12.0);
const COAT_AROUND: vec2<f32> = vec2<f32>(1.0, 4.2);

fn coat_loss(absorbed: vec3<f32>, rate: vec2<f32>) -> vec3<f32> { return 1.0 - exp(-rate.x * coat_hairs * absorbed); }

fn coat_on(absorbed: vec3<f32>, rate: vec2<f32>) -> vec3<f32> { return exp(-rate.y * absorbed); }

// What light that crossed `count` strands is on the way to the next: x..z
// what they scattered on and w what met none of them. `count` is a mean: the
// rays to a point meet more strands or fewer, spread as Poisson's, and those
// that meet few carry most of the light.
fn coat_light(count: f32) -> vec4<f32> {
  let straight = exp(-count);
  return vec4<f32>(max(exp(-count * coat_here.spent) - straight, vec3<f32>(0.0)), straight);
}

// What a strand (`root`) gives back towards `v` of a light from `l` that
// crossed `count` others, past the highlights off its surface. Light leaves a
// hair leaning along it as it came, and hairs that lie side by side keep it so
// from one to the next, only spread wider: a sun that shines down hanging hair
// is not seen from beside it.
fn coat_scatter(roughness: f32, root: vec3<f32>, v: vec3<f32>, l: vec3<f32>, count: f32) -> vec3<f32> {
  let width = 2.6 * roughness * roughness * sqrt(1.0 + count);
  // One over all ways, however wide.
  let cone = hair_gauss(width, dot(root, l + v)) * sqrt(1.0 + 0.5 * PI * width * width) / (2.0 * PI);
  return coat_here.on * cone;
}

// What a strand (`root`) of albedo `scatter` gives back towards `v` of the light
// around it that comes from `l`, on the side it comes from.
fn coat_back(scatter: vec3<f32>, root: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
  let across = cross(root, v);
  let beside = cross(root, l);
  let size = length(across) * length(beside);
  let turn = dot(across, beside) / max(size, 1e-6) * smoothstep(0.0, HAIR_TILT, size);
  return hair_scatter(scatter, clamp(dot(root, l), -1.0, 1.0), turn);
}

// What the strand at `p` is given by the light around it, after coat_find: an
// even light, by eighths on its coat's axes. The hair's edge is taken for the
// plane through where the three axes of an eighth leave the hair.
fn coat_enter(p: vec3<f32>, color: vec3<f32>, front: vec3<f32>, root: vec3<f32>, v: vec3<f32>) {
  let absorbed = coat_absorbs(color);
  coat_here.spent = coat_loss(absorbed, COAT_BEAM);
  coat_here.on = 1.33 * coat_on(absorbed, COAT_BEAM);
  // By itself where no coat is laid out round it.
  var o = Around(vec3<f32>(0.0), vec3<f32>(0.0), vec4<f32>(1.0), vec4<f32>(1.0));
  var axes = mat3x3<f32>(1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0);
  if (coat_count > 0u) {
    let row = coat_rows[0];
    let scale = coat_row(row, 4u).z;
    axes = mat3x3<f32>(coat_row(row, 0u).xyz * scale, coat_row(row, 1u).xyz * scale, coat_row(row, 2u).xyz * scale);
    o = coat_around(row, p);
    for (var k = 1u; k < coat_count; k++) {
      let more = coat_turned(coat_around(coat_rows[k], p), coat_rows[k], row);
      o = Around(o.up + more.up, o.down + more.down, o.even * more.even, o.odd * more.odd);
    }
  }
  let strand = root * axes;
  let eye = v * axes;
  let around = coat_loss(absorbed, COAT_AROUND);
  // What it neither reflects nor gives back in the coat's colour.
  let on = coat_on(absorbed, COAT_AROUND) * (1.0 - front) * (1.0 - clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)));
  // How much of what is scattered on towards the eye comes from the far side
  // of each axis: the eighths' shares, their products, come to one.
  let past = smoothstep(vec3<f32>(-1.0), vec3<f32>(1.0), -eye);
  let up = 1.0 / max(o.up, vec3<f32>(1e-3));
  let down = 1.0 / max(o.down, vec3<f32>(1e-3));
  var way = vec3<f32>(0.0);
  for (var e = 0u; e < 8u; e++) {
    let l = eighth(e);
    let count = sqrt(3.0) / dot(select(down, up, l > vec3<f32>(0.0)), vec3<f32>(1.0));
    let open = coat_open(o, e);
    let light = exp(-count * around) * open;
    let share = select(1.0 - past, past, l > vec3<f32>(0.0));
    // Each is an eighth of all ways, PI / 2 of them.
    let given = light * (0.5 * PI * coat_back(color * (1.0 - front), strand, eye, l) + on * (share.x * share.y * share.z));
    coat_here.lit += given;
    coat_here.glint += 0.125 * exp(-count) * open;
    way += l * dot(given, vec3<f32>(1.0));
  }
  // The irradiance along this is the mean of the eighths' radiance, each by
  // what it gives, of light that varies with the cosine.
  coat_here.way = axes * way * (1.5 / max(dot(coat_here.lit, vec3<f32>(1.0)), 1e-6));
}

// The irradiance field's light round `p` in a coat: its gather, made for the
// middles of a few cells of each coat (coat_light.wgsl) and read between them.
fn coat_gi(p: vec3<f32>) -> GiSample {
  var o = GiSample(vec4<f32>(0.0), vec4<f32>(0.0), vec4<f32>(0.0), 0.0);
  if (!OG_GI || coat_count == 0u || probe_data.v[GI_HEADER_AT].x < 0.5) { return o; }
  let row = coat_rows[0];
  let lo = coat_row(row, 3u);
  let lit = coat_row(row, 7u);
  let side = u32(lit.w);
  let cells = coat_corners((coat_local(row, vec4<f32>(p, 1.0)) - lo.xyz) / (lo.w * coat_row(row, 4u).y / lit.w) - 0.5, lit.w);
  for (var c = 0u; c < 4u; c++) {
    let at = cells.at[c];
    let i = u32(lit.z) + 4u * ((at.z * side + at.y) * side + at.x);
    o.r += probe_data.v[i] * cells.share[c];
    o.g += probe_data.v[i + 1u] * cells.share[c];
    o.b += probe_data.v[i + 2u] * cells.share[c];
    o.w += probe_data.v[i + 3u].x * cells.share[c];
  }
  return o;
}
