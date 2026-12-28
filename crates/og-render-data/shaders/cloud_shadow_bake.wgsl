// The clouds' shadows and their sky (clouds/shadow.rs), over one period of
// the cloud field (four tiles of the scale, which every field the shape
// reads repeats in), so every map tiles over the world and the wind only
// shifts where it is read. One invocation a texel of a layer (z: 0 the
// low, 1 the middle, 2 the high). A texel is a point of the layer's own
// field, in its x and z (clouds_shape.wgsl). For a volumetric layer:
//   - a ray to the sun from where it leaves the layer's base, marched to
//     the layer's top through the cloud the sky draws (cloud_edge_in)
//     without its detail, which a texel (70 m at the default scale) is
//     wider than, into
//       - shadow_out, how much of the sun's beam the layer lets through to
//         what is under it: the world (lighting.wgsl `cloud_shadow`) and
//         the layers under it (sky.wgsl);
//       - two of light_out's layers, the clouds' own shadow on themselves,
//         a Beer shadow map (Hillaire, "Physically Based and Scalable
//         Atmospheres in Unreal Engine", SIGGRAPH 2020): the optical depth of the cloud
//         along the ray from each eighth of the layer's height up to its
//         top, from its base to three quarters up (`CloudBeer`), and the
//         depth of the cloud's envelope from its base, the cloud without
//         its billows, which the light scattered many times crosses
//         (sky.wgsl `cloud_sunlit`);
//   - the bounds' first level (clouds/bounds.rs, cloud_bounds.wgsl): the
//     lowest base and highest top of the cloud's envelope in the column
//     straight up, read at each step of it and between;
//   - the column straight up through the layer, as moments of its depth
//     (the depth, its first and second moments about the layer's middle,
//     the envelope's depth), into light_out's layers two and three: its
//     sky, how much cloud stands over a point of it and under it, which the
//     sky's light and the ground's cross to reach it (sky.wgsl
//     `cloud_skylit`): a thick core's base is dark, a thin cloud's and a
//     gap's edge light. The march reads them between texels and makes of
//     them one slab of even density, the one with the column's density's
//     mean height and spread (sky.wgsl `cloud_slab`).
// The march reads the Beer map between its texels and its heights: the
// depth past a point is the depth at the eighths round it, mixed. (As
// moments made into one slab, a ray that crossed a tower and then an anvil
// or a second tower over it took the slab's even depth between them, so a
// tower's sunlit face lay in a shadow it was over, banded across where the
// rays from it met the next cloud or missed it.)
// The high layer's sheet has no depth to march: its shadow_out is the beam
// through its optical depth along the slanted ray.
// Baked again only when the sun or the clouds' life move a step, never
// every frame, and then a band of rows a frame (shadow.rs BAKE_BANDS). After frame.wgsl and clouds_shape.wgsl.

struct CloudShadowBake {
  // x, z: the ray's run per metre it rises; y: the clouds' life phase; w:
  // the steps (a whole number of eighths). Each is rounded (shadow.rs `Bake::of`): the maps are baked
  // again when one moves a step, never every frame.
  ray: vec4<f32>,
  // x: the first of the rows this dispatch bakes (shadow.rs: a bake after
  // the first is spread over frames in bands of rows).
  rows: vec4<f32>,
};
@group(1) @binding(0) var<uniform> bake: CloudShadowBake;
@group(1) @binding(3) var shadow_out: texture_storage_2d_array<r32float, write>;
@group(1) @binding(4) var light_out: texture_storage_2d_array<rgba16float, write>;
@group(1) @binding(5) var bounds_out: texture_storage_2d_array<rgba16float, write>;

const CLOUD_SHADOW_STEPS: u32 = 128u;
// The steps of the column straight up.
const CLOUD_SKY_STEPS: u32 = 24u;

// The clouds' life phase the maps are baked at.
fn cloud_clock() -> f32 {
  return bake.ray.y;
}

// The integral up to `x` of the density over the cloud's edge, as a share
// of the body's: nothing outside the cloud, rising evenly over the edge
// (0 to 1), whole past it.
fn edge_area(x: f32) -> f32 {
  let t = clamp(x, 0.0, 1.0);
  return 0.5 * t * t + max(x - 1.0, 0.0);
}

