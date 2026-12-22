// The array-map variant of the shadow module (material.rs
// `array_shadow_source`): appended after `og_gpu::shader_composer` composes
// `ShaderDefines::ARRAY_MAPS` (omitting standard `vs` and `fs_dissolve`).

var<private> map_layer: u32;
var<private> normal_layer: u32;

@vertex
fn vs(v: VertexIn, i: InstanceIn, @location(8) look: vec4<u32>) -> VsOut {
  var o = shadow_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), v);
  o.clip = cast_clip(o.clip, look);
  o.layer = look_layer(look);
  return o;
}

@fragment
fn fs_dissolve(in: VsOut) {
  map_layer = select(u32(material.uv[1].z), in.layer - 1u, in.layer > 0u);
  shadow_dissolve(in);
}
