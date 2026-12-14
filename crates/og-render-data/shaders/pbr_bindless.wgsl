// Native Tier::Full bindless material table entry points (`shading/bindless.rs`,
// `Caps::BINDLESS_TEXTURES | Caps::VERTEX_STORAGE`):
//   - Group 1 binds ONE shared material table (`bindless_materials`), ONE
//     sampled texture binding array (`bindless_textures[1024]`), ONE sampler,
//     and ONE per-instance material index buffer (`bindless_instance_materials`).
//   - `vs_bindless` looks up `mat_id = bindless_instance_materials[instance_index]`,
//     eliminating per-material bind-group switches and enabling multi-material
//     `multi_draw_indexed_indirect` coalescing.
//   - `fs_bindless` evaluates all screen-space derivatives in uniform control
//     flow up front (`ANALYTIC = true`, `DISCARD = false`) before loading the
//     per-instance material record and calling `lit_fragment`.

// A material map of the table (pbr_fs.wgsl material_sample's place), its
// gradients scaled as material_stochastic.wgsl's reads.
fn bindless_sample(tex_idx: u32, slot: u32, uv: vec2<f32>) -> vec4<f32> {
  let at = material_uv(slot, uv);
  let gx = analytic_grad(slot, uv, analytic_uv.xy) * texture_grad_scale();
  let gy = analytic_grad(slot, uv, analytic_uv.zw) * texture_grad_scale();
  return textureSampleGrad(bindless_textures[tex_idx], material_sampler, at, gx, gy);
}

fn bindless_vertex(v: VertexIn, i: InstanceIn, k: InstanceFxIn, inst: u32) -> VertexOut {
  var o = lit_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), v);
  o.look = k.look;
  o.mat_id = bindless_instance_materials[inst];
  return o;
}

@vertex
fn vs_bindless(v: VertexIn, i: InstanceIn, k: InstanceFxIn, @builtin(instance_index) inst: u32) -> VertexOut {
  return bindless_vertex(v, i, k, inst);
}

@group(1) @binding(4) var<storage, read> scene_vertices: array<vec4f>;

fn scene_vertex(index: u32) -> VertexIn {
  let at = index * 4u;
  return unpack_vertex(scene_vertices[at], scene_vertices[at + 1u], scene_vertices[at + 2u], scene_vertices[at + 3u]);
}

@vertex
fn vs_scene(@builtin(vertex_index) index: u32, i: InstanceIn, k: InstanceFxIn, @builtin(instance_index) inst: u32) -> VertexOut {
  return bindless_vertex(scene_vertex(index), i, k, inst);
}

@vertex
fn vs_scene_prepass(@builtin(vertex_index) index: u32, i: InstanceIn, prev: PrevIn, k: InstanceFxIn, @builtin(instance_index) inst: u32) -> PrepassOut {
  var p = prepass_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), instance_matrix(prev.p0, prev.p1, prev.p2, prev.p3), scene_vertex(index));
  p.object = outline_object(i.m0, i.m1, i.m2, i.m3, k.look);
  p.mat_id = bindless_instance_materials[inst];
  return p;
}

fn bindless_inputs(uv: vec2f, world: vec3f, local: vec3f, normal: vec3f, id: u32) {
  // Compute all derivatives in guaranteed uniform control flow before
  // indexing the per-instance material record (`ANALYTIC = true`).
  analytic_uv = vec4<f32>(dpdxFine(uv), dpdyFine(uv));
  analytic_dx = dpdxFine(world);
  analytic_dy = dpdyFine(world);
  analytic_local_dx = dpdxFine(local);
  analytic_local_dy = dpdyFine(local);
  // The vertex normal's change (pbr_fs.wgsl normal_dx: the forward path's
  // dpdxFine of the same normalized normal).
  let n_vertex = normalize(normal);
  analytic_dnx = dpdxFine(n_vertex);
  analytic_dny = dpdyFine(n_vertex);
  let bm = bindless_materials[id];
  material = bm.factors;
  bindless_tex0 = bm.tex0;
  bindless_tex1 = bm.tex1;
}

@fragment
fn fs_bindless(
  in: VertexOut,
  @builtin(front_facing) front_facing: bool,
) -> @location(0) vec4<f32> {
  bindless_inputs(in.uv, in.world_pos, in.local_pos, in.normal, in.mat_id);
  hook_front = select(-1.0, 1.0, front_facing);
  return lit_fragment(in);
}
