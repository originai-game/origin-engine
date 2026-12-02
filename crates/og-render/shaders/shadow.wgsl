// Shadow casters: depth alone into a shadow atlas view (a cascade's, the
// weather occlusion map's, a local light's tile), one uniform slot per
// pass selected with a dynamic offset (shadow_pass.wgsl). The plain and
// skinned casters have no fragment stage (shadow_atlas.rs
// `caster_fragment`); the dissolving, alpha-tested, blended and
// transmissive ones and those with a material shader cut their texels in
// `fs_dissolve` / `fs_hooked`.
// Prepended by noise.wgsl, material.wgsl (group 1: dissolving and hooked
// casters), skin_*.wgsl (group 2: skinned casters), the material shader
// hooks (hooks.rs) and shadow_pass.wgsl: a material with a shader casts
// through vs_hooked / vs_skinned_hooked and fs_hooked, displaced by its
// vertex_offset and cut by its surface_color's alpha as its lit pass is.

struct VertexIn {
  @location(0) position: vec3<f32>,
  @location(1) normal: vec3<f32>,
  @location(2) uv: vec2<f32>,
  @location(3) color: vec4<f32>,
};
// The instance's transform: its columns' xyz (instance.wgsl).
struct InstanceIn {
  @location(4) m0: vec3<f32>,
  @location(5) m1: vec3<f32>,
  @location(6) m2: vec3<f32>,
  @location(7) m3: vec3<f32>,
};
struct SkinnedInstanceIn {
  @location(4) m0: vec3<f32>,
  @location(5) m1: vec3<f32>,
  @location(6) m2: vec3<f32>,
  @location(7) m3: vec3<f32>,
  @location(8) palette: vec4<f32>,
  @location(11) morph0: vec4<f32>,  // x: first weight slot + 1, y: first deformed slot + 1 (skin.rs)
  @location(12) morph1: vec4<f32>,  // a baked clip's previous frame (skin.rs)
  @location(13) look: vec4<f32>,    // the instance's look (pbr.wgsl), read for `look_hidden`
};
struct SkinIn {
  @location(9) joints: vec4<u32>,
  @location(10) weights: vec4<f32>,
};
struct VsOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) uv: vec2<f32>,
  @location(2) local_pos: vec3<f32>,
  @location(3) normal: vec3<f32>,
  @location(4) color: vec4<f32>,
  // How much of an instance fading in is hidden (instance.wgsl
  // `look_hidden`; 0: whole): `fs_dissolve` cuts that share of its texels.
  @location(5) @interpolate(flat, either) hidden: f32,
};

fn shadow_vertex(model: mat4x4<f32>, v: VertexIn) -> VsOut {
  let world = model * vec4<f32>(v.position, 1.0);
  var o: VsOut;
  o.clip = mul_point(shadow_pass.view_proj, world);
  o.world = world.xyz;
  o.uv = v.uv;
  o.local_pos = v.position;
  o.normal = world_normal(model, v.normal);
  o.color = v.color;
  o.hidden = 0.0;
  return o;
}

// `look`: the instance's look (pbr.wgsl `InstanceFxIn`), read for how much
// of an instance fading in is hidden.
@vertex
fn vs(v: VertexIn, i: InstanceIn, @location(8) look: vec4<f32>) -> VsOut {
  var o = shadow_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), v);
  o.hidden = look_hidden(look);
  return o;
}

// Casters whose shadow needs nothing of their material (not skinned, no
// dissolve, no material shader): the position alone in, its depth alone
// out, the same as `vs` (pipelines.rs `shadow_pipeline`).
@vertex
fn vs_lean(@location(0) position: vec3<f32>, i: InstanceIn) -> @builtin(position) vec4<f32> {
  return lean_caster(position, i);
}

fn lean_caster(position: vec3<f32>, i: InstanceIn) -> vec4<f32> {
  let world = instance_matrix(i.m0, i.m1, i.m2, i.m3) * vec4<f32>(position, 1.0);
  return mul_point(shadow_pass.view_proj, world);
}

// `vs_lean` from a compact vertex (compact.rs): the position in the
// mesh's unit box, the instance matrix holding the dequantisation.
@vertex
fn vs_lean_compact(@location(0) position: vec4<f32>, i: InstanceIn) -> @builtin(position) vec4<f32> {
  return lean_caster(position.xyz, i);
}

fn shadow_hook(o: VsOut) -> Hook {
  var h: Hook;
  h.world = o.world;
  h.local = o.local_pos;
  h.normal = o.normal;
  h.uv = o.uv;
  h.color = o.color;
  h.time = shadow_pass.time.x;
  h.origin = shadow_pass.time.yzw;
  h.eye = vec3<f32>(0.0);
  h.front = 1.0;
  // The casters' current wind (shadow_pass.wgsl): no motion here.
  h.wind = shadow_pass.foliage_wind[0];
  return h;
}

