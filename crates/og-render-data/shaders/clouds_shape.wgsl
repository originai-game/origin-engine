// The clouds' shape (clouds.rs): the baked fields and the density they
// give a point of a volumetric layer. First of the clouds' files in the
// sky's module (media/sky.rs) and the shadow bake's (clouds/shadow.rs);
// each module defines `cloud_clock`, the clouds' life phase the shape is
// drawn at (the frame's in the sky, clouds_march.wgsl; the bake's own
// rounded one, cloud_shadow_bake.wgsl).
//
// The model is Schneider's dimensional profile and up-rez ("Nubis,
// Evolved", SIGGRAPH 2022; "Nubis³", SIGGRAPH 2023), on fields of Origin's own, for each of the
// two volumetric layers (frame.wgsl CLOUD_LAYER):
//   - the map (clouds_noise.wgsl) holds the fields that place clouds: the
//     broad decks, the heaps, the great heaps, the rolls, and the kinds'
//     field, which says for each column which of the layer's two kinds it
//     takes; the kind's numbers (`CloudKind`) are mixed by that share, so
//     a layer of cumulus grows towers in patches, or turns to a sheet;
//   - the kind's numbers say how the column is placed (a weight for each
//     field), how high its base and its top stand, how its envelope rounds
//     (widest a little over its base and narrowing to its top, as a dome
//     does, or flat as a sheet), whether a tower spreads into an anvil
//     under the layer's top, and how deep the noise erodes it: with the
//     column's place they make the dimensional profile, 0 at the cloud's
//     skin and rising inward (cloud_column, cloud_profile);
//   - the noise erodes the profile: the cloud is where the profile passes
//     the noise, so the billows' round middles stand out of the surface
//     and the creases between them cut into it, with a soft Nubis density
//     ramp and wisps at its base (cloud_density_from).
// The wind leans the envelope (the layer's shear: the map is read moved
// downwind with height), never the billows, whose noise stands where the
// point is. Heaps live and die (the life phase, CLOUD_FIELD.z): each grows
// up from nothing, stands, and dissolves, at its own time.

// The shape volume and its repeating sampler, the detail volume and the
// map's three layers (clouds.rs, clouds_noise.wgsl).
@group(1) @binding(1) var cloud_noise: texture_3d<f32>;
@group(1) @binding(2) var cloud_sampler: sampler;
@group(1) @binding(7) var cloud_detail: texture_3d<f32>;
@group(1) @binding(8) var cloud_map: texture_2d_array<f32>;

// Characteristic softness of a cloud's boundary in the eroded profile (0 to 1),
// shared by the shadow bake (cloud_edge_in) and raymarcher base edge. Softer
// than a clay shell so billow edges and wispy tops feather naturally into air.
const CLOUD_EDGE: f32 = 0.16;

fn cloud_remap(v: f32, lo: f32, hi: f32) -> f32 {
  return clamp((v - lo) / max(hi - lo, 1e-4), 0.0, 1.0);
}

// The field's period, metres: four tiles of the scale, which every field
// and every noise read repeats in.
fn cloud_period() -> f32 {
  return 4.0 * frame.clouds[CLOUD_FIELD].x;
}

// A form of cloud's numbers (clouds/kinds.rs `CloudForm`), five rows of four.
struct CloudKind {
  // x: its base over the layer's (m), y: the tallest it stands (m), z: how
  // much a heap's vigour sets its height, w: the share of its height over
  // which its base becomes whole (a tower's flat, a sheet's ragged).
  shape: vec4<f32>,
  // x: the power its top rounds off by (2 a dome, more a tower with a flat
  // top, 1 a sheet), y: the share of its height where it is widest, z: how
  // much it narrows from there to its base, w: how far a tower spreads into
  // an anvil under the layer's top.
  dome: vec4<f32>,
  // The weights of the fields that place it: the broad decks, the heaps,
  // the rolls and the great heaps.
  place: vec4<f32>,
  // x: how much of the field its side takes from edge to core, y: how deep
  // the billows erode it, z: its density (of the layer's), w: the billows'
  // frequency (of the scale's).
  erode: vec4<f32>,
  // x: how wispy its base is, y: its waves (billows drawn into bands across
  // the wind), z: the weight of the small cells (altocumulus), w: how much
  // its heaps live and die.
  more: vec4<f32>,
};

// Layer `layer`'s two kinds mixed: `share` of its second.
fn cloud_kind(layer: u32, share: f32) -> CloudKind {
  return CloudKind(
    mix(cloud_row(layer, 5u), cloud_row(layer, 10u), share),
    mix(cloud_row(layer, 6u), cloud_row(layer, 11u), share),
    mix(cloud_row(layer, 7u), cloud_row(layer, 12u), share),
    mix(cloud_row(layer, 8u), cloud_row(layer, 13u), share),
    mix(cloud_row(layer, 9u), cloud_row(layer, 14u), share),
  );
}

