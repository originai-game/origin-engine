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
// Whether those strands are hair and nothing else (material.rs
// `is_only_hair`). The layers a surface can have besides, compiled into the
// pipeline, cost it time even where it has none of them.
override OG_ONLY_HAIR: bool = false;

struct Coat {
  lit: vec3<f32>,         // what the strand gives back of an even light around
  glint: f32,             // how much of that light meets it before any other
  way: vec3<f32>,         // where most of it comes from; shorter the more even
  on: vec3<f32>,          // what each scatters on, past its highlights
};

// The fragment's, for every light on it.
var<private> coat_here: Coat;
// Between it and the light being shaded (`coat_along`).
var<private> coat_ahead: vec4<f32>;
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

// Whether light that crossed `count` strands is spent: under 1% is left.
fn coat_spent(count: f32) -> bool { return count > 36.0; }

// How far towards a light (m) its shadow map is read from a strand: past the
// strand's own ribbon, whose hairs `coat_lock` shades.
fn coat_past() -> f32 {
  if (coat_count == 0u) { return 0.0; }
  return coat_hairs / HAIRS_PER_METRE * coat_row(coat_rows[0], 4u).z;
}

// How much of a light gets past every one of `count` strands on its way, a mean:
// fewer where hair lies in locks than where it lies evenly. Fitted to the real
// hairs of a head and a pelt.
fn coat_missed(count: f32) -> f32 {
  let half = 1.0 + 0.5 * count;
  return 1.0 / (half * half);
}

// How much of what a slice holds lies before `u` slices past its middle, its
// strands shared with the slices beside it.
fn coat_share(u: f32) -> f32 {
  let c = clamp(u, -1.0, 1.0);
  return 0.5 + c - 0.5 * c * abs(c);
}

// The light of `source` (towards `l`, `far` away) on its way to `p`: the
// strands it crosses, how far from `p` it enters the hair (m), how much of it
// the skin on its way leaves (the shadow map cannot tell skin from hair, and is
// read past both), and how much of it meets no strand. The grid holds how many
// strands there are but not where: a light's shadow map (`mapped`) knows which
// points the light meets first, and strands count for the share of it that
// something hides.
fn coat_along(source: ShadowLight, mapped: bool, p: vec3<f32>, l: vec3<f32>, far: f32) -> vec4<f32> {
  var o = vec4<f32>(0.0, 0.0, -1.0, 1.0);
  // Its map misses what is within a texel and a half of `p` (`tile_shadow`),
  // which is as thick as the hair where the light shines wide: those strands
  // are counted.
  var missed = 0.0;
  var near = 0.0;
  if (mapped) {
    o.w = light_visibility(source, p + l * coat_past(), l, INTEGRATED);
    missed = coat_past() + 1.5 * shadow_tile(u32(source.light.direction_slot.w)).lens.x * far;
  }
  for (var k = 0u; k < coat_count; k++) {
    let r = coat_ray(coat_rows[k], p, l, far);
    // The grid blurs a strand over a cell and a half: nearer, it cannot tell
    // those ahead from `p`'s own, and would lay more or fewer before the hair's
    // face by where in a cell that lies.
    let first = floor(r.start + 1.0);
    let clear = max(r.start - r.here, 1.5);
    let end = r.end - r.here;
    let past = min(missed / r.metres, end);
    for (var j = 0u; j < r.side; j++) {
      let i = first + f32(j);
      let ahead = i - r.here;
      if (ahead >= end + 1.0 || coat_spent(o.x) || o.z >= COAT_UNDER) { break; }
      let slice = coat_slice(r, i);
      if (slice.x > 0.02) { o.y = max(o.y, min(ahead + 0.5, end) * r.metres); }
      let before = coat_share(clear - ahead);
      o.x += slice.x * max(coat_share(end - ahead) - before, 0.0);
      near += slice.x * max(coat_share(past - ahead) - before, 0.0);
      // The slice nearest `p` may lie behind it.
      if (i > r.here) { o.z = max(o.z, slice.y); }
    }
  }
  if (mapped) {
    o.w *= coat_missed(near);
    o.x *= 1.0 - o.w;
  } else { o.w = coat_missed(o.x); }
  return vec4<f32>(o.xy, coat_bare(o.z), o.w);
}

