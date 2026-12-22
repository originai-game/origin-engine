// The clouds' shadow the world is lit by, brought towards the newest bake
// (clouds/shadow.rs `Follow`): all the way while the clouds hold still or
// jump, a share of it a frame while they change.

// x: the share of the way.
@group(0) @binding(0) var<uniform> follow: vec4<f32>;
@group(0) @binding(1) var baked: texture_storage_2d_array<r32float, read>;
@group(0) @binding(2) var shown: texture_storage_2d_array<r32float, read_write>;

@compute @workgroup_size(8, 8, 1)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {
  let to = textureLoad(baked, id.xy, id.z).r;
  let was = textureLoad(shown, id.xy, id.z).r;
  textureStore(shown, id.xy, id.z, vec4<f32>(select(mix(was, to, follow.x), to, follow.x >= 1.0), 0.0, 0.0, 1.0));
}
