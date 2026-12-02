// The level of detail rule (lod.rs), written once for every cull that
// picks a level on the GPU. LOD_PIXEL_ERROR and LOD_HYSTERESIS are lod.rs's
// own, written before this file (lod.rs `wgsl_source`).

// No level drawn last frame: `lod_holds` without hysteresis.
const NO_LEVEL: u32 = 255u;

// lod.rs `select`, a level at a time from the second: whether level `k`,
// `error` from the full mesh, still draws, seen at `per_unit` pixels per
// unit of length, at the instance's `scale` and `bias`, after `previous`
// was drawn last frame (NO_LEVEL: none). `worst` carries the largest
// error so far (0 before the first call): a level's error counts as at
// least the one before it. The caller stops at the first level that does
// not hold.
fn lod_holds(worst: ptr<function, f32>, error: f32, per_unit: f32, scale: f32, bias: f32, k: u32, previous: u32) -> bool {
  *worst = max(*worst, error);
  // Moving to a coarser level than the last one waits until its error is
  // well under the threshold; returning to a finer one, until the coarser
  // one's error is well over it.
  var threshold = LOD_PIXEL_ERROR;
  if (previous != NO_LEVEL) {
    threshold = LOD_PIXEL_ERROR * select(1.0 - LOD_HYSTERESIS, 1.0 + LOD_HYSTERESIS, k <= previous);
  }
  return *worst * per_unit * scale * bias < threshold;
}
