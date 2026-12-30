// One octave of the noise a medium's `fbm3` (shapes.wgsl) sums, read from the fog patches' (volumetric.rs `air_noise`,
// 8 cells a side) as far about 0 as `grad_noise3`: each seed reads it from another place.
@group(3) @binding(9) var fx_swell: texture_3d<f32>;
fn swell3(p: vec3<f32>, seed: u32) -> f32 {
  let at = p / 8.0 + f32(seed & 63u) * vec3<f32>(0.3819, 0.7549, 0.5698);
  return 1.084 * textureSampleLevel(fx_swell, effect_sampler, at, 0.0).r;
}
