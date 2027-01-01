//#if !BINDLESS
// Lightmapped static surfaces (lightmap.rs): the standard lit shading of
// pbr_fs.wgsl with the ambient light read from the baked lightmap pages
// instead of the environment's irradiance (`baked_lightmap`, which
// ambient_irradiance prefers). Appended to the standard lit module after
// lightmap_pages.wgsl, so the material shaders' modules (the same source
// with their hooks) and the array-map module (pbr_array.wgsl's
// `fs_lightmap_array`) have these entry points too; the physical module
// has lightmap_physical.wgsl's.

struct LightmappedOut {
  @invariant @builtin(position) clip: vec4<f32>,
  @location(0) world_pos: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) color: vec4<f32>,
  @location(4) local_pos: vec3<f32>,
  @location(5) tangent: vec4<f32>,
  @location(6) affine: vec3<f32>,
  @location(7) lightmap: vec3<f32>,
  @location(8) @interpolate(flat, either) look: vec4<u32>,
  @location(9) @interpolate(flat, either) oit_key: vec2<u32>,
};

@vertex
fn vs_lightmap(v: VertexIn, i: InstanceIn, k: InstanceFxIn, m: LightmapIn) -> LightmappedOut {
  let o = lit_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), v);
  var l: LightmappedOut;
  l.clip = o.clip;
  l.world_pos = o.world_pos;
  l.normal = o.normal;
  l.uv = o.uv;
  l.color = o.color;
  l.local_pos = o.local_pos;
  l.tangent = o.tangent;
  l.affine = o.affine;
  l.lightmap = m.lightmap;
  l.look = k.look;
  l.oit_key = o.oit_key;
  return l;
}

// A lean batch's compact vertices (pbr_lean.wgsl `vs_lean_compact`: no uv,
// no tangent; a plain material reads neither) with its lightmap.
@vertex
fn vs_lightmap_compact(v: CompactVertexIn, i: InstanceIn, k: InstanceFxIn, m: LightmapIn) -> LightmappedOut {
  let n = oct_decode(v.normal);
  let model = instance_matrix(i.m0, i.m1, i.m2, i.m3);
  let p = lit_place(model, v.position.xyz, n, vec2<f32>(0.0), v.color);
  var l: LightmappedOut;
  l.clip = p.clip;
  l.world_pos = p.world;
  l.normal = p.normal;
  l.uv = vec2<f32>(0.0);
  l.color = v.color;
  l.local_pos = vec3<f32>(0.0);
  l.tangent = vec4<f32>(0.0);
  l.affine = vec3<f32>(0.0);
  l.lightmap = m.lightmap;
  l.look = k.look;
  if (OIT_KEY) { l.oit_key = oit_key(model, v.position.xyz); }
  return l;
}

// The lit shading of a lightmapped fragment.
fn lightmapped_fragment(in: LightmappedOut) -> vec4<f32> {
  lightmap_texel(in.lightmap, in.normal * material_face(hook_front));
  var o: VertexOut;
  o.clip = in.clip;
  o.world_pos = in.world_pos;
  o.normal = in.normal;
  o.uv = in.uv;
  o.color = in.color;
  o.local_pos = in.local_pos;
  o.tangent = in.tangent;
  o.affine = in.affine;
  o.look = in.look;
  return lit_fragment(o);
}

@fragment
fn fs_lightmap(in: LightmappedOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
  hook_front = select(-1.0, 1.0, front_facing);
  return lightmapped_fragment(in);
}

// The order-independent passes' entries (pbr_fs.wgsl `fs_oit`).
@fragment
fn fs_lightmap_oit(in: LightmappedOut, @builtin(front_facing) front_facing: bool) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  return oit_weighted(lightmapped_fragment(in), in.clip.z);
}

@fragment
fn fs_lightmap_oit_list(in: LightmappedOut, @builtin(front_facing) front_facing: bool, @builtin(sample_mask) mask: u32) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  oit_leave_quad_out(in.clip);
  let c = lightmapped_fragment(in);
  oit_store(in.clip, c, mask, in.oit_key);
  return oit_weighted(c, in.clip.z);
}

@fragment
fn fs_lightmap_oit_front(in: LightmappedOut, @builtin(front_facing) front_facing: bool) -> OitOutput {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  oit_leave_quad_out(in.clip);
  let c = lightmapped_fragment(in);
  return oit_hybrid(c, in.clip);
}

fn lightmapped_alpha_mark(in: LightmappedOut) -> f32 {
  var o: VertexOut;
  o.clip = in.clip;
  o.world_pos = in.world_pos;
  o.normal = in.normal;
  o.uv = in.uv;
  o.color = in.color;
  o.local_pos = in.local_pos;
  o.tangent = in.tangent;
  o.affine = in.affine;
  o.look = in.look;
  return lit_alpha_mark(o);
}

@fragment
fn fs_lightmap_oit_mark(in: LightmappedOut, @builtin(front_facing) front_facing: bool) {
  hook_front = select(-1.0, 1.0, front_facing);
  oit_pass = true;
  oit_front_mark(in.clip, lightmapped_alpha_mark(in));
}
//#endif
