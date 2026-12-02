// og.Grass on the ground under and past its blades (grass.rs, after
// bevy_grass's far.wesl), for the lit passes (terrain_lit.wgsl) and the
// stamps' foot (terrain_stamp.wgsl). After grass_common.wgsl.

// The presence of layer `layer` at a point (world `p`, normal `n`,
// control channels `c`), as og.Grass places its blades by it
// (grass_generate.wgsl grass_layer_weight): its weight's lead over the
// strongest other layer's, 0 from 0.45 behind it, 1 from 0.25 ahead.
fn grass_layer_share(p: vec3<f32>, n: vec3<f32>, c: array<vec4<f32>, 4>, layer: u32) -> f32 {
  let count = min(u32(terrain.origin.w), 16u);
  let angle = degrees(acos(clamp(n.y, -1.0, 1.0)));
  let altitude = p.y - terrain.origin.y;
  var sum = 0.0;
  var mine = 0.0;
  var other = 0.0;
  for (var i = 0u; i < count; i++) {
    let slope = terrain.layers[i].slope;
    let alt = terrain.layers[i].altitude;
    let w = c[i / 4u][i % 4u] * band(angle, slope.x, slope.y, slope.z) * band(altitude, alt.x, alt.y, alt.z);
    sum += w;
    if (i == layer) { mine = w; } else { other = max(other, w); }
  }
  if (sum < 1e-4) { return select(0.0, 1.0, layer == 0u); }
  if (layer >= count) { return 0.0; }
  return smoothstep(-0.45, 0.25, (mine - other) / sum);
}

// og.Grass on the ground under and past its blades (grass.rs, after
// bevy_grass's far.wesl): where its layer shows, the ground takes what
// the field's blades show on average from where it is seen
// (grass_common.wgsl grass_mean: their colour as deep as the eye sees
// into them, the sun and sky their canopy leaves), from `fade.x` on,
// whole from `fade.y`, so the gaps between blades and the ground past
// them read as the same field and there is no seam where the blades thin
// out to nothing; per clump, patch and dry clump as the blades are, with
// the grain of their tufts while a pixel resolves it, paler where a gust
// presses it down.
// Whether a pipeline has og.Grass's far field on the ground
// (pipeline_features.rs).
override OG_GRASS: bool = true;

struct GrassFar {
  albedo: vec3<f32>,
  // The shares of the sun's and the sky's light it takes (terrain_shade).
  light: vec2<f32>,
  // The sunlight its backlit blades scatter to the eye, for the sun's own.
  through: vec3<f32>,
};

// `footprint`: how far a pixel reaches across the ground here (m).
fn grass_far(albedo: vec3<f32>, p: vec3<f32>, local: vec3<f32>, n: vec3<f32>, c: array<vec4<f32>, 4>, footprint: f32) -> GrassFar {
  var o: GrassFar;
  o.albedo = albedo;
  o.light = vec2<f32>(1.0);
  o.through = vec3<f32>(0.0);
  if (!OG_GRASS) { return o; }
  let g = terrain.grass;
  if (g.color.w < 0.0) { return o; }
  let amount = smoothstep(g.fade.x, g.fade.y, distance(p, frame.view_pos.xyz)) * g.fade.w * grass_layer_share(p, n, c, u32(g.color.w));
  if (amount <= 0.0) { return o; }
  let at = p.xz + frame.origin.xz;
  let v = toward_eye(p);
  let m = grass_mean(g.canopy.x, g.canopy.y, g.canopy.w, n, v, normalize(frame.light_dir.xyz));
  // Tufts of a few blades: lit tips beside the shade between them.
  let tuft = g.canopy.z * 2.0;
  let tq = at / tuft;
  let grain = (0.65 * wind_noise(vec2<f32>(tq.x * 0.8 - tq.y * 0.6, tq.x * 0.6 + tq.y * 0.8)) + 0.35 * wind_noise(tq * 2.3 + vec2<f32>(17.0, 53.0)) - 0.5) * (1.0 - smoothstep(0.5, 2.0, footprint / tuft));
  let t = clamp(m.t + 0.6 * grain, 0.0, 1.0);
  let clump = grass_clump_far(local.xz - terrain_min(), g.clump.x, u32(g.clump.w), grass_dry_share(at, g.clump.z), footprint + m.reach);
  // grass_blade.wgsl grass_color, without a blade's own variation.
  let variation = g.clump.y;
  let shade = mix(1.0 - 0.35 * variation, 1.0 + 0.25 * variation, clump.x);
  var col = grass_mean_color(g.root.rgb, g.color.rgb, t) * shade;
  let pq = at / max(g.root.w, 0.1);
  let patch_noise = wind_noise(vec2<f32>(pq.x * 0.83 - pq.y * 0.56, pq.x * 0.56 + pq.y * 0.83) + vec2<f32>(91.0, 47.0));
  col *= mix(1.0, mix(0.85, 1.12, patch_noise), variation);
  let dry = g.dry.rgb * shade * mix(0.6, 1.0, pow(t, 0.7));
  col = mix(col, dry, clamp(max(clump.y * 0.75, g.clump.z * smoothstep(0.45, 1.0, t)), 0.0, 1.0));
  o.albedo = mix(albedo, col * grass_gust_sheen(g.wind, at, g.fade.z), amount);
  o.light = mix(vec2<f32>(1.0), vec2<f32>(m.sun, m.sky) * (1.0 + 0.8 * grain), amount);
  // Tinted through the blade as grass.wgsl's forward lobe is.
  o.through = pow(max(col, vec3<f32>(1e-4)), vec3<f32>(0.85)) * m.through * amount;
  return o;
}