// The mean over a step of the density, as a share of the body's, of a
// cloud `below` past its surface at the step's start and `above` at its
// end (cloud_edge_in), taken to run evenly between.
fn edge_cover(below: f32, above: f32) -> f32 {
  if (abs(above - below) > 1e-4) { return (edge_area(above) - edge_area(below)) / (above - below); }
  return clamp(below, 0.0, 1.0);
}

// The cloud of layer `layer` over a step of the ray from `below` to
// `above` (cloud_edge_in at its two ends), `ds` metres long: its optical
// depth and its envelope's.
//
// A step's cloud is the mean over it of the density, rising evenly over
// the cloud's edge, of the edge's depth taken to run evenly between the
// step's two ends: the depth of a cloud whose surface lies between two
// samples follows where it lies. Summed from samples of the density, a
// cloud's depth went up a whole step's at a time as its surface passed
// each sample's height, and its light showed the steps as contour lines
// across its base.
fn cloud_step(layer: u32, below: vec3<f32>, above: vec3<f32>, ds: f32) -> vec2<f32> {
  let thin = 0.5 * (below.z + above.z) * cloud_row(layer, 0u).y * ds;
  return vec2<f32>(edge_cover(below.x, above.x), edge_cover(below.y, above.y)) * thin;
}

// Layer `layer`'s cloud straight up from its base at the field's point
// `base`, in `steps`: the moments of its depth (its depth, that depth's
// first and second moments about the layer's middle, of its height, and
// its envelope's depth), and the heights its envelope stands between
// (cloud_column_span), read at each step and between.
struct CloudUp {
  moments: vec4<f32>,
  span: vec2<f32>,
};

fn cloud_up_column(layer: u32, base: vec2<f32>, steps: u32, texel: f32) -> CloudUp {
  let l0 = cloud_row(layer, 0u);
  let height = max(cloud_row(layer, 3u).x - l0.z, 1.0);
  let ds = height / f32(steps);
  let read = max(texel, ds);
  var m = vec4<f32>(0.0);
  let at0 = vec3<f32>(base.x, l0.z, base.y);
  let col0 = cloud_column(layer, at0, false);
  var span = cloud_column_span(col0);
  var below = cloud_edge_of(layer, col0, at0, read);
  for (var i = 0u; i < steps; i++) {
    let hf = (f32(i) + 0.5) / f32(steps);
    let between = cloud_column_span(cloud_column(layer, vec3<f32>(base.x, l0.z + hf * height, base.y), false));
    let at = vec3<f32>(base.x, l0.z + (f32(i) + 1.0) * ds, base.y);
    let col = cloud_column(layer, at, false);
    let here = cloud_column_span(col);
    span = vec2<f32>(min(span.x, min(between.x, here.x)), max(span.y, max(between.y, here.y)));
    let above = cloud_edge_of(layer, col, at, read);
    let d = cloud_step(layer, below, above, ds);
    below = above;
    m += vec4<f32>(d.x, d.x * (hf - 0.5), d.x * (hf - 0.5) * (hf - 0.5), d.y);
  }
  return CloudUp(m, span);
}

// The bounds' margin under and over a column's envelope (m): the clouds' life
// between two bakes, a half float's rounding, and over it how far a building
// storm's towers climb meanwhile.
const CLOUD_BOUNDS_UNDER: f32 = 60.0;
const CLOUD_BOUNDS_OVER: f32 = 160.0;

// A column's span as the bounds hold it (cloud_bounds.wgsl): widened by the
// margin; none, lo over hi.
fn cloud_bounds_of(span: vec2<f32>) -> vec4<f32> {
  if (span.x > span.y) { return vec4<f32>(60000.0, -60000.0, 0.0, 0.0); }
  return vec4<f32>(span.x - CLOUD_BOUNDS_UNDER, span.y + CLOUD_BOUNDS_OVER, 0.0, 0.0);
}

