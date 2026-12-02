// The array-map variant of the shadow module (material.rs
// `array_shadow_source`): appended after its `vs` and `fs_dissolve` were
// renamed `*_standard` (its lean casters read no map).

var<private> map_layer: u32;
var<private> normal_layer: u32;

@vertex
fn vs(v: VertexIn, i: InstanceIn, @location(8) look: vec4<f32>) -> VsOut {
  var o = shadow_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), v);
  o.hidden = look_hidden(look);
  o.layer = u32(max(look_layer(look), 0.0));
  return o;
}

@fragment
fn fs_dissolve(in: VsOut) {
  map_layer = select(u32(material.uv[1].z), in.layer - 1u, in.layer > 0u);
  shadow_dissolve(in);
}
