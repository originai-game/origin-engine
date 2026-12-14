// One frame's root response, shared by all rows, both planes, the camera
// and the cascades. Keep both poses in f32 for the prepass velocity.
struct GrassPose {
  coverage: u32,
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

// Cache the flutter with the stem so every pass sees the local gust,
// including the spring settling after the global wind has stopped.
fn grass_sway(b: GrassBlade, face: vec2f, previous: bool) -> vec2f {
  let wind = grass.wind[u32(previous)];
  let lean = wind_lean(grass_wind_tex, wind, b.root.xz, previous, false) * grass.motion.x;
  let flutter = sway_leaf(length(lean), grass.shape.w, b.seed * 37.0, wind.time.x);
  return sway_stem(lean, b.clump, grass.motion.y, wind.time.x) + vec2f(face.y, -face.x) * (0.17 * flutter);
}

fn grass_pose(b: GrassBlade, lod: u32) -> GrassPose {
  var r: GrassPose;
  let kept = grass_kept(b, false);
  let last = grass_kept(b, true);
  let strip = grass_stands_for(lod);
  let keep = kept.share / strip;
  let tall = grass_height(b, kept.d, keep);
  // A new root or a change between strips and leaves has no matching silhouette.
  let old_keep = last.share / grass_stands_for(last.lod);
  let old_tall = select(0.0, grass_height(b, last.d, old_keep), b.rank < old_keep && strip == grass_stands_for(last.lod));
  // Keep both widening factors in the same cache word, independent of world units.
  let widest = grass.limits.x;
  r.coverage = pack2x16unorm(vec2f(grass_coverage(kept.share, widest), grass_coverage(last.share, widest)) / widest);
  // The lean at rest: along the blade's face by a share of `lean`, and
  // out from its clump's centre by `clump lean` (more at its rim).
  let face = vec2<f32>(sin(b.facing * 2.0 * PI), cos(b.facing * 2.0 * PI));
  let out = (grass.model * vec4<f32>(b.away.x, 0.0, b.away.y, 0.0)).xz;
  let out_len = length(out);
  let away = select(vec2<f32>(0.0), out / max(out_len, 1e-6) * min(out_len, 1.0), out_len > 1e-4);
  let rest = face * grass.motion.w * (0.3 + 0.7 * grass_random(b, 0x6cu)) + away * grass.canopy.z;
  let tr = vegetation_trample(grass_trample_tex, grass.trample, b.root, tall, grass.motion.z, false);
  let prev = vegetation_trample(grass_trample_tex, grass.trample, b.root, old_tall, grass.motion.z, true);
  let crushed = clamp(vec2f(tr.z, prev.z), vec2f(0.0), vec2f(1.0));
  let free = 1.0 - crushed;
  r.bend = clamp((rest + grass_sway(b, face, false)) * free.x + tr.xy, vec2<f32>(-1.0), vec2<f32>(1.0));
  r.previous_bend = clamp((rest + grass_sway(b, face, true)) * free.y + prev.xy, vec2<f32>(-1.0), vec2<f32>(1.0));
  r.height = vec2f(tall, old_tall) * (1.0 - 0.65 * crushed);
  return r;
}
