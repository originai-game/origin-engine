// Mip generation: alpha-weighted 2x2 downsample over the previous mip level
// so transparent (0,0,0,0) texels never bleed dark fringes into sprite/icon/UI
// edges across mip levels. sRGB textures decode on load and encode on store.
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

struct MipOut {
  @builtin(position) pos: vec4<f32>,
  @location(0) uv: vec2<f32>,
  @location(1) @interpolate(flat, either) independent: u32,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> MipOut {
  // The second triangle filters independent data channels, not opacity.
  let pos = fullscreen_clip(i % 3u);
  return MipOut(pos, pos.xy * vec2<f32>(0.5, -0.5) + 0.5, i / 3u);
}

@fragment
fn fs(in: MipOut) -> @location(0) vec4<f32> {
  let filtered = textureSample(source, source_sampler, in.uv);
  if (in.independent != 0u) { return filtered; }
  let dims = vec2<i32>(textureDimensions(source, 0));
  let max_coord = max(dims - vec2<i32>(1), vec2<i32>(0));
  let base = vec2<i32>(floor(in.pos.xy)) * 2;
  let c00 = textureLoad(source, clamp(base + vec2<i32>(0, 0), vec2<i32>(0), max_coord), 0);
  let c10 = textureLoad(source, clamp(base + vec2<i32>(1, 0), vec2<i32>(0), max_coord), 0);
  let c01 = textureLoad(source, clamp(base + vec2<i32>(0, 1), vec2<i32>(0), max_coord), 0);
  let c11 = textureLoad(source, clamp(base + vec2<i32>(1, 1), vec2<i32>(0), max_coord), 0);
  let a_sum = c00.a + c10.a + c01.a + c11.a;
  let rgb_pre = c00.rgb * c00.a + c10.rgb * c10.a + c01.rgb * c01.a + c11.rgb * c11.a;
  let rgb_avg = 0.25 * (c00.rgb + c10.rgb + c01.rgb + c11.rgb);
  let rgb = select(rgb_avg, rgb_pre / max(a_sum, 1e-5), a_sum > 1e-5);
  return vec4<f32>(rgb, 0.25 * a_sum);
}