// `t` at `uv` through a cubic B-spline of its texels (Sigg and Hadwiger,
// "Fast Third-Order Texture Filtering", GPU Gems 2, 2005: four reads
// between texels): its slope has no step from one texel to the next.
fn cloud_cubic(uv: vec2<f32>, layer: i32) -> vec4<f32> {
  let size = vec2<f32>(textureDimensions(cloud_map));
  let st = uv * size - 0.5;
  let i = floor(st);
  let f = st - i;
  let f2 = f * f;
  let f3 = f2 * f;
  let w0 = (1.0 - 3.0 * f + 3.0 * f2 - f3) / 6.0;
  let w1 = (4.0 - 6.0 * f2 + 3.0 * f3) / 6.0;
  let w3 = f3 / 6.0;
  let g0 = w0 + w1;
  let g1 = 1.0 - g0;
  let h0 = (i - 0.5 + w1 / g0) / size;
  let h1 = (i + 1.5 + w3 / g1) / size;
  return g0.y * (g0.x * textureSampleLevel(cloud_map, cloud_sampler, vec2<f32>(h0.x, h0.y), layer, 0.0) + g1.x * textureSampleLevel(cloud_map, cloud_sampler, vec2<f32>(h1.x, h0.y), layer, 0.0))
    + g1.y * (g0.x * textureSampleLevel(cloud_map, cloud_sampler, vec2<f32>(h0.x, h1.y), layer, 0.0) + g1.x * textureSampleLevel(cloud_map, cloud_sampler, vec2<f32>(h1.x, h1.y), layer, 0.0));
}

// The map's two layers over the field's point `xz` (metres): every read of
// the map, the march's, the light's and the shadow bake's, so they are of
// one cloud. `exact`: between texels by a cubic (near the eye).
struct CloudPlace {
  a: vec4<f32>,
  b: vec4<f32>,
};

fn cloud_place(xz: vec2<f32>, exact: bool) -> CloudPlace {
  let uv = xz / cloud_period();
  if (!exact) {
    return CloudPlace(textureSampleLevel(cloud_map, cloud_sampler, uv, 0, 0.0), textureSampleLevel(cloud_map, cloud_sampler, uv, 1, 0.0));
  }
  return CloudPlace(cloud_cubic(uv, 0), cloud_cubic(uv, 1));
}

// How much of a field stands in cloud for a cover of `c0`, the profile
// `edge` wide: the fields are even, so about `c0`, set so that the cloud
// seen from straight over it covers `c0` of the ground (measured over a
// field of cumulus: the share of a frame looking down from 14 km that is
// cloud, within two hundredths from 0.2 to 0.7). A closed deck still has
// its seams, thin where the field is low; only a whole cover stands in
// every column's core.
fn cloud_stand(c0: f32, edge: f32) -> f32 {
  return mix(c0 + edge * (0.1 * smoothstep(0.6, 1.0, c0) - 0.04 * min(c0 * 5.0, 1.0)), 1.0 + edge, cloud_whole(c0));
}

// How far a cover of `c0` is whole: 0 up to a closed deck with seams, 1 where every column stands in cloud.
fn cloud_whole(c0: f32) -> f32 {
  return smoothstep(0.97, 1.0, c0);
}

// The share of a layer's second kind in a column whose kinds' field reads
// `field`, for a layer of `mix` of it: a column takes the second kind where
// the field is under the share, over a soft edge between patches.
fn cloud_share(field: f32, mix: f32) -> f32 {
  let w = 0.12;
  return smoothstep(field - w, field + w, mix * (1.0 + 2.0 * w) - w);
}

// The billows' frequencies of a column's two kinds, and the share of the
// second. A noise is read at each kind's own and the reads mixed, never at
// a frequency between them: a frequency multiplies the point's place in the
// whole field, so one that changed by a hundredth from a column to the next
// moved the noise by hundreds of metres, and across every patch where a
// layer's kinds meet drew the billows out along the share's contours, into
// long parallel fibres and combed edges.
struct CloudPitch {
  first: f32,
  second: f32,
  share: f32,
};

fn cloud_pitch(layer: u32, share: f32) -> CloudPitch {
  let first = cloud_row(layer, 8u).w;
  let second = cloud_row(layer, 13u).w;
  return CloudPitch(first, second, select(share, 0.0, first == second));
}

// Two unrelated reads `a` and `b` mixed by `share`, spread back to one
// read's variance about its middle (as cloud_detail_at's).
fn cloud_two(a: vec4<f32>, b: vec4<f32>, share: f32) -> vec4<f32> {
  let v = mix(a, b, share) - vec4<f32>(0.5);
  return clamp(vec4<f32>(0.5) + v / sqrt(share * share + (1.0 - share) * (1.0 - share)), vec4<f32>(0.0), vec4<f32>(1.0));
}

// The shape volume at `p` times the billows' frequency, moved by `offset`,
// at the mip of a footprint of `texels` of it (at frequency 1), from
// `least` to `most`.
fn cloud_billows(p: vec3<f32>, offset: vec3<f32>, pitch: CloudPitch, texels: f32, least: f32, most: f32) -> vec4<f32> {
  var a = vec4<f32>(0.0);
  var b = vec4<f32>(0.0);
  if (pitch.share < 1.0) {
    a = textureSampleLevel(cloud_noise, cloud_sampler, p * pitch.first + offset, clamp(log2(max(texels * pitch.first, 1.0)), least, most));
    if (pitch.share <= 0.0) { return a; }
  }
  b = textureSampleLevel(cloud_noise, cloud_sampler, p * pitch.second + offset, clamp(log2(max(texels * pitch.second, 1.0)), least, most));
  if (pitch.share >= 1.0) { return b; }
  return cloud_two(a, b, pitch.share);
}

