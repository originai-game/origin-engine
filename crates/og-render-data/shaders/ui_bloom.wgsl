// Dual-filter Kawase / Jimenez HDR UI emissive bloom (og-ui-paint/src/bloom.rs),
// appended after color.wgsl and fullscreen.wgsl. Operates in linear Rgba16Float
// so neon UI borders, magic bars, crit text, and particles bloom smoothly
// without 8-bit banding, then soft-knee composites additively onto the UI target.

struct BloomParams {
  // xy: inverse source texel size (1/w, 1/h), z: filter radius, w: unused.
  inv_size: vec4<f32>,
};

@group(0) @binding(0) var src_tex: texture_2d<f32>;
@group(0) @binding(1) var src_sampler: sampler;
@group(0) @binding(2) var<uniform> params: BloomParams;

struct BloomOut {
  @builtin(position) position: vec4<f32>,
  @location(0) uv: vec2<f32>,
};

@vertex
fn vs_bloom(@builtin(vertex_index) vi: u32) -> BloomOut {
  let clip = fullscreen_clip(vi);
  var out: BloomOut;
  out.position = clip;
  out.uv = vec2<f32>(clip.x * 0.5 + 0.5, 0.5 - clip.y * 0.5);
  return out;
}

// 13-tap Jimenez downsample: firefly-free over crisp 1px UI lines and glyphs.
@fragment
fn fs_bloom_down(in: BloomOut) -> @location(0) vec4<f32> {
  let t = params.inv_size.xy;
  let uv = in.uv;
  let a = textureSample(src_tex, src_sampler, uv + t * vec2<f32>(-2.0, -2.0)).rgb;
  let b = textureSample(src_tex, src_sampler, uv + t * vec2<f32>( 0.0, -2.0)).rgb;
  let c = textureSample(src_tex, src_sampler, uv + t * vec2<f32>( 2.0, -2.0)).rgb;
  let d = textureSample(src_tex, src_sampler, uv + t * vec2<f32>(-2.0,  0.0)).rgb;
  let e = textureSample(src_tex, src_sampler, uv).rgb;
  let f = textureSample(src_tex, src_sampler, uv + t * vec2<f32>( 2.0,  0.0)).rgb;
  let g = textureSample(src_tex, src_sampler, uv + t * vec2<f32>(-2.0,  2.0)).rgb;
  let h = textureSample(src_tex, src_sampler, uv + t * vec2<f32>( 0.0,  2.0)).rgb;
  let i = textureSample(src_tex, src_sampler, uv + t * vec2<f32>( 2.0,  2.0)).rgb;
  let j = textureSample(src_tex, src_sampler, uv + t * vec2<f32>(-1.0, -1.0)).rgb;
  let k = textureSample(src_tex, src_sampler, uv + t * vec2<f32>( 1.0, -1.0)).rgb;
  let l = textureSample(src_tex, src_sampler, uv + t * vec2<f32>(-1.0,  1.0)).rgb;
  let m = textureSample(src_tex, src_sampler, uv + t * vec2<f32>( 1.0,  1.0)).rgb;

  var sum = e * 0.125;
  sum += (a + c + g + i) * 0.03125;
  sum += (b + d + f + h) * 0.0625;
  sum += (j + k + l + m) * 0.125;
  return vec4<f32>(max(sum, vec3<f32>(0.0)), 1.0);
}

// 9-tap tent upsample accumulated additively onto the mip level above.
@fragment
fn fs_bloom_up(in: BloomOut) -> @location(0) vec4<f32> {
  let t = params.inv_size.xy * params.inv_size.z;
  let uv = in.uv;
  var sum = textureSample(src_tex, src_sampler, uv).rgb * 4.0;
  sum += textureSample(src_tex, src_sampler, uv + vec2<f32>(-t.x, 0.0)).rgb * 2.0;
  sum += textureSample(src_tex, src_sampler, uv + vec2<f32>( t.x, 0.0)).rgb * 2.0;
  sum += textureSample(src_tex, src_sampler, uv + vec2<f32>(0.0, -t.y)).rgb * 2.0;
  sum += textureSample(src_tex, src_sampler, uv + vec2<f32>(0.0,  t.y)).rgb * 2.0;
  sum += textureSample(src_tex, src_sampler, uv + vec2<f32>(-t.x, -t.y)).rgb;
  sum += textureSample(src_tex, src_sampler, uv + vec2<f32>( t.x, -t.y)).rgb;
  sum += textureSample(src_tex, src_sampler, uv + vec2<f32>(-t.x,  t.y)).rgb;
  sum += textureSample(src_tex, src_sampler, uv + vec2<f32>( t.x,  t.y)).rgb;
  return vec4<f32>(sum * (1.0 / 16.0), 1.0);
}

// Soft-knee HDR shoulder + dithered sRGB encode for additive composite onto the UI target.
// Applies mild low-tail attenuation to compensate for additive sRGB target inflation
// and triangular IGN dithering to eliminate concentric 8-bit glow banding.
@fragment
fn fs_bloom_composite(in: BloomOut) -> @location(0) vec4<f32> {
  let c = max(textureSample(src_tex, src_sampler, in.uv).rgb, vec3<f32>(0.0));
  let luma = dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
  let mapped = c / (1.0 + 0.35 * luma);
  // Soften dark-tail gamma inflation when hardware-adding onto sRGB-encoded targets.
  let encoded = srgb_encode(mapped) * smoothstep(0.0, 0.06, luma);
  let u = fract(52.9829189 * fract(dot(in.position.xy, vec2<f32>(0.06711056, 0.00583715)))) * 2.0 - 1.0;
  let dither = sign(u) * (1.0 - sqrt(1.0 - abs(u))) * (1.0 / 255.0);
  return vec4<f32>(clamp(encoded + vec3<f32>(dither), vec3<f32>(0.0), vec3<f32>(1.0)), 0.0);
}
