
// ── Weathered stamps ────────────────────────────────────────────────────
// What a stamp that has weathered (terrain/mod.rs StampAged) adds to
// terrain_stamp.wgsl, in a module of its own: the ground and a stamp without
// it have no code of it. Its vertices carry how wet each is with what seeps
// out of the rock, how stained, bleached and overgrown (og_worldgen's
// ageing.rs); where each change shows is cut here, by the pixel.

// The water that seeps out of the rock at this fragment, weather or none, 0
// to 1. The weather's wetting reads it (shading.rs AGED_HOOKS).
var<private> weather_seep: f32 = 0.0;
// How far a film of it runs over the rock there: in runs, over rock that is
// soaked all the way across.
var<private> weather_film: f32 = 0.0;

// Where a change `done` so far has taken hold: in patches that grow and
// meet, each place once `takes` of it is done.
fn stamp_patch(done: f32, takes: f32) -> f32 {
  return smoothstep(takes - 0.15, takes + 0.15, done) * smoothstep(0.0, 0.05, done);
}

// The noise of what water leaves as it runs down: narrow and long.
// `footprint`: metres a pixel covers, by the patches' size.
fn stamp_runs(q: vec3<f32>, footprint: f32) -> f32 {
  return mix(0.5, value_noise3(q * vec3<f32>(3.1, 0.35, 3.1), 71u), 1.0 - smoothstep(0.1, 0.35, footprint));
}

// How wet the rock is here of the `seep` its vertices carry, and how far a
// film runs over it. It soaks into the rock and spreads, so what it wets is
// one dark sheet with an uneven edge, however little of it shines.
fn stamp_seep(seep: f32, local: vec3<f32>, footprint: f32) {
  weather_seep = 0.0;
  weather_film = 0.0;
  if (seep <= 0.0) { return; }
  let q = local / stamp.fade.w;
  let edge = 0.16 + 0.3 * mix(value_noise3(q * vec3<f32>(1.3, 0.3, 1.3), 74u), stamp_runs(q + 17.0, footprint), 0.4);
  weather_seep = smoothstep(edge - 0.12, edge + 0.16, seep);
  weather_film = stamp_patch(seep, 0.1 + 0.8 * stamp_runs(q + 17.0, footprint));
}

fn stamp_age(look: TerrainLook, aged: vec4<f32>, local: vec3<f32>, up: f32, footprint: f32) -> TerrainLook {
  var o = look;
  let part = stamp.stain.w;
  let q = local / stamp.fade.w;
  let fine = 1.0 - smoothstep(0.1, 0.35, footprint);
  let broad = value_noise3(q, 72u);
  let small = mix(0.5, value_noise3(q * 3.7, 73u), fine);
  let stain = stamp_patch(aged.y, 0.1 + 0.8 * mix(broad, stamp_runs(q, footprint), 0.65));
  let fade = stamp_patch(aged.z, 0.1 + 0.8 * broad);
  // Moss starts in the rock's hollows and on what lies level.
  let hold = 0.3 * (look.height - 0.5) - 0.25 * max(up, 0.0);
  let moss = stamp_patch(aged.w, clamp(0.1 + 0.8 * mix(1.0 - broad, small, 0.5) + hold, 0.05, 0.95));
  // What comes later lies over what came before.
  o.albedo *= mix(vec3<f32>(1.0), stamp.fade.rgb, mix(aged.z, fade, part));
  o.albedo = mix(o.albedo, look.albedo * stamp.stain.rgb, mix(aged.y, stain, part));
  let grown = mix(aged.w, moss, part);
  o.albedo = mix(o.albedo, look.albedo * stamp.moss.rgb, grown);
  o.roughness = mix(o.roughness, max(o.roughness, 0.95), grown);
  return o;
}