// The small cells of a layer at its field point `xz` (altocumulus' rows of
// cloudlets): the shape volume's cells, flat across the layer.
fn cloud_cells_small(xz: vec2<f32>, pitch: CloudPitch) -> f32 {
  let p = vec3<f32>(xz / frame.clouds[CLOUD_FIELD].x, 0.0);
  return smoothstep(0.45, 0.7, cloud_billows(p, vec3<f32>(0.0, 0.0, 0.37), pitch, 1.0, 1.0, 1.0).b);
}

// A kind's field at a column of map `pl`: its fields by their weights
// (`place`; `great` its great heaps, the storm cells for a kind that
// spreads an anvil), broken into cloudlets by the small `cells` as much as its
// `more.z` says, about their mean, so the cloudlets cover what the cover
// says. (Taken off the field whole, they left an altocumulus at half cover
// a few scattered flecks.)
fn cloud_field(place: vec4<f32>, more: vec4<f32>, pl: CloudPlace, cells: f32, great: f32) -> f32 {
  let field = dot(place, vec4<f32>(pl.a.r, pl.a.g, pl.b.g, great)) / max(place.x + place.y + place.z + place.w, 1e-3);
  return field - more.z * 0.6 * (0.55 - cells);
}

// A layer at one point of its field, at one height.
struct CloudColumn {
  // How far inside a cloud it stands: 0 at the cloud's edge and outside
  // it, 1 in its core.
  inside: f32,
  // The world height its cloud starts at (m).
  low: f32,
  // Over `low`, metres: where its base becomes whole; its core's top; its
  // envelope's top in this column.
  base: f32,
  height: f32,
  top: f32,
  // An anvil in this column: how far inside it (0 none), its top and its
  // depth there over `low` (m).
  anvil: vec3<f32>,
  // How far its heap has dissolved (0 standing or growing, 1 gone).
  decay: f32,
  // Its layer's wave crests there (cloud_waves; 1 for a kind without waves).
  waves: f32,
  kind: CloudKind,
  pitch: CloudPitch,
};

// A heap's life at phase `p` (0 to 1): it grows up from nothing over the
// first three tenths, stands, and dissolves over the last two fifths. x:
// how much of it stands, y: how tall it stands (of its height: risen as it
// grew, sinking as it goes), z: how far it has dissolved. Each is the same
// at 0 and 1, so a phase that wraps draws no edge.
fn cloud_life(p: f32) -> vec3<f32> {
  let grow = smoothstep(0.0, 0.3, p);
  let gone = smoothstep(0.6, 1.0, p);
  let stands = grow * (1.0 - gone);
  return vec3<f32>(stands, grow * (1.0 - gone * gone), gone * (1.0 - smoothstep(0.97, 1.0, p)));
}

// How far the shape noise moves a cloud's outline at its base, of the scale
// (400 m at the default, of which the noise takes up to a quarter each way).
const CLOUD_BENT: f32 = 0.045;

// How far a kind's base is a deck's, torn and wispy, and not a heap's.
fn cloud_decked(k: CloudKind) -> f32 {
  return smoothstep(0.2, 0.5, k.more.x);
}