// A caster with a material shader: moved by its vertex_offset, as lit.
fn shadow_vertex_hooked(model: mat4x4<f32>, v: VertexIn) -> VsOut {
  var o = shadow_vertex(model, v);
  o.world = o.world + vertex_offset(shadow_hook(o), shader_params());
  o.clip = shadow_clip(vec4<f32>(o.world, 1.0));
  return o;
}

@vertex
fn vs_hooked(v: VertexIn, i: InstanceIn, @location(8) look: vec4<f32>) -> VsOut {
  var o = shadow_vertex_hooked(instance_matrix(i.m0, i.m1, i.m2, i.m3), v);
  o.hidden = look_hidden(look);
  return o;
}

@vertex
fn vs_skinned(@builtin(vertex_index) vi: u32, v: VertexIn, i: SkinnedInstanceIn, s: SkinIn) -> VsOut {
  var mv = v;
  var model = instance_matrix(i.m0, i.m1, i.m2, i.m3);
  if (i.morph0.z > 0.5) {
    mv.position = preskinned_pos(u32(i.morph0.z) - 1u, vi);
  } else {
    let m = morphed(v.position, v.normal, vi, i.palette, i.morph0.x, i.morph0.y);
    mv.position = m.position;
    model = model * skin_matrix(s.joints, s.weights, i.palette);
  }
  var o = shadow_vertex(model, mv);
  o.hidden = look_hidden(i.look);
  return o;
}

@vertex
fn vs_skinned_hooked(@builtin(vertex_index) vi: u32, v: VertexIn, i: SkinnedInstanceIn, s: SkinIn) -> VsOut {
  var mv = v;
  var model = instance_matrix(i.m0, i.m1, i.m2, i.m3);
  if (i.morph0.z > 0.5) {
    let ps = preskinned_vertex(u32(i.morph0.z) - 1u, vi);
    mv.position = ps.position;
    mv.normal = ps.normal;
  } else {
    let m = morphed(v.position, v.normal, vi, i.palette, i.morph0.x, i.morph0.y);
    mv.position = m.position;
    mv.normal = m.normal;
    model = model * skin_matrix(s.joints, s.weights, i.palette);
  }
  var o = shadow_vertex_hooked(model, mv);
  o.hidden = look_hidden(i.look);
  return o;
}

// Whether a caster's texel of `alpha` casts no shadow: under the
// material's alpha cutoff, or for a blended or transmissive material past
// its hashed coverage (material.wgsl `material_shadow_coverage`).
fn shadow_alpha_cut(alpha: f32, in: VsOut) -> bool {
  var hashed = false;
  // The material's mode is uniform: the hash's derivatives stay in
  // uniform control flow, and an alpha-tested caster skips them.
  if ((u32(material.flags.w) & 2048u) != 0u) {
    let facing = abs(dot(normalize(in.normal), shadow_toward_light(in.world)));
    hashed = shadow_hashed(in.local_pos, material_shadow_coverage(alpha, facing));
  }
  return (material.emissive.w >= 0.0 && alpha < material.emissive.w) || hashed;
}

fn shadow_dissolve(in: VsOut) {
  let base_uv = material_uv(UV_MAP, in.uv);
  let alpha = material.base_color.a * base_texel(base_uv, dpdxFine(base_uv), dpdyFine(base_uv)).a * in.color.a;
  let cut = shadow_alpha_cut(alpha, in)
    || dissolve_at(in.uv, in.local_pos).w > 0.5
    || dither_cut(in.hidden, in.clip.xy, shadow_dither_turn());
  shadow_cut(cut);
}

// Dissolving, alpha-tested and blended or transmissive casters: the
// dissolved pixels, those under the material's alpha cutoff (leaf and
// grass cards) and those past a blended surface's hashed coverage cast no
// shadow.
@fragment
fn fs_dissolve(in: VsOut) {
  shadow_dissolve(in);
}

// Casters with a material shader: what its surface_color cuts below the
// alpha test or past its hashed coverage (and the dissolve) casts no
// shadow, as it is not drawn lit.
@fragment
fn fs_hooked(in: VsOut) {
  let base_uv = material_uv(UV_MAP, in.uv);
  let base = surface_color(shadow_hook(in), shader_params(), material.base_color * base_texel(base_uv, dpdxFine(base_uv), dpdyFine(base_uv)) * in.color);
  let dissolved = dissolve_at(in.uv, in.local_pos).w > 0.5 || dither_cut(in.hidden, in.clip.xy, shadow_dither_turn());
  shadow_cut(shadow_alpha_cut(base.a, in) || dissolved);
}
