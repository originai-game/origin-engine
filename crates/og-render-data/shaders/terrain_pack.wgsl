// A terrain's layer maps packed into its two arrays (terrain pack.rs):
// `fs_slice` draws one layer's texture into its slice at the array's size,
// read through the texture's own mips (the derivatives across the target
// pick them); `fs_mip` then fills each level of every slice from the level
// above it (a view of that one level, every slice: what WebGPU's
// compatibility mode lets a 2D array be bound as), a 2x2 box for the
// power-of-two sizes the arrays have. Both repeat at the edges, as the
// layers do. An sRGB array is averaged in linear: sampling decodes and
// the target encodes.
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var pack_sampler: sampler;
@group(0) @binding(2) var above: texture_2d_array<f32>;

struct PackSlice {
  index: vec4<u32>, // x: the slice drawn
};

@group(0) @binding(3) var<uniform> slice: PackSlice;

@fragment
fn fs_slice(in: VsOut) -> @location(0) vec4<f32> {
  return textureSample(source, pack_sampler, in.uv);
}

@fragment
fn fs_mip(in: VsOut) -> @location(0) vec4<f32> {
  return textureSampleLevel(above, pack_sampler, in.uv, i32(slice.index.x), 0.0);
}
