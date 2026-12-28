// One frame's root response, shared by all rows, both planes, the camera
// and the cascades. Keep both poses in f32 for the prepass velocity.
struct GrassPose {
  coverage: u32,
  height: vec2f,
  bend: vec2f,
  previous_bend: vec2f,
  tones: vec3f,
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
  // Keep the full forked silhouette even above the field. Sink only the
  // sparse end of the strip band, together with its cast shadows.
  let fade = smoothstep(grass.lod.y, grass.lod.w, d);
  return b.height * grass.shape.x * grass_emerge(b.rank, keep) * (1.0 - fade);
}

// The first `capacity` survivors have seven pose words and a colour word.
// Beyond that prefix only indices are stored, even if every blade survives.
fn grass_list_offset(i: u32, capacity: u32) -> u32 {
  return i + min(i, capacity) * 8u;
}

// Use the same flow as the stem, before its individual flutter. In the
// analytic field this excess lay is strength times the signed gust.
fn grass_tones(b: GrassBlade, flow: vec2f) -> vec3f {
  let at = b.root.xz + grass.wind[0].time.zw;
  var tone = vec3f(0.0);
  if (grass.variation.x > 0.0) {
    tone.x = patch_tone(at, grass.variation.z, grass.variation.x);
    // The mottles a metre across and under are the blades themselves.
    if (grass.history.z > 0.5) { tone.x *= sward_tone(sward_at(at, 0.65).x, grass.variation.x); }
    tone.x = clamp(tone.x - 1.0, -1.0, 1.0);
  }
  if (grass.variation.y > 0.0) { tone.y = grass_dryness(at, grass.variation.y, b.clump); }
  tone.z = clamp(length(flow) - grass.wind[0].dir.z, -1.0, 1.0);
  return tone;
}

// Cache the flutter with the stem so every pass sees the local gust,
// including the spring settling after the global wind has stopped.
fn grass_sway(b: GrassBlade, face: vec2f, flow: vec2f, time: f32) -> vec2f {
  // Longer stems catch more of the passing front above the sheltered
  // roots. Use the stand height, not the distance or trample fade.
  let lean = flow * grass.motion.x * (0.85 + 0.85 * b.canopy);
  let flutter = sway_leaf(length(lean), grass.shape.w, 2.0 * PI * b.clump + b.seed * 2.0, time);
  return sway_stem(lean, b.clump, grass.motion.y, time) + vec2f(face.y, -face.x) * (0.12 * flutter);
}

fn grass_wind(slot: u32) -> WindField {
  let f = &grass.wind[slot];
  return WindField((*f).dir, (*f).travel, (*f).time, (*f).grid, (*f).grid_outer);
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
  let away = select(vec2<f32>(0.0), out / max(out_len, 1e-6) * min(out_len, 1.0), out_len > 1e-4 && !grass_lies(grass.motion.w));
  let rest = face * grass.motion.w * (0.3 + 0.7 * grass_random(b, 0x6cu)) + away * grass.canopy.z;
  let tr = vegetation_trample(grass_trample_tex, grass.trample, b.root, tall, grass.motion.z, false);
  let prev = vegetation_trample(grass_trample_tex, grass.trample, b.root, old_tall, grass.motion.z, true);
  let crushed = clamp(vec2f(tr.z, prev.z), vec2f(0.0), vec2f(1.0));
  let free = 1.0 - crushed;
  let flow = wind_lean(grass_wind_tex, grass_wind(0u), b.root.xz, false, false);
  let last_flow = wind_lean(grass_wind_tex, grass_wind(1u), b.root.xz, true, false);
  r.tones = grass_tones(b, flow);
  let furthest = max(grass.motion.w, 1.0);
  r.bend = clamp((rest + grass_sway(b, face, flow, grass.wind[0].time.x)) * free.x + tr.xy, vec2<f32>(-furthest), vec2<f32>(furthest));
  r.previous_bend = clamp((rest + grass_sway(b, face, last_flow, grass.wind[1].time.x)) * free.y + prev.xy, vec2<f32>(-furthest), vec2<f32>(furthest));
  r.height = vec2f(tall, old_tall) * (1.0 - 0.65 * crushed);
  return r;
}
