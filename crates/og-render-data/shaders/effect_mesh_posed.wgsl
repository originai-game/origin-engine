// An effect mesh over a skinned instance (EffectDress::pose), appended to
// effect_mesh.wgsl with skin_storage.wgsl: posed as pbr.wgsl `vs_skinned`
// poses what it covers.

struct EffectMeshPose {
  @location(11) palette: vec4<f32>,
  @location(12) morph0: vec4<f32>,
};

struct EffectMeshSkin {
  @location(13) joints: vec4<u32>,
  @location(14) weights: vec4<f32>,
};

@vertex
fn vs_effect_mesh_posed(@builtin(vertex_index) vi: u32, inst: EffectMeshInst, pose: EffectMeshPose, m: EffectMeshVert, s: EffectMeshSkin) -> EffectMeshOut {
  var xform = em_placed(inst);
  var posed = m;
  if (pose.morph0.z > 0.5) {
    let ps = preskinned_vertex(u32(pose.morph0.z) - 1u, vi);
    posed.position = ps.position;
    posed.normal = ps.normal;
  } else {
    xform = xform * pose_matrix(s.joints, s.weights, pose.palette, pose.morph0.x, -pose.morph0.y);
    let bent = morphed(m.position, m.normal, vi, pose.palette, pose.morph0.x, pose.morph0.y);
    posed.position = bent.position;
    posed.normal = bent.normal;
  }
  return effect_mesh_vertex(inst, xform, posed, m.position);
}
