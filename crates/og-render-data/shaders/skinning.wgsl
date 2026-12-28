// Linear blend skinning: the one way a shader weighs a vertex's joints
// (skin.rs `skin_matrix` is the CPU's). A module that includes it says where
// the joints lie: `palette_row(i)`, one vec4 of the palette, and
// `palette_joint(palette, k)`, joint `k` of an instance's `palette`, whose x
// is where its joints start and whose y how many there are.

// The matrix whose first column is row `at`.
fn matrix_at(at: u32) -> mat4x4<f32> {
  return mat4x4<f32>(palette_row(at), palette_row(at + 1u), palette_row(at + 2u), palette_row(at + 3u));
}

// The weighted joint matrices of one vertex: the identity without weights or
// joints, and the last joint for one past it.
fn skin_matrix(joints: vec4<u32>, weights: vec4<f32>, palette: vec4<f32>) -> mat4x4<f32> {
  let total = weights.x + weights.y + weights.z + weights.w;
  if (total < 1e-6 || palette.y < 0.5) {
    return mat4x4<f32>(vec4<f32>(1.0, 0.0, 0.0, 0.0), vec4<f32>(0.0, 1.0, 0.0, 0.0), vec4<f32>(0.0, 0.0, 1.0, 0.0), vec4<f32>(0.0, 0.0, 0.0, 1.0));
  }
  let w = weights / total;
  let j = min(joints, vec4<u32>(u32(palette.y) - 1u));
  // A joint without weight adds nothing (x + 0·m is x, exactly): it is not
  // read. A rigid part (a crowd member's, a prop's) reads one joint, not four.
  var m = palette_joint(palette, j.x) * w.x;
  if (w.y != 0.0) { m += palette_joint(palette, j.y) * w.y; }
  if (w.z != 0.0) { m += palette_joint(palette, j.z) * w.z; }
  if (w.w != 0.0) { m += palette_joint(palette, j.w) * w.w; }
  return m;
}

// `skin_matrix` of the previous frame's `palette`, whose joints are already
// in the world (skin.rs `build_previous`): a vertex without weights goes with
// the first of them, and one without joints is where `still` puts it.
fn skin_matrix_before(joints: vec4<u32>, weights: vec4<f32>, palette: vec4<f32>, still: mat4x4<f32>) -> mat4x4<f32> {
  if (palette.y < 0.5) { return still; }
  if (weights.x + weights.y + weights.z + weights.w < 1e-6) { return palette_joint(palette, 0u); }
  return skin_matrix(joints, weights, palette);
}