// Layer `layer` at the field's point `at` (x, the world height, z): its
// envelope read downwind by the layer's shear with height, its kinds mixed
// by the column's share, its heaps at their phases.
fn cloud_column(layer: u32, at: vec3<f32>, exact: bool) -> CloudColumn {
  let l0 = cloud_row(layer, 0u);
  let l2 = cloud_row(layer, 2u);
  let rise = at.y - l0.z;
  // The envelope's lobes: the column is read moved by the shape noise, by
  // CLOUD_BENT at the layer's base and by an eighth of its height more over
  // it, so a base's outline is bent every few hundred metres and a tall
  // cloud swells and narrows as it rises. (Read straight up, a tower's side
  // was the field's one contour at every height: a smooth pillar. Not moved
  // at its base, a heap seen from under it was a slab with that smooth
  // contour for its edge: the field is so steep there that the billows,
  // which erode a share of it, moved the edge by a few metres.)
  let lobe_at = vec3<f32>(at.x, at.z, at.y) / frame.clouds[CLOUD_FIELD].x * 4.0;
  let lobes = vec2<f32>(
    textureSampleLevel(cloud_noise, cloud_sampler, lobe_at, 2.0).r,
    textureSampleLevel(cloud_noise, cloud_sampler, lobe_at.yzx + vec3<f32>(0.37, 0.53, 0.11), 2.0).r,
  ) - 0.5;
  let xz = at.xz - l2.xy * rise + lobes * (CLOUD_BENT * frame.clouds[CLOUD_FIELD].x + 0.25 * max(rise, 0.0));
  let pl = cloud_place(xz, exact);
  // Each kind's own field, and the share of the second weighed by where
  // each kind's field stands: across the patches' edges the column takes
  // the kind whose clouds are there (by the share alone, a storm tower's
  // height mixed into a fair cumulus' field drew a wall along the edge, and
  // two kinds' numbers mixed into one place a band neither kind stood in).
  // A kind that spreads an anvil stands on the storm cells in place of the
  // great heaps, and takes its share of the layer where they are strongest
  // (by the kinds' patches, a storm's tower was cut along their edges into
  // narrow columns, a crowd of them standing a few kilometres apart).
  let anvils = vec2<f32>(cloud_row(layer, 6u).w, cloud_row(layer, 11u).w);
  var storms = 0.0;
  var kinds = pl.a.b;
  if (max(anvils.x, anvils.y) > 0.0) {
    storms = textureSampleLevel(cloud_map, cloud_sampler, xz / cloud_period(), 2, 0.0).r;
    kinds = select(storms, 1.0 - storms, anvils.y > 0.0);
  }
  let share_field = cloud_share(kinds, l2.z);
  var cells = 1.0;
  if (max(cloud_row(layer, 9u).z, cloud_row(layer, 14u).z) > 0.0) {
    cells = cloud_cells_small(at.xz, cloud_pitch(layer, share_field));
  }
  let first = max(cloud_field(cloud_row(layer, 7u), cloud_row(layer, 9u), pl, cells, select(pl.b.b, storms, anvils.x > 0.0)), 0.0);
  let second = max(cloud_field(cloud_row(layer, 12u), cloud_row(layer, 14u), pl, cells, select(pl.b.b, storms, anvils.y > 0.0)), 0.0);
  let share = share_field * second / max(share_field * second + (1.0 - share_field) * first, 1e-4);
  let field = mix(first, second, share);
  let k = cloud_kind(layer, share);
  let pitch = cloud_pitch(layer, share);
  // The heaps' life, at the map's smooth phase where the heap stands (the
  // great ones half a life on, and slower).
  let living = frame.clouds[CLOUD_FIELD].w * k.more.w;
  let clock = cloud_clock();
  let small = cloud_life(fract(pl.b.r + clock));
  let great = cloud_life(fract(pl.b.r + 0.5 + 0.8 * clock));
  let weights = k.place.x + k.place.y + k.place.z + k.place.w;
  let edge = k.erode.x;
  // A heap grows out from its core and dissolves back into it: the edge it
  // stands within moves in by how much of it is not standing, and the cover
  // reaches a little further so a field of heaps at every phase covers what
  // it would standing still. Under a whole cover none draws back: where one
  // did, the deck opened.
  let heaped = (k.place.y + k.place.w) / max(weights, 1e-3);
  let towers = k.place.w / max(k.place.y + k.place.w, 1e-3);
  let life = mix(small.x, great.x, towers);
  let shrink = living * heaped * (1.0 - cloud_whole(l0.x)) * (1.2 * edge * (1.0 - life) - 0.25 * edge);
  // A storm's tower stands a little wider than its cover says of the sky
  // round it, a cell's whole core.
  let cover = min(l0.x + 0.1 * min(k.dome.w, 1.0), 1.0);
  // A tall heap rises as a stack of bubbles: its side swells out and draws
  // in by the shape noise some kilometre round and less tall, so a tower
  // stands as heaped lumps a kilometre across. (By the field's contour
  // alone, moved by the lobes, a congestus' side rose as one upright wall
  // the billows only roughened: a pillar.)
  var bubbles = 0.0;
  let tall = smoothstep(1500.0, 4000.0, k.shape.y) * heaped;
  if (tall > 0.0) {
    let q = vec3<f32>(at.x, at.z, at.y * 1.6) / frame.clouds[CLOUD_FIELD].x * 1.5;
    bubbles = 0.9 * tall * (textureSampleLevel(cloud_noise, cloud_sampler, q, 1.5).r - 0.5) * smoothstep(0.0, 600.0, rise);
  }
  let raw_inside = (field - 1.0 + cloud_stand(cover, edge) - shrink) / edge - bubbles;
  let inside = clamp(raw_inside, 0.0, 1.0);
  // Its height: the kind's tallest, by the heap's vigour, risen as it grew,
  // and never through the layer's top.
  let room = max(l0.w - k.shape.x, 1.0);
  let grown = mix(1.0, mix(small.y, great.y, towers), living * heaped);
  // The vigour: a heap's own (smooth across where heaps merge), a sheet's
  // field (thick where it is, thin at its seams).
  let vigour = mix(field, pl.a.a, heaped);
  // A heap's top is a crowd of turrets, each a rising bubble of its own
  // height, and a sheet's top swells and sags: the shape noise's billows
  // across the column, a third of a heap's height deep and a quarter of a
  // sheet's. (By a smooth dome alone a heap's top was one round shell, a
  // loaf the billows only roughened, and a sea of stratus a plain.)
  let turret = cloud_billows(vec3<f32>(at.x, at.z, 0.0) / frame.clouds[CLOUD_FIELD].x * 2.0, vec3<f32>(0.0, 0.0, 0.71), pitch, 1.0, 2.5, 2.5).r;
  let turrets = 1.0 - mix(0.25, 0.38, heaped) * turret;
  // A sheet of waves swells on their crests and sags in their troughs, as
  // deep as its waves are (a sea of stratus some 100 m: by the billows'
  // erosion alone, its waves only roughened a level top).
  var waves = 1.0;
  if (k.more.y > 0.0) { waves = cloud_waves(layer, at.xz); }
  let swell = mix(1.0, 0.55 + 0.45 * waves, k.more.y);
  let tallest = k.shape.y * mix(1.0, 0.25 + 0.75 * vigour, k.shape.z) * (0.3 + 0.7 * grown);
  // A heap's base is no plane: it stands higher under the creases between
  // its turrets, by up to a quarter of a kilometre.
  let lift = heaped * min(0.3 * tallest, 250.0) * turret;
  let height = min(tallest * turrets * swell, room - lift);
  let girth = k.dome.y * height;
  let out = 1.0 - inside;
  let top = girth + (height - girth) * pow(max(1.0 - out * out, 0.0), 1.0 / k.dome.x);
  // A storm's towers reach the layer's top and spread under it into an
  // anvil streaming downwind: over the column, the storm cells read at four
  // points upwind of it (none without a wind), each farther and more
  // blurred than the last and counting for less, so the anvil is a wedge
  // that leaves its tower's top and widens and thins downwind for some
  // two scales. Its top is the layer's (the tropopause the towers spread
  // under), flat; it is deepest over its tower, a fifth of the layer, and
  // its underside rises away from it. Read only near the top. (Read at one
  // point upwind, blurred over kilometres, the anvils of a stormy sky ran
  // together into one deck; a lens a tenth of the layer deep a third of a
  // scale downwind read from the ground as the tower's own top.)
  var anvil = vec3<f32>(0.0);
  if (k.dome.w > 0.0 && rise > 0.7 * room) {
    let fall = cloud_row(layer, 3u).yz;
    let downwind = fall / max(length(fall), 1e-4) * step(1e-8, dot(fall, fall));
    let reach = k.dome.w * frame.clouds[CLOUD_FIELD].x * 0.5;
    let stand = 1.0 - cloud_stand(l0.x, edge);
    var spread = 0.0;
    for (var i = 0; i < 4; i++) {
      let f = f32(i);
      let uv = (xz - downwind * reach * f) / cloud_period();
      let wide = textureSampleLevel(cloud_map, cloud_sampler, uv, 2, 2.0 + 0.7 * f).r * mix(1.0, great.x, living);
      spread = max(spread, (wide - stand + 0.1 - 0.04 * f) / (0.2 + 0.05 * f));
    }
    spread = smoothstep(0.0, 1.0, spread);
    anvil = vec3<f32>(spread, room * 0.98, room * (0.05 + 0.15 * spread));
  }
  let gone = mix(small.z, great.z, towers) * living * heaped;
  return CloudColumn(inside, l0.z + k.shape.x + lift, k.shape.w * height, height, top, anvil, gone, waves, k, pitch);
}

