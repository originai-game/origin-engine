// The glass source (src/post/glass.rs): `fs_blit` copies the frame routed
// through it into the output untouched.
@group(0) @binding(0) var source: texture_2d<f32>;

@fragment
fn fs_blit(in: VsOut) -> @location(0) vec4<f32> {
  return textureLoad(source, vec2<i32>(in.pos.xy), 0);
}
