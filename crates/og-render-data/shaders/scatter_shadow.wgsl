// The scattered copies in the shadow passes: depth from a cascade, or
// distance / range from a local light, like shadow.wgsl, shrunk and
// crossfaded as the lit pass draws them so their shadows match. Prepended by
// noise.wgsl, material.wgsl (group 1: the alpha cut-off), foliage_*.wgsl,
// scatter_common.wgsl (group 2) and shadow_pass.wgsl (group 0, the shadow
// pass's slot).

fn scatter_shadow_wind() -> FoliageWind {
  let v = &shadow_pass.foliage_wind;
  return FoliageWind((*v)[0], (*v)[1], (*v)[2], WindField((*v)[3], (*v)[4], (*v)[5], (*v)[6], (*v)[7]));
}

struct ScatterShadowOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) uv: vec2<f32>,
  @location(2) @interpolate(flat, either) fade: f32,
  @location(3) @interpolate(flat, either) keep: vec2<f32>,
  @location(4) local: vec3f,
  @location(5) normal: vec3f,
  @location(6) color: vec4f,
  @location(7) season: vec4f,
};

fn scatter_caster_hook(in: ScatterShadowOut, front: bool) -> Hook {
  return Hook(in.world, in.local, in.normal, in.uv, in.color, shadow_pass.time.x,
    scatter.camera.xyz, select(-1.0, 1.0, front), shadow_pass.time.yzw, shadow_pass.foliage_wind[0]);
}

@vertex
fn vs_shadow(v: ScatterVertexIn, i: ScatterInstance) -> ScatterShadowOut {
  return scatter_shadow_vertex(scatter_unpacked(v), scatter_placed(i), SCATTER_RIGID, false, false, FoliageRoot());
}

// A foliage mesh's copy (pipelines.rs FOLIAGE_KIND), its leaves grown and
// bent as the lit pass draws them (scatter.wgsl scatter_vertex).
@vertex
fn vs_shadow_foliage(v: ScatterVertexIn, i: ScatterInstance, f: ScatterFoliage) -> ScatterShadowOut {
  return scatter_shadow_vertex(scatter_unpacked(v), scatter_placed(i), f, true, false, FoliageRoot());
}

@vertex
fn vs_shadow_rooted(v: ScatterVertexIn, i: ScatterInstance, f: ScatterFoliage, roots: ScatterRoots) -> ScatterShadowOut {
  return scatter_shadow_vertex(scatter_unpacked(v), scatter_placed(i), f, true, true, FoliageRoot(roots.branch, roots.trunk));
}

fn scatter_shadow_vertex(v: ScatterVertex, i: ScatterInstance, f: ScatterFoliage, foliage: bool, rooted: bool, root: FoliageRoot) -> ScatterShadowOut {
  let size = select(scatter_scale(i.m3), 1.0, rooted);
  let model = scatter_shrunk(instance_matrix(i.m0, i.m1, i.m2, i.m3), size);
  var o: ScatterShadowOut;
  var rest = v.position;
  if (foliage) {
    let leaf = scatter_leaf(f, model);
    rest = meshlet_grown(rest, f.leaf, leaf.leaf.kept);
    o.season = meshlet_leaf_color(scatter.foliage[2], scatter.foliage[3], leaf);
  }
  let seeds = vec2f(sway_seed(f.branch.xyz), sway_seed(f.leaf.xyz));
  var sway = ScatterPose(vec3f(0.0), v.normal);
  if (!shadow_at_rest()) {
    sway = scatter_bend(rest, v.normal, f, model, scatter_shadow_wind(), false, i.look.xy, rooted, root, seeds);
  }
  let world = model * vec4<f32>(rest, 1.0) + vec4<f32>(sway.offset, 0.0);
  o.fade = scatter_near(i);
  o.keep = scatter_keep(i);
  o.world = world.xyz;
  o.uv = v.uv;
  o.local = rest;
  o.normal = normalize((model * vec4f(sway.normal, 0.0)).xyz);
  o.color = v.color;
  o.world += vertex_offset(scatter_caster_hook(o, true), shader_params());
  o.color = vec4f(v.color.rgb * scatter_mesh_tint(i, rooted), v.color.a);
  o.clip = select(SCATTER_GONE, mul_point(shadow_pass.view_proj, vec4f(o.world, 1.0)), size > 0.0 && o.fade > 0.0);
  return o;
}

@fragment
fn fs_shadow(in: ScatterShadowOut, @builtin(front_facing) front: bool) {
  let h = scatter_caster_hook(in, front);
  hook_front = h.front;
  let a = scatter_alpha(h, in.season, 0.0).a;
  let cut = shadow_alpha_cut(a, material.emissive.w)
    || scatter_cut(in.fade, in.keep, in.clip.xy, shadow_dither_turn());
  shadow_cut(cut);
}

// Opaque scattered meshes (trunks, rocks, boulders): skip base_color_tex
// sampling and UV transforms in every shadow pass.
@fragment
fn fs_shadow_opaque(in: ScatterShadowOut) {
  shadow_cut(scatter_cut(in.fade, in.keep, in.clip.xy, shadow_dither_turn()));
}
