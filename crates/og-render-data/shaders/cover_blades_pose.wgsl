// One frame's root response, shared by all rows, both planes, the camera
// and the cascades. Keep both poses in f32 for the prepass velocity.
struct GrassPose {
  width: f32,
  height: vec2f,
  bend: vec2f,
  previous_bend: vec2f,
};

fn grass_coverage(falloff: f32, widest: f32) -> f32 {
  return min(1.0 / sqrt(max(falloff, 1.0 / (widest * widest))), widest);
}

// Shrink before dropping a blade, closing the band when all are kept.
fn grass_emerge(rank: f32, keep: f32) -> f32 {
  let band = min(0.2 * keep, 1.0 - keep);
  if (band <= 1e-6) { return 1.0; }
  return smoothstep(0.0, 1.0, (keep - rank) / band);
}

fn grass_height(b: GrassBlade, d: f32, keep: f32) -> f32 {
  // Over the last fade the survivors also shorten, so the field's edge
  // sinks into the ground's colour rather than ending on a line.
  let edge = grass.lod.w * grass.lod_density.w;
  return b.height * grass.shape.x * grass_emerge(b.rank, keep)
    * (1.0 - 0.6 * clamp((d - edge) / max(grass.lod.w - edge, 1e-4), 0.0, 1.0));
}

// The first `capacity` survivors have seven pose words and a colour word.
// Beyond that prefix only indices are stored, even if every blade survives.
fn grass_list_offset(i: u32, capacity: u32) -> u32 {
  return i + min(i, capacity) * 8u;
}

// Sample the four noise fields once per root, not per row, side and shoot.
// Signed patch contrast and gust have an exact zero, even in still air.
fn grass_tones(b: GrassBlade) -> vec3f {
  let wind = grass.wind[0];
  let at = b.root.xz + wind.time.zw;
  var tone = vec3f(0.0);
  if (grass.variation.x > 0.0) { tone.x = patch_tone(at, grass.variation.z, grass.variation.x) - 1.0; }
  if (grass.variation.y > 0.0) { tone.y = grass_dryness(at, grass.variation.y, b.clump); }
  if (wind.dir.w > 0.0) { tone.z = wind.dir.w * wind_gust_share(wind, at); }
  return tone;
}

fn grass_pose(b: GrassBlade, lod: u32) -> GrassPose {
  var r: GrassPose;
  let kept = grass_kept(b);
  let strip = grass_stands_for(lod);
  let keep = kept.share / strip;
  let tall = grass_height(b, kept.d, keep);
  r.width = b.width * GRASS_WIDTH_RANGE * grass.shape.y * grass_coverage(keep * strip, grass.limits.x) * strip;
  // The lean at rest: along the blade's face by a share of `lean`, and
  // out from its clump's centre by `clump lean` (more at its rim).
  let face = vec2<f32>(sin(b.facing * 2.0 * PI), cos(b.facing * 2.0 * PI));
  let out = (grass.model * vec4<f32>(b.away.x, 0.0, b.away.y, 0.0)).xz;
  let out_len = length(out);
  let away = select(vec2<f32>(0.0), out / max(out_len, 1e-6) * min(out_len, 1.0), out_len > 1e-4);
  let rest = face * grass.motion.w * (0.3 + 0.7 * grass_random(b, 0x6cu)) + away * grass.canopy.z;
  let lean = wind_lean(grass_wind_tex, grass.wind[0], b.root.xz).xy * grass.motion.x;
  let previous = wind_lean(grass_wind_tex, grass.wind[1], b.root.xz).zw * grass.motion.x;
  let tr = vegetation_trample(grass_trample_tex, grass.trample, b.root, tall, grass.motion.z, false);
  let prev = vegetation_trample(grass_trample_tex, grass.trample, b.root, tall, grass.motion.z, true);
  let crushed = clamp(vec2f(tr.z, prev.z), vec2f(0.0), vec2f(1.0));
  let free = 1.0 - crushed;
  r.bend = clamp((rest + sway_stem(lean, b.clump, grass.motion.y, grass.wind[0].time.x)) * free.x + tr.xy, vec2<f32>(-1.0), vec2<f32>(1.0));
  r.previous_bend = clamp((rest + sway_stem(previous, b.clump, grass.motion.y, grass.wind[1].time.x)) * free.y + prev.xy, vec2<f32>(-1.0), vec2<f32>(1.0));
  r.height = tall * (1.0 - 0.65 * crushed);
  return r;
}
