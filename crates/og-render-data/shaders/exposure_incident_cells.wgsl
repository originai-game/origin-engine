// The incident meter's samples (exposure_incident.wgsl) summed by cell, so
// that the passes of one texel that read them (fullscreen.wgsl
// `incident_log`) read a few dozen texels and not every sample in turn.
// Prepended by fullscreen.wgsl.
@group(0) @binding(0) var samples: texture_2d<f32>;

// x: the sum of the log2 of the white luminance of the samples that hit a
// surface, or without one the log2 of the dome's; y: the sum of every
// sample's upper bound; z: how many hit; w: how many are valid.
@fragment
fn fs_incident_cells(@builtin(position) frag: vec4<f32>) -> @location(0) vec4<f32> {
  let start = vec2<i32>(frag.xy) * CELL;
  var sum = vec4<f32>(0.0);
  for (var y = 0; y < CELL; y++) {
    for (var x = 0; x < CELL; x++) {
      let t = textureLoad(samples, start + vec2<i32>(x, y), 0).rg;
      if (!finite(t.x) || !finite(t.y) || t.y < 0.0) { continue; }
      // Each card sets an exposure in stops. Their mean gives equal
      // weight to a card one stop above and one stop below the target.
      // The independent frame meter still measures the image itself.
      let hit = t.x >= 0.0;
      sum += vec4<f32>(select(0.0, log2(max(t.x, 1e-12)), hit), t.y, f32(hit), 1.0);
    }
  }
  if (sum.z == 0.0) {
    // The frame's first sample holds the dome's light when it misses.
    let dome = finite_or(-textureLoad(samples, start, 0).r, 1.0);
    sum.x = log2(max(dome, 1e-12));
  }
  return sum;
}
