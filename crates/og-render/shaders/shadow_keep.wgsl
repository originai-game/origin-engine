// A shadow view's kept static casters (shadow_keep.rs): saved from the
// atlas after the pass that drew them, and put back as the first draw of
// the pass that draws the dynamic casters over them, so those are tested
// against the static ones. Depth alone, read as unfilterable floats (a
// compatibility device loads no texture_depth).

// Saving: the atlas, and where the view lies in it (xy its corner in
// texels, z its layer).
@group(0) @binding(0) var atlas: texture_2d_array<f32>;
struct KeepAt { at: vec4<u32> };
@group(0) @binding(1) var<uniform> keep_at: KeepAt;

@fragment
fn fs_save(in: VsOut) -> @builtin(frag_depth) f32 {
  return textureLoad(atlas, vec2<i32>(in.pos.xy) + vec2<i32>(keep_at.at.xy), i32(keep_at.at.z), 0).r;
}

// Putting back: the kept depth into the view's square of its layer (a
// tile is aligned to its own side, so the pixel's place in the layer is
// its place in the kept texture).
@group(0) @binding(2) var kept: texture_2d<f32>;

@fragment
fn fs_put(in: VsOut) -> @builtin(frag_depth) f32 {
  let side = vec2<i32>(textureDimensions(kept));
  return textureLoad(kept, vec2<i32>(in.pos.xy) % side, 0).r;
}

// A local light's tile cleared to the far plane: a triangle over the
// pass's viewport (the tile's square) at depth 1, written whatever was
// there.
@vertex
fn vs_clear(@builtin(vertex_index) i: u32) -> @builtin(position) vec4<f32> {
  let uv = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u));
  return vec4<f32>(uv * 2.0 - 1.0, 1.0, 1.0);
}
