// The array-map variant of the standard lit module (material.rs
// `array_lit_source`): appended after `og_gpu::shader_composer` composes
// `ShaderDefines::ARRAY_MAPS` (converting base colour and normal textures to
// 2D arrays sampled at `map_layer` and `normal_layer`, adding flat `layer` to
// VertexOut and PrepassOut, and omitting the standard `vs`/`fs`/`vs_prepass`/
// `fs_prepass`/`fs_oit*` entry points). These take their place, so the lit and
// prepass pipeline builders make the array pipelines from this module unchanged.
//
// An instance of an array-map material carries its layer plus one beside
// its transform in the instance stream (instances.rs `GpuTransform::layer`,
// pbr.wgsl `InstanceFxIn` x, read by `look_layer`; 0: the material's own
// layers), so positions are the standard path's.

var<private> map_layer: i32;
var<private> normal_layer: i32;

// The layers a fragment samples: the instance's for both maps, or the
// material's mapLayer and normalMapLayer (MaterialFactors.uv[1].zw,
// the unused lanes beside the base-map UV translation).
fn array_layers(instance_layer: u32) {
  let own = instance_layer > 0u;
  map_layer = select(i32(material.uv[1].z), i32(instance_layer) - 1, own);
  normal_layer = select(i32(material.uv[1].w), i32(instance_layer) - 1, own);
}

// The instance's layer plus one (0: the material's).
fn array_instance_layer(a: InstanceFxIn) -> u32 {
  return look_layer(a.look);
}

@vertex
fn vs(v: VertexIn, i: InstanceIn, a: InstanceFxIn) -> VertexOut {
  var o = lit_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), v);
  o.layer = array_instance_layer(a);
  let worn = worn_vertex(a.look, o.world_pos, o.normal, o.tangent.w, false, metre_step(i.m0));
  o.look = worn.look;
  o.tangent.w = worn.hand;
  o.moves = worn.moves;
  o.season = vec4<f32>(worn.reach, 0.0, 0.0, 0.0);
  o.local_pos = sheet_place(a.look, v, o.local_pos);
  return o;
}

@fragment
fn fs(in: VertexOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
  hook_front = select(-1.0, 1.0, front_facing);
  array_layers(in.layer);
  return lit_fragment(in);
}

@vertex
fn vs_prepass(v: VertexIn, i: InstanceIn, prev: PrevIn, a: InstanceFxIn) -> PrepassOut {
  var o = prepass_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), instance_matrix(prev.p0, prev.p1, prev.p2, prev.p3), v);
  o.layer = array_instance_layer(a);
  o.object = outline_object(i.m0, i.m1, i.m2, i.m3, a.look);
  return worn_prepass(o, a.look, metre_step(i.m0));
}

@vertex
fn vs_prepass_surface_array(v: VertexIn, i: InstanceIn, prev: PrevIn, a: InstanceFxIn, @location(9) before: vec3<f32>) -> PrepassOut {
  var o = prepass_surface(i, prev, v, before);
  o.layer = array_instance_layer(a);
  o.object = outline_object(i.m0, i.m1, i.m2, i.m3, a.look);
  o.local_pos = sheet_place(a.look, v, o.local_pos);
  return worn_prepass(o, a.look, metre_step(i.m0));
}

@fragment
fn fs_prepass(in: PrepassOut, @builtin(front_facing) front_facing: bool) -> PrepassTargets {
  hook_front = select(-1.0, 1.0, front_facing);
  array_layers(in.layer);
  return prepass_targets(in);
}

// A lightmapped static mesh with an array-map material (lightmap.wgsl's
// `vs_lightmap` carries the instance's look, so its layer, to here).
@fragment
fn fs_lightmap_array(in: LightmappedOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
  hook_front = select(-1.0, 1.0, front_facing);
  array_layers(look_layer(in.look));
  return lightmapped_fragment(in);
}

// The order-independent passes' entries (pbr_fs.wgsl `fs_oit`), of a
// mesh and of a lightmapped one.
@fragment
fn fs_oit(in: VertexOut, @builtin(front_facing) front_facing: bool) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  array_layers(in.layer);
  return oit_weighted(lit_fragment(in), in.clip.z);
}

@fragment
fn fs_oit_list(in: VertexOut, @builtin(front_facing) front_facing: bool, @builtin(sample_mask) mask: u32) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  array_layers(in.layer);
  oit_leave_quad_out(in.clip);
  let c = lit_fragment(in);
  oit_store(in.clip, c, mask, in.oit_key);
  return oit_weighted(c, in.clip.z);
}

@fragment
fn fs_oit_front(in: VertexOut, @builtin(front_facing) front_facing: bool) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  array_layers(in.layer);
  oit_leave_quad_out(in.clip);
  let c = lit_fragment(in);
  return oit_hybrid(c, in.clip);
}

@fragment
fn fs_oit_mark(in: VertexOut, @builtin(front_facing) front_facing: bool) {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  array_layers(in.layer);
  oit_front_mark(in.clip, lit_alpha_mark(in));
}

@fragment
fn fs_lightmap_array_oit(in: LightmappedOut, @builtin(front_facing) front_facing: bool) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  array_layers(look_layer(in.look));
  return oit_weighted(lightmapped_fragment(in), in.clip.z);
}

@fragment
fn fs_lightmap_array_oit_list(in: LightmappedOut, @builtin(front_facing) front_facing: bool, @builtin(sample_mask) mask: u32) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  array_layers(look_layer(in.look));
  oit_leave_quad_out(in.clip);
  let c = lightmapped_fragment(in);
  oit_store(in.clip, c, mask, in.oit_key);
  return oit_weighted(c, in.clip.z);
}

@fragment
fn fs_lightmap_array_oit_front(in: LightmappedOut, @builtin(front_facing) front_facing: bool) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  array_layers(look_layer(in.look));
  oit_leave_quad_out(in.clip);
  let c = lightmapped_fragment(in);
  return oit_hybrid(c, in.clip);
}

@fragment
fn fs_lightmap_array_oit_mark(in: LightmappedOut, @builtin(front_facing) front_facing: bool) {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  array_layers(look_layer(in.look));
  oit_front_mark(in.clip, lightmapped_alpha_mark(in));
}
