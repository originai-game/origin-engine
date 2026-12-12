// Grass in the near shadow cascades (blades.rs, a field that casts):
// depth only, each blade built as the camera's draws build it (turned to
// the camera when edge-on, at the narrowest width it draws there), so the
// shadow falls from the blades that are seen. Prepended by
// shadow_pass.wgsl (group 0), cover_blades_common.wgsl and cover_blades_vertex.wgsl
// (group 1).
//
// Ported from bevy_grass v0.20.3 (src/shaders/grass_shadow.wesl;
// third_party/bevy-grass). MIT License, Copyright (c) 2026 Gediminas
// Mikelenas: the full notice is in cover_blades_common.wgsl and
// third_party/bevy-grass/LICENSE.

struct GrassCaster {
  @builtin(position) clip: vec4<f32>,
  @location(0) strip: vec3<f32>,
  @location(1) uv: vec3<f32>,
};

@vertex
fn vs_shadow(@builtin(vertex_index) vi: u32, @builtin(instance_index) ii: u32) -> GrassCaster {
  var e: GrassEye;
  e.position = grass.eye.xyz;
  e.toward = -grass.forward.xyz;
  e.orthographic = grass.eye.w > 0.5;
  e.view_proj = grass.view_proj;
  e.pixel = grass.forward.w;
  e.previous = false;
  let r = grass_ref(vi, ii);
  if (!r.shown) { return GrassCaster(GRASS_HIDDEN, vec3<f32>(0.0), vec3<f32>(0.0)); }
  let v = grass_vertex(r, e);
  return GrassCaster(shadow_pass.view_proj * vec4<f32>(v.world, 1.0), grass_strip_at(r, v.t), v.uv);
}

@fragment
fn fs_shadow(in: GrassCaster) {
  var cut = in.strip.z >= 0.0 && grass_strip_cut(grass_strip_margins(in.strip.x, in.strip.y, in.strip.z));
  if (grass.style.z > 0.5) { cut = shadow_alpha_cut(grass_card(in.uv).a, BAKED_CUTOFF); }
  shadow_cut(cut);
}
