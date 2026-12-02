// The terrain in the shadow passes: depth from a cascade, or distance /
// range from a local light, into the R32Float target like shadow.wgsl.
// Prepended by terrain.wgsl (group 1) and shadow_pass.wgsl (group 0, the
// shadow pass's slot).

struct TerrainShadowOut {
  @builtin(position) clip: vec4<f32>,
  @location(0) world: vec3<f32>,
  @location(1) local: vec3<f32>,
};

@vertex
fn vs_shadow(@builtin(vertex_index) vi: u32) -> TerrainShadowOut {
  let local = terrain_local_vertex(vi);
  let p = terrain_world(local);
  var o: TerrainShadowOut;
  o.clip = shadow_clip(vec4<f32>(p, 1.0));
  o.world = p;
  o.local = local;
  return o;
}

// Light falls through the holes.
@fragment
fn fs_shadow(in: TerrainShadowOut) {
  shadow_cut(terrain_hole_at(in.local));
}

// A terrain stamp's shadow (terrain_stamp.wgsl): its mesh, never
// cut by the terrain's holes.
@group(2) @binding(0) var<uniform> stamp: TerrainStampUniform;

@vertex
fn vs_stamp_shadow(@location(0) position: vec3<f32>) -> @builtin(position) vec4<f32> {
  return shadow_clip(stamp.model * vec4<f32>(position, 1.0));
}
