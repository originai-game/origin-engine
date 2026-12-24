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

// What the fragment's strand scatters on past its highlights, for every light
// on it.
var<private> coat_beam: vec3<f32>;
// How much hair lies round it, on the axes of its first coat, and those axes.
var<private> coat_round: Around;
var<private> coat_axes: mat3x3<f32>;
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

// The strands before a point that a light's map shows `open` to it, of the
// `count` its grid tells for all the points around: those the light meets have
// none, so what hides the others, all but `missed` of them, is that much thicker.
fn coat_before(count: f32, missed: f32, open: f32) -> f32 { return count * (1.0 - open) / max(1.0 - missed, 0.01); }

// The light of `source` (towards `l`, `far` away) on its way to `p`: the
// strands it crosses, how far from `p` it enters the hair (m), how much of it
// the skin on its way leaves (the shadow map cannot tell skin from hair, and is
// read past both), and how much of it meets no strand. The grid holds how many
// strands there are but not where: a light's shadow map (`mapped`) knows which
// points the light meets first (`coat_before`).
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
    var before_skin = vec2<f32>(COAT_NO_SKIN);
    for (var j = 0u; j < r.sides[r.axis]; j++) {
      let i = first + f32(j);
      let ahead = i - r.here;
      if (ahead >= end + 1.0 || coat_spent(o.x) || o.z >= COAT_UNDER) { break; }
      let slice = coat_slice(r, i);
      let under = coat_sinks(&before_skin, slice.y);
      if (slice.x > 0.02) { o.y = max(o.y, min(ahead + 0.5, end) * r.metres); }
      let before = coat_share(clear - ahead);
      o.x += slice.x * max(coat_share(end - ahead) - before, 0.0);
      near += slice.x * max(coat_share(past - ahead) - before, 0.0);
      // The slice nearest `p` may lie behind it.
      if (i > r.here) { o.z = max(o.z, under); }
    }
  }
  let missed_all = coat_missed(o.x);
  if (mapped) {
    o.w *= coat_missed(near);
    o.x = coat_before(o.x, missed_all, o.w);
  } else { o.w = missed_all; }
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
    let out = coat_out(l);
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
    let sides = coat_sides(lit.y);
    let n = vec2<u32>(sides.xy);
    let g = (coat_local(row, vec4<f32>(p, 1.0)) - lo.xyz) / (lo.w * coat_sides(info.y) / sides) - 0.5;
    let cells = coat_corners(g, sides);
    var way = vec3<f32>(0.0);
    for (var c = 0u; c < 4u; c++) {
      let at = cells.at[c];
      let i = (at.z * n.y + at.y) * n.x + at.x;
      way += shares_of(probe_data.v[u32(lit.x) + i / 4u][i % 4u]) * cells.share[c];
    }
    let size = abs(coat_local(row, vec4<f32>(l, 0.0)) * info.z);
    let metres = lo.w / max(size.x, max(size.y, size.z)) * info.z;
    o.x += count_of(way.x);
    o.y = max(o.y, (COAT_LONGEST * way.y + 1.0) * metres);
    o.z = min(o.z, coat_bare(way.z - 0.5));
  }
  let missed_all = coat_missed(o.x);
  if (mapped) {
    // Those strands are counted, as if spread evenly over the way.
    o.w *= coat_missed(o.x * min(missed / max(o.y, 1e-6), 1.0));
    o.x = coat_before(o.x, missed_all, o.w);
  } else { o.w = missed_all; }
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
// one, and from all around (`AROUND`), which comes from its far side to the eye.
// Fitted to light traced through the real hairs of heads and pelts, of seven
// colours.
const COAT_BEAM: vec2<f32> = vec2<f32>(6.27, 0.564);
const COAT_AROUND: vec2<f32> = vec2<f32>(5.265, 0.462);

fn coat_on(absorbed: vec3<f32>, rate: vec2<f32>) -> vec3<f32> { return exp(-rate.x * pow(absorbed, vec3<f32>(rate.y))); }

// Before every light on a strand of `color`, after coat_find.
fn coat_enter(p: vec3<f32>, color: vec3<f32>) {
  coat_beam = 2.4 * coat_on(coat_absorbs(color), COAT_BEAM);
  // By itself where no coat is laid out round it.
  coat_round = Around(vec3<f32>(0.0), vec3<f32>(0.0), vec4<f32>(1.0), vec4<f32>(1.0));
  coat_axes = mat3x3<f32>(1.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 1.0);
  if (coat_count == 0u) { return; }
  let row = coat_rows[0];
  let scale = coat_row(row, 4u).z;
  coat_axes = mat3x3<f32>(coat_row(row, 0u).xyz * scale, coat_row(row, 1u).xyz * scale, coat_row(row, 2u).xyz * scale);
  coat_round = coat_around(row, p);
  for (var k = 1u; k < coat_count; k++) {
    let more = coat_turned(coat_around(coat_rows[k], p), coat_rows[k], row);
    coat_round = Around(coat_round.up + more.up, coat_round.down + more.down, coat_round.even * more.even, coat_round.odd * more.odd);
  }
}

// The way out of the hair from the strand, or `other` where no way is.
fn coat_out(other: vec3<f32>) -> vec3<f32> {
  return safe_normalize(coat_axes * (1.0 / (1.0 + coat_round.up) - 1.0 / (1.0 + coat_round.down)), other);
}