// How far in from a cloud's edge its columns hold the cloud's own density
// (of `inside`).
const CLOUD_MARGIN: f32 = 0.5;

fn cloud_thin(col: CloudColumn) -> f32 {
  return smoothstep(0.0, CLOUD_MARGIN, max(col.inside, col.anvil.x));
}

// How far in from a cloud's side the profile is whole (of `inside`).
const CLOUD_SIDE: f32 = 1.0;

fn cloud_ease(x: f32) -> f32 {
  let t = clamp(x, 0.0, 1.0);
  return t * (2.0 - t);
}

// The heights (lo, hi) the cloud of `col` stands between in its column, its
// envelope and its anvil (lo over hi: none): where cloud_profile is not 0.
fn cloud_column_span(col: CloudColumn) -> vec2<f32> {
  var span = vec2<f32>(1e9, -1e9);
  if (col.inside > 0.0) { span = vec2<f32>(col.low, col.low + col.top); }
  if (col.anvil.x > 0.0) {
    span = vec2<f32>(min(span.x, col.low + col.anvil.y - col.anvil.z), max(span.y, col.low + col.anvil.y));
  }
  return span;
}

// How far the column's cloud stands over its low, at `y` metres over it.
fn cloud_base(col: CloudColumn, y: f32) -> f32 {
  return cloud_ease(y / max(col.base, 1.0));
}

// The dimensional profile of `col` at `y` metres over its low: 0 at the
// cloud's skin and outside it, 1 in its body; the anvil's slab where it is
// the wider.
fn cloud_profile(col: CloudColumn, y: f32) -> f32 {
  var anvil = 0.0;
  if (col.anvil.x > 0.0) {
    // Down from its top (0) to its underside (1): whole a tenth under its
    // flat top, thinning down to its ragged underside and out to its edge.
    let down = (col.anvil.y - y) / max(col.anvil.z, 1.0);
    if (down > 0.0 && down < 1.0) {
      anvil = cloud_ease(min(min(1.4 * col.anvil.x, 1.5 * (1.0 - down)), down * 10.0) / CLOUD_SIDE);
    }
  }
  if (col.inside <= 0.0 || y <= 0.0 || y >= col.top) { return anvil; }
  let girth = col.kind.dome.y * col.height;
  let out = 1.0 - col.inside;
  var rise = 0.0;
  if (y < girth) {
    let under = col.kind.dome.z * (girth - y) / max(girth, 1.0);
    rise = under * under;
  } else {
    rise = pow((y - girth) / max(col.height - girth, 1.0), col.kind.dome.x);
  }
  return max(cloud_base(col, y) * cloud_ease((1.0 - sqrt(out * out + rise)) / CLOUD_SIDE), anvil);
}

