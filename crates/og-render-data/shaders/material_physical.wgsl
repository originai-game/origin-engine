// The physical lit pipelines' material group (group 1), after
// material.wgsl in place of material_maps.wgsl: the base colour, normal,
// emissive and gradient textures as there, every other map packed into
// the layers of one array texture by physical.rs, the near detail's pack
// and the physical factors. Six textures, so the skinned physical pipeline
// stays within the sixteen a stage has under the downlevel limits (frame 5,
// material 6, effects 3, skin 1).

// `PhysicalUniform` in physical.rs.
struct PhysicalFactors {
  coat: vec4<f32>,          // xy: clearcoat normal scale, z: 1 with a clearcoat normal map, w: 1 with an anisotropy map
  sheen: vec4<f32>,         // rgb: sheen colour x sheen, w: sheen roughness
  transmission: vec4<f32>,  // x: transmission, y: thickness, z: ior, w: attenuation distance (0: none)
  attenuation: vec4<f32>,   // rgb: attenuation colour, w: chromatic dispersion (0: none)
  iridescence: vec4<f32>,   // x: iridescence, y: the film's ior, zw: its thickness range (nm)
  anisotropy: vec4<f32>,    // x: strength, yz: direction (cos and sin of the rotation), w: how much of the surface is hair
  layers: vec4<f32>,        // pack layers (-1: none): metalness/roughness/ao/dissolve, clearcoat/clearcoat roughness/transmission/thickness, sheen colour/roughness, coat normal/iridescence
  layers2: vec4<f32>,       // x: pack layer of anisotropy/film thickness, y: the iris's radius (uv; 0: no eye), z: its depth under the cornea (of its radius)
  subsurface: vec4<f32>,    // rgb: the scatter distance per channel (m), w: how much of the diffuse light scatters (0: none)
  specular: vec4<f32>,      // rgb: dielectric specular colour, w: dielectric specular intensity
  // The channels of the source that metalness, roughness and ao are, where
  // the pack is that one source itself; w: 1 then (4: none, white).
  direct: vec4<u32>,
};

@group(1) @binding(1) var base_color_tex: texture_2d<f32>;
@group(1) @binding(2) var normal_tex: texture_2d<f32>;
@group(1) @binding(3) var emissive_tex: texture_2d<f32>;
@group(1) @binding(4) var material_sampler: sampler;
@group(1) @binding(5) var gradient_tex: texture_2d<f32>;
@group(1) @binding(6) var material_pack: texture_2d_array<f32>;
@group(1) @binding(7) var<uniform> physical: PhysicalFactors;
@group(1) @binding(9) var relief_tex: texture_2d<f32>;

// The near detail's pack (material_relief.wgsl).
fn relief_texel(at: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>) -> vec4<f32> {
  return textureSampleGrad(relief_tex, material_sampler, at, dx, dy);
}

fn relief_level(at: vec2<f32>, level: f32) -> vec4<f32> {
  return textureSampleLevel(relief_tex, material_sampler, at, level);
}

fn relief_size() -> vec2<f32> { return vec2<f32>(textureDimensions(relief_tex)); }

// A standard layer's texel, its channels in their order where the pack is
// its source.
fn pack_ordered(texel: vec4<f32>) -> vec4<f32> {
  if (physical.direct.w == 0u) { return texel; }
  var channels = array<f32, 5>(texel.r, texel.g, texel.b, texel.a, 1.0);
  return vec4<f32>(channels[physical.direct.x], channels[physical.direct.y], channels[physical.direct.z], 1.0);
}

fn pack_texel(uv: vec2<f32>, layer: f32, gx: vec2<f32>, gy: vec2<f32>, standard: bool) -> vec4<f32> {
  let texel = textureSampleGrad(material_pack, material_sampler, uv, i32(layer), gx, gy);
  if (!standard) { return texel; }
  return pack_ordered(texel);
}

// The whole of a standard layer in one texel, its coarsest level.
fn pack_mean(layer: f32) -> vec4<f32> {
  return pack_ordered(textureSampleLevel(material_pack, material_sampler, vec2<f32>(0.5), i32(max(layer, 0.0)), 16.0));
}

// One layer of the pack at `uv`, white where the material has none. Explicit
// gradients let unused layers skip the texture fetch while remaining in
// uniform control flow for derivatives; scaled by the frame's
// texture_grad_scale, as material_stochastic.wgsl's reads.
fn pack_sample(layer: f32, uv: vec2<f32>, dx: vec2<f32>, dy: vec2<f32>, standard: bool) -> vec4<f32> {
  if (layer < 0.0) { return vec4<f32>(1.0); }
  let gx = dx * texture_grad_scale();
  let gy = dy * texture_grad_scale();
  let texel = pack_texel(uv, layer, gx, gy, standard);
  let amount = stochastic_amount(textureDimensions(material_pack), gx, gy);
  if (amount <= 0.0) { return texel; }
  let grid = stochastic_grid(uv);
  let a = pack_texel(uv + grid.a, layer, gx, gy, standard);
  let b = pack_texel(uv + grid.b, layer, gx, gy, standard);
  let c = pack_texel(uv + grid.c, layer, gx, gy, standard);
  var blended = a * grid.weights.x + b * grid.weights.y + c * grid.weights.z;
  if (standard) {
    blended.r = stochastic_channel(a.r, b.r, c.r, grid.weights, 1u, 2u);
    blended.g = stochastic_channel(a.g, b.g, c.g, grid.weights, 2u, 1u);
    blended.b = stochastic_channel(a.b, b.b, c.b, grid.weights, 5u, 0u);
    blended.a = texel.a; // the independent dissolve mask is not randomized
  }
  return mix(texel, blended, amount);
}

// The dissolve noise: the map's red channel (the first layer's alpha), or
// value noise over the object-space position.
fn dissolve_noise(uv: vec2<f32>, local_pos: vec3<f32>) -> f32 {
  if (material.dissolve.w < 0.0) {
    return textureSampleLevel(material_pack, material_sampler, uv * -material.dissolve.w, i32(max(physical.layers.x, 0.0)), 0.0).a;
  }
  let p = local_pos * material.dissolve.w;
  return 0.6 * value_noise3(p, 17u) + 0.4 * value_noise3(p * 2.7 + vec3<f32>(5.2, 1.3, 7.7), 91u);
}