// What is left of a light that crossed `count` strands, with what they
// scattered on, whatever their colour: more than meets none of them where they
// are few, hardly more where they are many. `count` is a mean: the rays to a
// point meet more strands or fewer, and those that meet few carry most of the
// light. Fitted to the light and the strands before each point of a traced pelt.
fn coat_light(count: f32) -> f32 { return pow(1.0 + 0.2 * count, -3.2); }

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
  let apart = 0.545 * dot(root, l) * coat_beam;
  let square = max(own * own * (1.0 + count) + spread + apart * apart * count, vec3<f32>(1e-8));
  let lean = dot(root, l + v);
  // A Gaussian, one over all ways however wide.
  return coat_beam * exp(-0.5 * lean * lean / square) * sqrt((1.0 / square + 0.5 * PI) / (2.0 * PI)) / (2.0 * PI);
}

// The light around a strand, as it gives it to the eye.
struct CoatAround {
  light: vec3<f32>,       // past the surface of its hairs
  glint: vec3<f32>,       // off it
};

// How much of a light from all round a hair its surface sends to the eye from
// the hair's far side, where it grazes: `hair_albedo`'s R over |sin(phi/2)| past
// the root of a half, for an eye whose way makes a sine of `c` with the hair.
fn coat_grazed(c: f32) -> f32 {
  return 0.2929 + c * (-0.6803 + c * (0.7381 + c * (-0.4245 + c * (0.1267 - c * 0.0155))));
}

// The light `gi`, the sky and what the screen shows round it (`bounce`) give the
// strand, after coat_enter. A hair sends light on leaning along it as it
// came, so what the eye sees of it came from a cone round the hair: hanging hair
// shows the horizon, hair that lies towards the eye the sky behind it. Four ways
// round that cone, two on the eye's side of the hair and two past it, stand for
// all of it. Found after the lights, as they would hold all this over their loops.
fn coat_ambient(color: vec3<f32>, roughness: f32, front: vec3<f32>, root: vec3<f32>, v: vec3<f32>, gi: GiSample, bounce: vec3<f32>, intensity: f32) -> CoatAround {
  let o = coat_round;
  let up = 1.0 / max(o.up, vec3<f32>(1e-3));
  let down = 1.0 / max(o.down, vec3<f32>(1e-3));
  // The wider its rough surface spreads the light, the less the middle of all
  // that reaches the eye leans: fur that points at the eye is lit from around
  // it, not by the skin behind it alone.
  let own = 2.482 * roughness * roughness;
  let along = dot(root, v);
  let lean = along / (1.0 + own * own);
  // Halfway between the eye's side of the hair and either side of it.
  let facing = safe_normalize(v - along * root, vec3<f32>(0.0)) * sqrt(max(0.5 - 0.5 * lean * lean, 0.0));
  let beside = cross(root, facing);
  // Of an even light, a quarter from each way: past the highlights, what comes
  // back to the eye's side has the hair's colour; what comes through, what other
  // strands scattered on.
  let kept = 0.25 * (1.0 - front);
  let back = kept * 1.2 * color;
  let through = kept * 2.855 * coat_on(coat_absorbs(color), COAT_AROUND) * (1.0 - clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)));
  // Each side of the hair's surface reflects its own light: what grazes a pelt
  // from behind it met the skin. The strand's other hairs hide the light from
  // either side as they do a lamp's (`coat_lock`, at an eighth of a turn).
  let grazed = coat_grazed(length(cross(root, v)));
  let glint_past = 0.5 * grazed / (1.0 + 0.2847 * coat_hairs);
  let glint_near = 0.5 * (front - grazed) / (1.0 + 0.0753 * coat_hairs);
  var given = CoatAround(vec3<f32>(0.0), vec3<f32>(0.0));
  // What the strands before the skin pass on where it hides the way past the
  // hair: they are lit from the eye's side, the first two ways.
  var from_skin: array<vec3<f32>, 2>;
  for (var k = 0u; k < 4u; k++) {
    // Those past the hair first.
    let near = k >= 2u;
    let side = k % 2u;
    let l = select(-facing, facing, near) + select(-beside, beside, side == 0u) - lean * root;
    let way = l * coat_axes;
    // The hair's edge is taken for the plane through where the axes leave it.
    let count = 1.0 / max(dot(abs(way), select(down, up, way > vec3<f32>(0.0))), 1e-6);
    let s = clamp(0.5 + 0.5 * sqrt(3.0) * way, vec3<f32>(0.0), vec3<f32>(1.0));
    let t = 1.0 - s;
    let open = dot(mix(o.even, o.odd, s.x), vec4<f32>(t.y, s.y, t.y, s.y) * vec4<f32>(t.zz, s.zz));
    let hidden = (1.0 - open) * (1.0 - exp(-0.091 * count));
    var lit = open * through;
    if (near) {
      lit = (open + hidden) * back + from_skin[side];
    } else { from_skin[side] = hidden * through; }
    let light = ambient_irradiance(gi_reflected_sky(sky_from(l) * frame.params.x, 1.0, l, gi), l);
    given.light += diffuse_sum(light, vec3<f32>(0.0), bounce, intensity) * lit;
    given.glint += light * open * exp(-count) * select(vec3<f32>(glint_past), glint_near, near);
  }
  return given;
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
  let cells = coat_corners((coat_local(row, vec4<f32>(p, 1.0)) - lo.xyz) / (lo.w * coat_sides(coat_row(row, 4u).y) / lit.w) - 0.5, vec3<f32>(lit.w));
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
