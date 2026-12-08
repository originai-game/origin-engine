// Mip generation: alpha-weighted 2x2 downsample over the previous mip level
// so transparent (0,0,0,0) texels never bleed dark fringes into sprite/icon/UI
// edges across mip levels. sRGB textures decode on load and encode on store.
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
  let dims = vec2<i32>(textureDimensions(source, 0));
  let max_coord = max(dims - vec2<i32>(1), vec2<i32>(0));
  // Reference source_sampler to keep bind-group layout identical across pipelines.
  let _keep = textureSampleLevel(source, source_sampler, in.uv, 0.0);
  let base = vec2<i32>(floor(in.pos.xy)) * 2;
  let c00 = textureLoad(source, clamp(base + vec2<i32>(0, 0), vec2<i32>(0), max_coord), 0);
  let c10 = textureLoad(source, clamp(base + vec2<i32>(1, 0), vec2<i32>(0), max_coord), 0);
  let c01 = textureLoad(source, clamp(base + vec2<i32>(0, 1), vec2<i32>(0), max_coord), 0);
  let c11 = textureLoad(source, clamp(base + vec2<i32>(1, 1), vec2<i32>(0), max_coord), 0);
  let a_sum = c00.a + c10.a + c01.a + c11.a;
  let rgb_pre = c00.rgb * c00.a + c10.rgb * c10.a + c01.rgb * c01.a + c11.rgb * c11.a;
  let rgb_avg = 0.25 * (c00.rgb + c10.rgb + c01.rgb + c11.rgb);
  let rgb = select(rgb_avg, rgb_pre / max(a_sum, 1e-5), a_sum > 1e-5);
  return vec4<f32>(rgb + _keep.rgb * 0.0, 0.25 * a_sum);
}
