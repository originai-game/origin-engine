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
  @location(15) tangent: vec4<f32>,
};
// Whether the caster is a coat's strands (Batch::coat).
override OG_COAT: bool = false;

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
  @location(13) look: vec4<u32>,    // the instance's look (pbr.wgsl), read for `look_casts`
};
struct SkinIn {
  @location(9) joints: vec4<u32>,
  @location(10) weights: vec4<f32>,
};
struct VsOut {
  @builtin(position) clip: vec4<f32>,
//#if ARRAY_MAPS
//#hook array_shadow_out
//#endif
  @location(0) world: vec3<f32>,
  @location(1) uv: vec2<f32>,
  @location(2) local_pos: vec3<f32>,
  @location(3) normal: vec3<f32>,
  @location(4) color: vec4<f32>,
  // Its instance's packed fx word while it dissolves over its surface
  // (material_dissolve.wgsl `look_cut`), else 0.
  @location(5) @interpolate(flat, either) cut: u32,
};

// A strand's ribbon is turned towards the eye (strands.wgsl): one lit from
// the side would show the light its edge, and cast next to nothing. Here it
// turns about its middle to face the light, as wide as the hair it stands for
// is from any side. Its tangent is as long as the strand is wide at its root.
fn strand_vertex(model: mat4x4<f32>, v: VertexIn) -> vec4<f32> {
  let width = length(v.tangent.xyz);
  let across = v.tangent.xyz / max(width, 1e-20);
  let half_width = width * 0.5 * (1.0 - 0.95 * v.uv.y * v.uv.y);
  let side = select(-half_width, half_width, v.uv.x > 0.5);
  let middle = model * vec4<f32>(v.position - across * side, 1.0);
  let along = model * vec4<f32>(cross(v.normal, across), 0.0);
  let turned = cross(along.xyz, shadow_toward_light(middle.xyz));
  let size = length(turned);
  if (size <= 1e-6 * length(along.xyz)) { return middle; }
  return vec4<f32>(middle.xyz + turned * (side * length((model * vec4<f32>(across, 0.0)).xyz) / size), 1.0);
}

fn shadow_vertex(model: mat4x4<f32>, v: VertexIn) -> VsOut {
  var world = model * vec4<f32>(v.position, 1.0);
  if (OG_COAT) { world = strand_vertex(model, v); }
  var o: VsOut;
  o.clip = mul_point(shadow_pass.view_proj, world);
  o.world = world.xyz;
  o.uv = v.uv;
  o.local_pos = v.position;
  o.normal = world_normal(model, v.normal);
  o.color = v.color;
  return o;
}

// The clip position of a caster whose instance looks as `look` (pbr.wgsl
// `InstanceFxIn`): nowhere while it casts nothing.
fn cast_clip(clip: vec4<f32>, look: vec4<u32>) -> vec4<f32> {
  return select(vec4<f32>(0.0), clip, look_casts(look));
}

// The caster of an instance that looks as `look`, whose vertex lies at `rest`
// of its mesh.
fn cast_as(o_in: VsOut, look: vec4<u32>, rest: vec3<f32>) -> VsOut {
  var o = o_in;
  o.clip = cast_clip(o.clip, look);
  if (look_grain(look.y) != 0u) {
    o.cut = look.y;
    o.local_pos = rest;
  }
  return o;
}

// (One fading by the dither casts whole or not at all: `look_casts`.)
fn shadow_worn_through(in: VsOut) -> bool {
  return in.cut != 0u && look_cut(in.cut, in.local_pos, in.clip.xy, 0u);
}

//#if !ARRAY_MAPS
@vertex
fn vs(v: VertexIn, i: InstanceIn, @location(8) look: vec4<u32>) -> VsOut {
  return cast_as(shadow_vertex(instance_matrix(i.m0, i.m1, i.m2, i.m3), v), look, v.position);
}
//#endif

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
fn vs_hooked(v: VertexIn, i: InstanceIn, @location(8) look: vec4<u32>) -> VsOut {
  return cast_as(shadow_vertex_hooked(instance_matrix(i.m0, i.m1, i.m2, i.m3), v), look, v.position);
}

@vertex
fn vs_skinned(@builtin(vertex_index) vi: u32, v: VertexIn, i: SkinnedInstanceIn, s: SkinIn) -> VsOut {
  var mv = v;
  var model = instance_matrix(i.m0, i.m1, i.m2, i.m3);
  if (i.morph0.z > 0.5) {
    mv.position = preskinned_pos(u32(i.morph0.z) - 1u, vi);
  } else if (i.morph0.z < 0.0) {
    mv.position = vat_position(-i.morph0.z, i.morph0.x, vi, -1.0 - i.palette.w);
  } else {
    let m = morphed(v.position, v.normal, vi, i.palette, i.morph0.x, i.morph0.y);
    mv.position = m.position;
    model = model * pose_matrix(s.joints, s.weights, i.palette, i.morph0.x, -i.morph0.y);
  }
  return cast_as(shadow_vertex(model, mv), i.look, v.position);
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
    model = model * pose_matrix(s.joints, s.weights, i.palette, i.morph0.x, -i.morph0.y);
  }
  return cast_as(shadow_vertex_hooked(model, mv), i.look, v.position);
}

fn shadow_dissolve(in: VsOut) {
  let base_uv = material_uv(UV_MAP, in.uv);
  let alpha = material.base_color.a * base_texel(base_uv, dpdxFine(base_uv), dpdyFine(base_uv)).a * in.color.a;
  let cut = shadow_material_cut(alpha, in.local_pos, in.world, in.normal)
    || dissolve_at(in.uv, in.local_pos).w > 0.5
    || shadow_worn_through(in);
  shadow_cut(cut);
}

// Dissolving, alpha-tested and blended or transmissive casters: the
// dissolved pixels, those under the material's alpha cutoff (leaf and
// grass cards) and those past a blended surface's hashed coverage cast no
// shadow.
//#if !ARRAY_MAPS
@fragment
fn fs_dissolve(in: VsOut) {
  shadow_dissolve(in);
}
//#endif

// Casters with a material shader: what its surface_color cuts below the
// alpha test or past its hashed coverage (and the dissolve) casts no
// shadow, as it is not drawn lit.
@fragment
fn fs_hooked(in: VsOut) {
  let base_uv = material_uv(UV_MAP, in.uv);
  let base = surface_color(shadow_hook(in), shader_params(), material.base_color * base_texel(base_uv, dpdxFine(base_uv), dpdyFine(base_uv)) * in.color);
  let dissolved = dissolve_at(in.uv, in.local_pos).w > 0.5;
  shadow_cut(shadow_material_cut(base.a, in.local_pos, in.world, in.normal) || dissolved || shadow_worn_through(in));
}
