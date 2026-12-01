// A decal's texture copied into its cells of the decals' atlas
// (shading/decal_atlas.rs): the viewport is the cells, so `uv` spans the
// whole source. The atlas is linear Rgba8Unorm so normal maps retain full
// uniform 8-bit precision across [-1, +1] with no sRGB quantization distortion.
// Colour decals are stored sRGB-encoded here and decoded in decals.wgsl.
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

@fragment
fn fs_color(in: VsOut) -> @location(0) vec4<f32> {
  let c = textureSample(source, source_sampler, in.uv);
  return vec4<f32>(srgb_encode(clamp(c.rgb, vec3<f32>(0.0), vec3<f32>(1.0))), c.a);
}

// A normal map loaded linear.
@fragment
fn fs_normal(in: VsOut) -> @location(0) vec4<f32> {
  return vec4<f32>(textureSample(source, source_sampler, in.uv).xyz, 1.0);
}

// A normal map loaded as sRGB: its read decoded it, so re-encode back to its
// raw stored linear [0, 1] normal values (written directly to linear Rgba8Unorm).
@fragment
fn fs_normal_srgb(in: VsOut) -> @location(0) vec4<f32> {
  let n = textureSample(source, source_sampler, in.uv).xyz;
  return vec4<f32>(srgb_encode(clamp(n, vec3<f32>(0.0), vec3<f32>(1.0))), 1.0);
}

// A two-channel normal map (BC5, EAC RG11): z from x and y.
@fragment
fn fs_normal_rg(in: VsOut) -> @location(0) vec4<f32> {
  let xy = textureSample(source, source_sampler, in.uv).xy * 2.0 - 1.0;
  return vec4<f32>(vec3<f32>(xy, sqrt(max(1.0 - dot(xy, xy), 0.0))) * 0.5 + 0.5, 1.0);
}

// A dual-plane normal map (ASTC 4x4, BC7, ETC2 RGBA8): X in R, Y in A, z rebuilt.
@fragment
fn fs_normal_ra(in: VsOut) -> @location(0) vec4<f32> {
  let xy = textureSample(source, source_sampler, in.uv).xw * 2.0 - 1.0;
  return vec4<f32>(vec3<f32>(xy, sqrt(max(1.0 - dot(xy, xy), 0.0))) * 0.5 + 0.5, 1.0);
}