// How far up its own cloud `y` metres over the column's low stands (0 at
// its base, 1 at its core's top).
fn cloud_up(col: CloudColumn, y: f32) -> f32 {
  return y / max(col.height, 1.0);
}

// The share of the erosion the detail takes: more with Clouds.detail; at
// the default a quarter, the billows carrying the relief (with two fifths,
// a heap's surface read as fur).
fn cloud_detail_share() -> f32 {
  return 0.25 + 0.3 * clamp((frame.clouds[CLOUD_LOOK].w - 0.35) / 0.65, 0.0, 1.0);
}

// The erosion's depth for `col`: its kind's, deeper with Clouds.detail and
// as its heap dissolves.
fn cloud_erosion(col: CloudColumn) -> f32 {
  let detail = frame.clouds[CLOUD_LOOK].w;
  return min(col.kind.erode.y * (0.5 + 0.5 * min(detail / 0.35, 1.0)) + 0.35 * col.decay, 1.0);
}

// The billows' erosion of `col` at the field's point `at`, `up` of the way
// up its own cloud (cloud_up), read over `texel` metres but at most as
// blurred as the mip `most` (the march's, a few billows' width however far
// off, which TAA resolves; the shadow bake's, its step).
//
// The noise is read where the point is, the same at every height. (It was
// read moved along the wind by the cloud's own height, 0.08 of the scale
// from its base to its top however low it stood: a low cloud's noise was
// sheared three to ten times as steeply as a tall one's, its billows drawn
// out into brushed streaks, and a gap's edge in a deck read as a row of
// teeth. The wind leans the envelope, cloud_column; it does not shape the
// billows.)
fn cloud_coarse(col: CloudColumn, at: vec3<f32>, up: f32, texel: f32, most: f32) -> f32 {
  let scale = frame.clouds[CLOUD_FIELD].x;
  let n = cloud_billows(vec3<f32>(at.x, at.z, at.y) / scale * 4.0, vec3<f32>(0.0), col.pitch, texel / scale * 512.0, 0.0, most);
  // A deck's base is torn into wisps, as deep as its kind's is ragged; a
  // heap's is its billows, down to its foot.
  let wisps = min(1.25, 0.45 + 1.4 * col.kind.more.x) * clamp((n.a - 0.35) / 0.4, 0.0, 1.0);
  let rise = max(smoothstep(0.0, 0.32 * (0.5 + col.kind.more.x), up), 1.0 - cloud_decked(col.kind));
  let billows = mix(n.r, max(n.r, 1.0 - col.waves), col.kind.more.y);
  return cloud_erosion(col) * mix(wisps, billows, rise) * (1.0 - cloud_detail_share());
}

// Layer `layer`'s wave crests at the field's point `xz`: bands across its
// wind some hundreds of metres apart (0 in a trough, 1 on a crest), on a
// whole number of waves to the field's period (clouds.rs `Clouds::gpu`),
// bent by the shape noise.
fn cloud_waves(layer: u32, xz: vec2<f32>) -> f32 {
  let k = cloud_row(layer, 4u).xy;
  if (dot(k, k) < 0.5) { return 1.0; }
  let u = xz / cloud_period();
  let bend = textureSampleLevel(cloud_noise, cloud_sampler, vec3<f32>(u * 8.0, 0.61), 2.0).r;
  return 0.5 + 0.5 * cos(2.0 * PI * dot(u, k) + 4.0 * bend);
}

// The detail's two lattices of the field: each (a, b, v), a whole-number
// vector of the detail volume's tiles across one period of the field
// (cloud_column's point): a tiles along the volume's x and b along its y for a
// period along the world's x, (-b, a) for one along z, v up, so the volume
// lies turned by atan(b / a) about the vertical, sqrt(a² + b²) tiles to the
// period, and still wraps where the field does. 128.1 tiles turned 30° and
// 78.8 turned 75°: their billows 1.6 times apart in size (the golden
// ratio, which no low multiples of the two approach), turned 45° against
// each other (the furthest two square lattices lie apart), and as Gaussian
// integers (111 + 64i, 21 + 76i) of coprime norms (16417 and 6217, both
// prime), so the two together repeat only where the field does.
const CLOUD_DETAIL_FINE: vec3<f32> = vec3<f32>(111.0, 64.0, 128.0);
const CLOUD_DETAIL_WIDE: vec3<f32> = vec3<f32>(21.0, 76.0, 79.0);
// The wider lattice's share of the detail: its billows carry most of the
// relief and the finer ones roughen them.
const CLOUD_DETAIL_WIDE_SHARE: f32 = 0.62;

