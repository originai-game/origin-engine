// The weather on the ground (after terrain_layers.wgsl, with
// weather_surface.wgsl): how the layers' relief takes standing water and
// lying snow or sand, and the tracks og.CoverPushers leave in it. Read by
// the lit passes (terrain_lit.wgsl) and their stamps (terrain_stamp.wgsl).

// Group 3 is the lit passes' effect group (fx.wgsl: the screen AO, the
// decals), then the trample map (trample.rs; trample_read.wgsl), read-only
// storage, the stage's sixteen texture slots being taken, and its grid
// (`Trample::grid`): its min corner (x, z from the frame's origin), cell
// and cells a side (0: none).
@group(3) @binding(7) var trample_map: texture_storage_2d<rgba32float, read>;
@group(3) @binding(8) var<uniform> trample_grid: vec4<f32>;

// The weather's cavity for a layers' height: the relief's crests and
// hollows, kept off the extremes (as weather_surface.wgsl weather_cavity). The
// weather reads the height back from it on the ground (weather_surface_at,
// its flood level).
fn terrain_cavity(height: f32) -> f32 {
  return 0.15 + 0.7 * height;
}

// Seconds a track in lying snow or sand takes to fill in again.
const TRACK_FILLS: f32 = 240.0;

// The track og.CoverPushers leave in what lies on the ground at `p`
// (frame coordinates), `lying` how much snow or sand covers it
// (weather_surface.wgsl): xy how its sides lean the normal (x, z: in,
// against the push, steepest halfway down and steeper in deeper snow), z
// how far it is packed down (0..1). A pusher passing above the cover
// leaves none. Drawn by the lit pass only: the prepass and the shadows
// keep the untrodden surface.
fn ground_track(p: vec3<f32>, lying: f32) -> vec3<f32> {
  let t = trample_tap(trample_grid, p.xz);
  if (!t.ok) { return vec3<f32>(0.0); }
  let depth = max(frame.weather_depth.x, 0.05);
  let tr = trample_blend(
    textureLoad(trample_map, t.i),
    textureLoad(trample_map, vec2<i32>(t.j.x, t.i.y)),
    textureLoad(trample_map, vec2<i32>(t.i.x, t.j.y)),
    textureLoad(trample_map, t.j),
    t.f, p.y + depth + 0.1, TRACK_FILLS);
  let side = -tr.xy * (1.0 - tr.z) * clamp(16.0 * depth, 1.0, 3.0);
  return vec3<f32>(side, tr.z) * lying;
}

// Whether the weather lays anything on the ground this frame (never in a
// pipeline without the weather's code, OG_WEATHER).
fn weather_active() -> bool {
  return OG_WEATHER && max(max(max(frame.weather.x, frame.weather.y), frame.weather.z), frame.weather_dust.w) > 0.0;
}