// `coat_along` for the sun, whose way through a coat coat_light.wgsl has
// followed from every cell. How far under the skin it comes is read between
// cells before it is judged: what the skin leaves of each cell's light would
// blur its edge over a cell.
fn coat_sun(mapped: bool, p: vec3<f32>, l: vec3<f32>) -> vec4<f32> {
  var o = vec4<f32>(0.0, 0.0, 1.0, 1.0);
  // The map is read past the hair's face, as a surface reads it past its own:
  // hair that slants from the sun would shade itself in steps of a texel.
  // `missed` is how much of the way to the sun that leaves out.
  var missed = 0.0;
  if (mapped) {
    let cascade = cascade_index(p);
    let out = safe_normalize(coat_here.way, l);
    let facing = dot(out, l);
    let open = cascade_sample(cascade, p + l * coat_past(), out, clamp(facing, 0.0, 1.0), false);
    o.w = select(open, 1.0, open < 0.0);
    missed = coat_past() + cascade_past(cascade, facing) / max(facing, 0.1);
  }
  for (var k = 0u; k < coat_count; k++) {
    let row = coat_rows[k];
    let lo = coat_row(row, 3u);
    let info = coat_row(row, 4u);
    let lit = coat_row(row, 7u);
    let side = u32(lit.y);
    let g = (coat_local(row, vec4<f32>(p, 1.0)) - lo.xyz) / (lo.w * info.y / lit.y) - 0.5;
    let cells = coat_corners(g, lit.y);
    var way = vec3<f32>(0.0);
    for (var c = 0u; c < 4u; c++) {
      let at = cells.at[c];
      let i = (at.z * side + at.y) * side + at.x;
      way += shares_of(probe_data.v[u32(lit.x) + i / 4u][i % 4u]) * cells.share[c];
    }
    let size = abs(coat_local(row, vec4<f32>(l, 0.0)) * info.z);
    let metres = lo.w / max(size.x, max(size.y, size.z)) * info.z;
    o.x += count_of(way.x);
    o.y = max(o.y, (64.0 * way.y + 1.0) * metres);
    o.z = min(o.z, coat_bare(way.z - 0.5));
  }
  if (mapped) {
    // Those strands are counted, as if spread evenly over the way.
    o.w *= coat_missed(o.x * min(missed / max(o.y, 1e-6), 1.0));
    o.x *= 1.0 - o.w;
  } else { o.w = coat_missed(o.x); }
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

// What a strand scatters on of the light it stops, by a power of what its hairs
// absorb: of light from one way (`BEAM`), which other strands send back to a lit
// one, and from all around (`AROUND`), which loses by the hairs it crosses as
// well. Fitted to light traced through the real hairs of heads and pelts, of
// seven colours.
const COAT_BEAM: vec2<f32> = vec2<f32>(6.27, 0.564);
const COAT_AROUND: vec3<f32> = vec3<f32>(4.5, 0.92, 4.0);

fn coat_on(absorbed: vec3<f32>, rate: vec2<f32>) -> vec3<f32> { return exp(-rate.x * pow(absorbed, vec3<f32>(rate.y))); }

// What is left of a light that crossed `count` strands, with what they
// scattered on: half of what each stops goes on, whatever its colour. `count` is
// a mean: the rays to a point meet more strands or fewer (`coat_missed`), and
// those that meet few carry most of the light.
fn coat_light(count: f32) -> f32 { return coat_missed(0.5 * count); }

// What the hairs of a strand (`root`), a lock of them, leave of a light from
// `l` for those of them seen from `v`: less the further round it the light
// comes from. Fitted to traced locks of 3 to 80 hairs.
fn coat_lock(root: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> f32 {
  let across = cross(root, v);
  let beside = cross(root, l);
  let turn = dot(across, beside) / max(length(across) * length(beside), 1e-6);
  return 1.0 / (1.0 + coat_hairs * (0.18 - 0.148 * turn));
}

// What a strand (`root`) gives back towards `v` of a light from `l` that
// crossed `count` others, past the highlights off its surface. Light leaves a
// hair leaning along it as it came, and hairs that lie side by side keep it so
// from one to the next, only spread wider: a sun that shines down hanging hair
// is not seen from beside it. What came along the hair and is hardly absorbed
// spreads more in each strand it crosses: pale hair under such a sun is warmer
// from the side than towards its highlight. `spread` is how far the light's own
// rays vary in their lean along the strand.
fn coat_scatter(roughness: f32, root: vec3<f32>, v: vec3<f32>, l: vec3<f32>, count: f32, spread: f32) -> vec3<f32> {
  let own = 2.482 * roughness * roughness;
  let apart = 0.545 * dot(root, l) * coat_here.on;
  let square = max(own * own * (1.0 + count) + spread + apart * apart * count, vec3<f32>(1e-8));
  let lean = dot(root, l + v);
  // A Gaussian, one over all ways however wide.
  return coat_here.on * exp(-0.5 * lean * lean / square) * sqrt((1.0 / square + 0.5 * PI) / (2.0 * PI)) / (2.0 * PI);
}

// `v` along the first four eighths, sqrt(3) times.
fn along_eighths(v: vec3<f32>) -> vec4<f32> {
  return vec4<f32>(-v.x, v.x, -v.x, v.x) + vec4<f32>(-v.yy, v.yy) - v.z;
}

// What the strand at `p` is given by the light around it, after coat_find: an
// even light, by eighths on its coat's axes. The hair's edge is taken for the
// plane through where the three axes of an eighth leave the hair.
fn coat_enter(p: vec3<f32>, color: vec3<f32>, front: vec3<f32>, root: vec3<f32>, v: vec3<f32>) {
  let absorbed = coat_absorbs(color);
  coat_here.on = 2.052 * coat_on(absorbed, COAT_BEAM);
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
  let around = 1.0 - exp(-COAT_AROUND.z * coat_hairs * absorbed);
  // Four of the eighths (`eighth` 0 to 3) and, turned over, their opposites (7
  // to 4): how far each leans along the strand, and comes round it from the
  // side the eye sees.
  let leans = along_eighths(strand / sqrt(3.0));
  let lean_v = dot(strand, eye);
  let size = sqrt(max((1.0 - lean_v * lean_v) * (1.0 - leans * leans), vec4<f32>(0.0)));
  let turn = (along_eighths(eye / sqrt(3.0)) - lean_v * leans) / max(size, vec4<f32>(1e-6)) * smoothstep(vec4<f32>(0.0), vec4<f32>(HAIR_TILT), size);
  // `hair_scatter` of each, an eighth of all ways or PI / 2 of them.
  let evenly = 0.5 * 0.752 * (0.67 * 0.25 + 0.33 * (1.0 - abs(leans)));
  let around_it = 0.5 * 0.752 * 0.67 * 0.25 * turn;
  let up = 1.0 / max(o.up, vec3<f32>(1e-3));
  let down = 1.0 / max(o.down, vec3<f32>(1e-3));
  let count = sqrt(3.0) / (vec4<f32>(down.x, up.x, down.x, up.x) + vec4<f32>(down.yy, up.yy) + down.z);
  let count_over = sqrt(3.0) / (vec4<f32>(up.x, down.x, up.x, down.x) + vec4<f32>(up.yy, down.yy) + up.z);
  let open = vec4<f32>(o.even.x, o.odd.x, o.even.y, o.odd.y);
  let open_over = vec4<f32>(o.odd.w, o.even.w, o.odd.z, o.even.z);
  // How much of what is scattered on towards the eye comes from the far side
  // of each axis: the eighths' shares, their products, come to one.
  let past = smoothstep(vec3<f32>(-1.0), vec3<f32>(1.0), -eye);
  let near = 1.0 - past;
  let share = vec4<f32>(near.x, past.x, near.x, past.x) * vec4<f32>(near.yy, past.yy) * near.z;
  let share_over = vec4<f32>(past.x, near.x, past.x, near.x) * vec4<f32>(past.yy, near.yy) * past.z;
  let back = color * (1.0 - front);
  // What it neither reflects nor gives back in the coat's colour.
  let on = coat_on(absorbed, COAT_AROUND.xy) * (1.0 - front) * (1.0 - clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)));
  var apart = vec4<f32>(0.0);
  for (var c = 0u; c < 3u; c++) {
    let given = exp(-count * around[c]) * open * (back[c] * (evenly + around_it) + on[c] * share);
    let given_over = exp(-count_over * around[c]) * open_over * (back[c] * (evenly - around_it) + on[c] * share_over);
    coat_here.lit[c] = dot(given + given_over, vec4<f32>(1.0));
    apart += given - given_over;
  }
  coat_here.glint = 0.125 * (dot(exp(-count), open) + dot(exp(-count_over), open_over));
  // The irradiance along this is the mean of the eighths' radiance, each by
  // what it gives, of light that varies with the cosine.
  let way = vec3<f32>(dot(apart, vec4<f32>(-1.0, 1.0, -1.0, 1.0)), dot(apart, vec4<f32>(-1.0, -1.0, 1.0, 1.0)), -dot(apart, vec4<f32>(1.0)));
  coat_here.way = axes * way * (1.5 / sqrt(3.0) / max(dot(coat_here.lit, vec3<f32>(1.0)), 1e-6));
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
