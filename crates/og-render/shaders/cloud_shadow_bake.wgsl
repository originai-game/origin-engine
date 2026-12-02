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
//       - light_out's layer, the clouds' own shadow on themselves, a Beer
//         shadow map (Hillaire, "Physically Based and Scalable
//         Atmospheres in Unreal Engine", SIGGRAPH 2020;
//         third_party/nubis-clouds.md): the cloud along the ray as its
//         moments over the layer's height, r its optical depth, g and b
//         that depth's first and second moments about the layer's middle;
//         a the optical depth of the cloud's envelope, the cloud without
//         its billows, which the light scattered many times crosses
//         (sky.wgsl `cloud_sunlit`);
//   - the column straight up through the layer, as the same moments, into
//     light_out's layer two on: its sky, how much cloud stands over a point
//     of it and under it, which the sky's light and the ground's cross to
//     reach it (sky.wgsl `cloud_skylit`): a thick core's base is dark, a
//     thin cloud's and a gap's edge light.
// The march reads them between texels and makes of them one slab of even
// density, the one with the ray's density's mean height and spread
// (sky.wgsl `cloud_slab`): moments blend as the cloud does, so the shadow
// of a cloud's edge is half the cloud's, and a wisp above a cloud does not
// start its shadow there.
// The high layer's sheet has no depth to march: its shadow_out is the beam
// through its optical depth along the slanted ray.
// Baked again only when the sun or the clouds' life move a step, never
// every frame. After frame.wgsl and clouds_shape.wgsl.

struct CloudShadowBake {
  // x, z: the ray's run per metre it rises; y: the clouds' life phase; w:
  // the steps. Each is rounded (shadow.rs `Bake::of`): the maps are baked
  // again when one moves a step, never every frame.
  ray: vec4<f32>,
};
@group(1) @binding(0) var<uniform> bake: CloudShadowBake;
@group(1) @binding(3) var shadow_out: texture_storage_2d_array<r32float, write>;
@group(1) @binding(4) var light_out: texture_storage_2d_array<rgba16float, write>;

const CLOUD_SHADOW_STEPS: u32 = 64u;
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

// The moments of layer `layer`'s cloud along the ray from its base at the
// field's point `base` rising `run` metres a metre, in `steps`: its depth,
// that depth's first and second moments about the layer's middle (of its
// height) and its envelope's depth.
//
// A step's cloud is the mean over it of the density, rising evenly over
// the cloud's edge, of the edge's depth taken to run evenly between the
// step's two ends: the depth of a cloud whose surface lies between two
// samples follows where it lies. Summed from samples of the density, a
// cloud's depth went up a whole step's at a time as its surface passed
// each sample's height, and its light showed the steps as contour lines
// across its base.
fn cloud_moments(layer: u32, base: vec2<f32>, run: vec2<f32>, steps: u32, texel: f32) -> vec4<f32> {
  let l0 = cloud_row(layer, 0u);
  let height = max(cloud_row(layer, 3u).x - l0.z, 1.0);
  let ds = height / f32(steps) * sqrt(1.0 + dot(run, run));
  let density = l0.y;
  var m = vec4<f32>(0.0);
  var below = cloud_edge_in(layer, vec3<f32>(base.x, l0.z, base.y), texel);
  for (var i = 0u; i < steps; i++) {
    let hf = (f32(i) + 0.5) / f32(steps);
    let rise = (f32(i) + 1.0) / f32(steps) * height;
    let at = vec3<f32>(base.x + run.x * rise, l0.z + rise, base.y + run.y * rise);
    let above = cloud_edge_in(layer, at, texel);
    let thin = 0.5 * (below.z + above.z);
    let d = density * thin * edge_cover(below.x, above.x) * ds;
    m.a += density * thin * edge_cover(below.y, above.y) * ds;
    below = above;
    m.r += d;
    m.g += d * (hf - 0.5);
    m.b += d * (hf - 0.5) * (hf - 0.5);
  }
  return m;
}

// Moments held to what a half float keeps.
fn cloud_kept(m: vec4<f32>) -> vec4<f32> {
  let kept = min(1.0, 2000.0 / max(m.r, 1e-6));
  return vec4<f32>(m.rgb * kept, min(m.a, 2000.0));
}

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let side = textureDimensions(shadow_out);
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
    return;
  }
  let sun = cloud_moments(layer, base, run, min(u32(bake.ray.w), CLOUD_SHADOW_STEPS), texel);
  let sky = cloud_moments(layer, base, vec2<f32>(0.0), CLOUD_SKY_STEPS, texel);
  textureStore(shadow_out, at, layer, vec4<f32>(exp(-sun.r), 0.0, 0.0, 1.0));
  textureStore(light_out, at, layer, cloud_kept(sun));
  textureStore(light_out, at, layer + 2u, cloud_kept(sky));
}