// The detail volume on the lattice `m` at `p` (the field's point over the
// scale: x, z, height), read over `texel` metres.
fn cloud_detail_on(m: vec3<f32>, p: vec3<f32>, texel: f32) -> vec4<f32> {
  let q = vec3<f32>(m.x * p.x - m.y * p.y, m.y * p.x + m.x * p.y, m.z * p.z) * 0.25;
  // A texel of the volume is the scale over 16 times the lattice's tiles
  // to the period (64 texels a tile, four scales a period).
  let mip = clamp(log2(max(texel / frame.clouds[CLOUD_FIELD].x * 16.0 * length(m.xy), 1.0)), 0.0, 1.75);
  return textureSampleLevel(cloud_detail, cloud_sampler, q, mip);
}

// The detail at `p` (as cloud_detail_on's): the volume on its two lattices,
// weighed and spread back to one read's variance about its middle (two
// unrelated reads' weighted mean varies by the root of the weights'
// squares: 0.73 of one).
//
// One read of the volume, a tile a thirty-second of the scale along the
// world's axes, drew the same four-by-four billows in every tile: over a
// deck seen from above, where the detail is the surface's relief out to
// the horizon, rows of equal bumps, a grid (turned as one lattice, the same
// grid turned). A volume that tiles can only repeat; two of them that
// share no period do not, and their billows are of two sizes.
fn cloud_detail_at(p: vec3<f32>, texel: f32) -> vec4<f32> {
  let wide = CLOUD_DETAIL_WIDE_SHARE;
  let fine = 1.0 - wide;
  let d = cloud_detail_on(CLOUD_DETAIL_WIDE, p, texel) * wide + cloud_detail_on(CLOUD_DETAIL_FINE, p, texel) * fine;
  return clamp(vec4<f32>(0.5) + (d - vec4<f32>(0.5)) / sqrt(wide * wide + fine * fine), vec4<f32>(0.0), vec4<f32>(1.0));
}

// Nubis density-height gradient: a cloud's base soft, thickening upward into
// dense domes: a deck's over its lower third, by how wispy its kind is, a
// heap's from a quarter over its lowest 300 m, so its base shows its relief
// and not one even skin.
fn cloud_height_density(col: CloudColumn, up: f32) -> f32 {
  let decked = cloud_decked(col.kind);
  let least = mix(0.25, 1.0 - 0.52 * (0.4 + col.kind.more.x), decked);
  return mix(least, 1.0, smoothstep(0.0, min(mix(300.0 / max(col.height, 1.0), 0.35, decked), 0.35), up));
}

// The cloud of layer `layer` at the field's point `at` in the column
// `col`, `y` metres over its low, of the dimensional profile `profile`
// there:
//   x: extinction per metre
//   y: depth under the surface (0 at skin, 1 in body)
//   z: clearance margin under coarse erosion when empty (for cloud_clear)
fn cloud_density_from(layer: u32, at: vec3<f32>, col: CloudColumn, y: f32, profile: f32, texel: f32, fine: bool) -> vec3<f32> {
  let scale = frame.clouds[CLOUD_FIELD].x;
  let up = cloud_up(col, y);
  let coarse = cloud_coarse(col, at, up, texel, CLOUD_COARSE_MIP);
  if (profile <= coarse) { return vec3<f32>(0.0, 0.0, coarse - profile); }
  // The detail's share, less on the kinds of wide billows (a tower's surface
  // is its bulges, which tens of metres of fur on it only blurred).
  let share = cloud_erosion(col) * cloud_detail_share() * min(col.kind.erode.w, 1.0);
  // How deep under its surface a cloud's density becomes whole: a soft,
  // translucent rim round every billow (a ramp of a seventh of the profile
  // drew cotton balls with hard edges), a little crisper at the
  // condensation base and fluffier on towering tops (Nubis² dimensional
  // profile).
  let edge = mix(0.05, 0.1, smoothstep(0.35, 1.0, up));
  var small = 0.5;
  let base = (profile - coarse) / max(1.0 - coarse, 1e-4);
  // Smooth distance fade for detail erosion (no hard pop or mip washout).
  let detail_fade = 1.0 - smoothstep(0.45, 1.6, texel * 128.0 / scale * col.kind.erode.w);
  if (fine && detail_fade > 0.01 && base < share + edge) {
    let dp = vec3<f32>(at.x, at.z, at.y) / scale;
    var d = vec4<f32>(0.0);
    if (col.pitch.share < 1.0) { d = cloud_detail_at(dp * col.pitch.first, texel); }
    if (col.pitch.share > 0.0) {
      let e = cloud_detail_at(dp * col.pitch.second, texel);
      d = select(cloud_two(d, e, col.pitch.share), e, col.pitch.share >= 1.0);
    }
    let web = clamp((d.b - 0.24) / 0.49, 0.0, 1.0);
    // Curl-warped billows (d.g) dominate wispy flanks & mid-heights; crisp
    // cauliflower billows (d.r) define upper domes; fine ridged streaks (d.a)
    // feather an anvil's edges and a dissolving heap; the soft web
    // mottles the base, shallowly (eroded as deep as its flanks, it read
    // from under the cloud as a sponge).
    let billow = mix(d.g, d.r, smoothstep(0.25, 0.85, up));
    let streaks = 0.5 * col.decay + 0.7 * col.anvil.x * (1.0 - smoothstep(0.0, 0.3, col.inside));
    let top_wisps = mix(billow, d.a, min(streaks, 0.75));
    let raw_small = mix(mix(0.5, web, 0.45), top_wisps, smoothstep(0.0, 0.32, up));
    small = mix(0.5, raw_small, detail_fade);
  }
  let deep = cloud_detail_erode(base, share * small);
  let density = smoothstep(0.0, edge, deep) * cloud_row(layer, 0u).y * col.kind.erode.z * cloud_thin(col) * cloud_height_density(col, up);
  return vec3<f32>(density, deep, 0.0);
}

