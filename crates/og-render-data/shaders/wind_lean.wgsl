// What every vegetation tier reads to move: the simulated wind field
// (wind_field.rs: grass, scattered copies and their cards, meshlet trees).
// Follows wind_common.wgsl; the textures are the caller's bindings, passed
// in. (The trample map's read is trample_read.wgsl.)

// One level of the simulated field, `rows` its first row in the texture:
// bilinear at `rel` using the grid and channels of the same drawn state.
fn wind_field_level(tex: texture_2d<f32>, corner: vec2<f32>, cell: f32, n: f32, rows: f32, rel: vec2<f32>, previous: bool) -> vec2f {
  let q = (rel - corner) / cell - 0.5;
  let c = clamp(q, vec2<f32>(0.0), vec2<f32>(n - 1.001));
  let i = vec2<i32>(floor(c));
  let f = c - floor(c);
  let r = i32(rows);
  let a = textureLoad(tex, vec2<i32>(i.x, r + i.y), 0);
  let b = textureLoad(tex, vec2<i32>(i.x + 1, r + i.y), 0);
  let d = textureLoad(tex, vec2<i32>(i.x, r + i.y + 1), 0);
  let e = textureLoad(tex, vec2<i32>(i.x + 1, r + i.y + 1), 0);
  let lean = mix(mix(a, b, f.x), mix(d, e, f.x), f.y);
  return select(lean.xy, lean.zw, previous);
}

// The lean at `rel` (x, z from the frame's origin), now (xy) and as last
// drawn (zw), from the simulated field (wind_field.rs): its fine level
// near the camera, its coarse one beyond, and og.Wind's analytic lean past
// both (or everywhere when the field does not run: no compute).
fn wind_lean(tex: texture_2d<f32>, w: WindField, rel: vec2<f32>, previous: bool, woody: bool) -> vec2f {
  let at = rel + w.time.zw;
  if (w.grid.w < 0.5) { return wind_lean_analytic(w, at); }
  let n = w.grid_outer.w;
  let rows = select(0.0, 2.0 * n, woody);
  let wf = clamp(wind_field_weight(w.grid.xy, w.grid.z, n, rel), 0.0, 1.0);
  var fine = vec2f(0.0);
  if (wf > 0.0) {
    fine = wind_field_level(tex, w.grid.xy, w.grid.z, n, rows, rel, previous);
    if (wf >= 1.0) { return fine; }
  }
  let wc = clamp(wind_field_weight(w.grid_outer.xy, w.grid_outer.z, n, rel), 0.0, 1.0);
  if (wc <= 0.0) { return wind_lean_analytic(w, at); }
  let flow = wind_field_level(tex, w.grid_outer.xy, w.grid_outer.z, n, rows + n, rel, previous);
  let loaded = wind_loaded(w, flow, at);
  var coarse = loaded * (WIND_MAX_LEAN / max(WIND_MAX_LEAN, length(loaded)));
  if (wc < 1.0) { coarse = mix(wind_lean_analytic(w, at), coarse, wc); }
  return mix(coarse, fine, wf);
}

// Fade each level over its outer eighth.
fn wind_field_weight(corner: vec2<f32>, cell: f32, n: f32, rel: vec2<f32>) -> f32 {
  let q = (rel - corner) / cell - 0.5;
  return min(min(q.x, q.y), min(n - 1.0 - q.x, n - 1.0 - q.y)) / (0.125 * n);
}