// The Beer map of layer `layer` along the ray from its base at the field's
// point `base` rising `run` metres a metre, in `steps` (a whole number of
// eighths): the optical depth from each of the first seven eighths of the
// layer's height up to its top (a: 0 to 3, b's rgb: 4 to 6), and the
// envelope's depth from its base (b's a).
struct CloudBeer {
  a: vec4<f32>,
  b: vec4<f32>,
};

fn cloud_beer(layer: u32, base: vec2<f32>, run: vec2<f32>, steps: u32, texel: f32) -> CloudBeer {
  let l0 = cloud_row(layer, 0u);
  let height = max(cloud_row(layer, 3u).x - l0.z, 1.0);
  let ds = height / f32(steps) * sqrt(1.0 + dot(run, run));
  let eighth = steps / 8u;
  let read = max(texel, ds);
  // The depth from the base up to each eighth, then the whole.
  var up: array<f32, 8>;
  var depth = vec2<f32>(0.0);
  var below = cloud_edge_in(layer, vec3<f32>(base.x, l0.z, base.y), read);
  for (var i = 0u; i < steps; i++) {
    if (i % eighth == 0u) { up[i / eighth] = depth.x; }
    let rise = (f32(i) + 1.0) / f32(steps) * height;
    let above = cloud_edge_in(layer, vec3<f32>(base.x + run.x * rise, l0.z + rise, base.y + run.y * rise), read);
    depth += cloud_step(layer, below, above, ds);
    below = above;
  }
  let to_top = vec4<f32>(depth.x) - vec4<f32>(up[0], up[1], up[2], up[3]);
  let to_top_b = vec3<f32>(depth.x) - vec3<f32>(up[4], up[5], up[6]);
  return CloudBeer(min(to_top, vec4<f32>(CLOUD_KEPT)), vec4<f32>(min(to_top_b, vec3<f32>(CLOUD_KEPT)), min(depth.y, CLOUD_KEPT)));
}

// The most optical depth the maps hold (a half float holds more; the sun
// through it is nothing).
const CLOUD_KEPT: f32 = 2000.0;

// Moments held to what a half float keeps.
fn cloud_kept(m: vec4<f32>) -> vec4<f32> {
  let kept = min(1.0, CLOUD_KEPT / max(m.r, 1e-6));
  return vec4<f32>(m.rgb * kept, min(m.a, CLOUD_KEPT));
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) dispatched: vec3<u32>) {
  let side = textureDimensions(shadow_out);
  let id = dispatched + vec3<u32>(0u, u32(bake.rows.x), 0u);
  if (any(id.xy >= side)) { return; }
  let layer = id.z;
  let texel = cloud_period() / f32(side.x);
  let base = (vec2<f32>(id.xy) + 0.5) * texel;
  let at = vec2<i32>(id.xy);
  let run = bake.ray.xz;
  if (layer == 2u) {
    // The sheet's beam: its depth along the slanted ray.
    let depth = cirrus_at(base, false) * sqrt(1.0 + dot(run, run));
    textureStore(shadow_out, at, 2, vec4<f32>(exp(-depth), 0.0, 0.0, 1.0));
    return;
  }
  if (!cloud_layer_on(layer)) {
    textureStore(shadow_out, at, layer, vec4<f32>(1.0, 0.0, 0.0, 1.0));
    textureStore(light_out, at, layer, vec4<f32>(0.0));
    textureStore(light_out, at, layer + 2u, vec4<f32>(0.0));
    textureStore(light_out, at, layer + 4u, vec4<f32>(0.0));
    textureStore(bounds_out, at, layer, cloud_bounds_of(vec2<f32>(1.0, 0.0)));
    return;
  }
  let sun = cloud_beer(layer, base, run, min(u32(bake.ray.w), CLOUD_SHADOW_STEPS), texel);
  let up = cloud_up_column(layer, base, CLOUD_SKY_STEPS, texel);
  textureStore(shadow_out, at, layer, vec4<f32>(exp(-sun.a.r), 0.0, 0.0, 1.0));
  textureStore(light_out, at, layer, sun.a);
  textureStore(light_out, at, layer + 4u, sun.b);
  textureStore(light_out, at, layer + 2u, cloud_kept(up.moments));
  textureStore(bounds_out, at, layer, cloud_bounds_of(up.span));
}