// The coarse-eroded cloud `base` (0 at its skin, 1 in its body) eroded by the detail `t`, Schneider's remap of the base
// by the high-frequency noise ("The Real-Time Volumetric Cloudscapes of Horizon Zero Dawn", SIGGRAPH 2015; Nubis
// Evolved, 2022): the detail takes up to `t` at the skin and nothing in the body, so its billows roughen the
// surface and never cut through it. (Taking `t` everywhere, as it did, the detail's billows punched holes of one
// size through every thin part of a cloud's body: its towers drew as a sponge.)
fn cloud_detail_erode(base: f32, t: f32) -> f32 {
  let e = t * (1.0 - clamp(base, 0.0, 1.0));
  return clamp((base - e) / max(1.0 - e, 1e-4), 0.0, 1.0);
}

const CLOUD_SLOPE: f32 = 60.0;

// The most the march blurs the billows' erosion (cloud_coarse).
const CLOUD_COARSE_MIP: f32 = 2.5;

// How far the march may step from a point `under` short of a cloud's
// coarse surface (of the profile) with no cloud missed: by the finer of the
// billows read there, the steeper.
fn cloud_clear(col: CloudColumn, under: f32) -> f32 {
  let pitch = max(select(0.0, col.pitch.first, col.pitch.share < 1.0), select(0.0, col.pitch.second, col.pitch.share > 0.0));
  return under * frame.clouds[CLOUD_FIELD].x / (CLOUD_SLOPE * pitch * max(cloud_erosion(col) * (1.0 - cloud_detail_share()), 1e-3));
}

// The cloud of layer `layer` at the field's point `at`, read over `texel`
// metres, with the detail where `fine`: the light's samples (clouds_light.wgsl
// cloud_key_depth). x its extinction; y its envelope's, the cloud without
// its billows (its core, where the noise leaves the cloud whole in most
// places), which the light scattered many times
// crosses: diffusing through a cloud, that light does not keep the shadow
// of every billow it passed (shaded by the billows themselves, a heap's
// flank turned from the sun drew each one's shadow as a streak down it).
fn cloud_density_in(layer: u32, at: vec3<f32>, texel: f32, fine: bool) -> vec2<f32> {
  let col = cloud_column(layer, at, false);
  let y = at.y - col.low;
  let profile = cloud_profile(col, y);
  if (profile <= 0.0) { return vec2<f32>(0.0); }
  let mean = 0.75 * cloud_erosion(col) * (1.0 - cloud_detail_share());
  let body = cloud_row(layer, 0u).y * col.kind.erode.z * cloud_thin(col) * cloud_height_density(col, cloud_up(col, y));
  let envelope = body * smoothstep(0.0, 0.3, (profile - mean) / max(1.0 - mean, 1e-3));
  return vec2<f32>(cloud_density_from(layer, at, col, y, profile, texel, fine).x, envelope);
}

// The shadow bake's cloud at `at` read over `texel` metres, the bake's step
// (cloud_shadow_bake.wgsl: finer, the billows it stepped through and over
// drew bands along the key across a tower's lit face): x how far past
// the coarse surface it stands (of the edge's width; negative outside), y
// the same of the envelope without its billows, z its density (of the
// layer's) where whole.
fn cloud_edge_in(layer: u32, at: vec3<f32>, texel: f32) -> vec3<f32> {
  return cloud_edge_of(layer, cloud_column(layer, at, false), at, texel);
}

// cloud_edge_in of the column `col` read at `at`.
fn cloud_edge_of(layer: u32, col: CloudColumn, at: vec3<f32>, texel: f32) -> vec3<f32> {
  let y = at.y - col.low;
  let profile = cloud_profile(col, y);
  let up = cloud_up(col, y);
  let erosion = cloud_erosion(col);
  let fine = 0.5 * erosion * cloud_detail_share();
  let coarse = vec2<f32>(cloud_coarse(col, at, up, texel, 5.0), 0.5 * erosion * (1.0 - cloud_detail_share()));
  let base = (profile - coarse) / max(1.0 - coarse, vec2<f32>(1e-3));
  // As cloud_density_from with the detail at its mean; below the skin (base < 0) the distance out.
  let e = fine * (1.0 - clamp(base, vec2<f32>(0.0), vec2<f32>(1.0)));
  let deep = (base - e) / max(1.0 - e, vec2<f32>(1e-3));
  return vec3<f32>(deep / CLOUD_EDGE, col.kind.erode.z * cloud_thin(col) * cloud_height_density(col, up));
}
