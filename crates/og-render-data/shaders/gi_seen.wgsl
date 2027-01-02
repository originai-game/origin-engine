// The irradiance field's light where the eye sees a surface, past the field
// too; after gi_sample.wgsl and sky_sh.wgsl.

// What lies past the field nearer than this (m) is taken for the same place
// as the air before it. Farther is outdoors.
const GI_ROUND: f32 = 128.0;

// How open the sky stands over the point of the field's gather `s`: the
// field's light from overhead over the sky's (`intensity` the environment's),
// both to the first order, the sky's without the ground it is drawn with.
fn gi_open_over(s: GiSample, intensity: f32) -> f32 {
  let up = vec3<f32>(0.0, 1.0, 0.0);
  let sky = dot(sky_mean() + sky_linear(up) - sky_below(1.0), LUMA) * intensity;
  return saturate(dot(gi_eval(s, up), LUMA) / max(sky, 1e-20));
}

// How much of a surface at `p` the widest cascade holds (x), and how far
// along `eye` (towards the eye, `far` metres off) it holds it whole (y).
fn gi_reach(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, eye: vec3<f32>, far: f32) -> vec2<f32> {
  let head = probe_data.v[GI_HEADER_AT];
  let entries = min(u32(head.x), GI_ENTRIES);
  let regions = u32(probe_data.v[GI_HEADER_AT + 1u].x);
  for (var c = 0u; c < entries; c++) {
    let e = gi_entry(c, c < regions || c + 1u == entries, p, n, v);
    if (e.edge >= 1.0) { return vec2<f32>(1.0, 0.0); }
    if (c + 1u < entries || c < regions) { continue; }
    // Where the line to the eye enters the cascade, its outer cell left out.
    let low = vec3<f32>(1.0) - e.g;
    let high = e.r1.xyz - 2.0 - e.g;
    let cells = max(max(low, -high), vec3<f32>(0.0)) / max(abs(eye), vec3<f32>(1e-5));
    return vec2<f32>(e.edge, min(max(cells.x, max(cells.y, cells.z)) * e.r0.w, far));
  }
  return vec2<f32>(1.0, 0.0);
}

// gi_gather for a surface the eye sees from `far` metres along `eye`. Past the
// field the caller takes the whole sky, which the far end of a passage under
// the ground must not: nothing stands between it and the last air the field
// knows on the way to the eye, so where that lies under a roof the surface
// does too, and takes the light there. In the open the sky's stays.
fn gi_gather_seen(p: vec3<f32>, n: vec3<f32>, v: vec3<f32>, open: f32, eye: vec3<f32>, far: f32, intensity: f32) -> GiSample {
  let reach = gi_reach(p, n, v, eye, far);
  var s = gi_gather(p + eye * reach.y, n, v, max(open - reach.y, 0.0), true);
  if (reach.x >= 1.0 || s.w <= 0.0) { return s; }
  let roofed = 1.0 - smoothstep(0.1, 0.3, gi_open_over(s, intensity));
  // (Whole: a room's capture point may itself stand where the field fades out.)
  s.w = max(s.w * reach.x, roofed * (1.0 - smoothstep(0.75 * GI_ROUND, GI_ROUND, far)));
  return s;
}
