// A decal's texture copied into its cells of the decals' atlas
// (shading/decal_atlas.rs): the viewport is the cells, so `uv` spans the
// whole source. The atlas is sRGB, so what is written here is linear and
// every read, filter and level of it is in linear values: a colour as
// light, a normal map as its tangent-space x and y split by sign
// (`decal_normal_cell`), which keeps the sRGB curve's fine steps near 0
// for both signs and averages to the filtered normal.
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;

// A normal's tangent-space x and y as the atlas holds them: x's positive
// and negative parts, then y's (decals.wgsl `decal_normal` reads them back).
fn decal_normal_cell(xy: vec2<f32>) -> vec4<f32> {
  return vec4<f32>(max(xy.x, 0.0), max(-xy.x, 0.0), max(xy.y, 0.0), max(-xy.y, 0.0));
}

@fragment
fn fs_color(in: VsOut) -> @location(0) vec4<f32> {
  return textureSample(source, source_sampler, in.uv);
}

// A normal map loaded linear, of three channels or two (BC5, EAC RG11).
@fragment
fn fs_normal(in: VsOut) -> @location(0) vec4<f32> {
  return decal_normal_cell(textureSample(source, source_sampler, in.uv).xy * 2.0 - 1.0);
}

// A normal map loaded as sRGB: its read decoded it, so encode it back to its
// stored values.
@fragment
fn fs_normal_srgb(in: VsOut) -> @location(0) vec4<f32> {
  let n = textureSample(source, source_sampler, in.uv).xy;
  return decal_normal_cell(srgb_encode(clamp(vec3<f32>(n, 0.0), vec3<f32>(0.0), vec3<f32>(1.0))).xy * 2.0 - 1.0);
}

// A dual-plane normal map (ASTC 4x4, BC7, ETC2 RGBA8): X in R, Y in A.
@fragment
fn fs_normal_ra(in: VsOut) -> @location(0) vec4<f32> {
  return decal_normal_cell(textureSample(source, source_sampler, in.uv).xw * 2.0 - 1.0);
}
