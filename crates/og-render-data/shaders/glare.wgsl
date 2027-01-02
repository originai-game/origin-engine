// The day seen from under a roof. An eye in a room looks at its walls and
// out of its window by turns and adapts to each; one exposure for the frame
// shows either the room or the day. So where the day stands far over the
// frame's exposure, what is brighter than the glare's start is brought down
// to a little over the room: the light about it (`glare_tex`, post.wgsl
// `fs_glare`) by all of that, its own difference from that light hardly, as
// local exposure does. After fullscreen.wgsl, in the modules that expose the
// lit image (post.wgsl, bloom_spd.wgsl).

// How far from the light about it a pixel keeps its difference (stops).
const GLARE_DETAIL: f32 = 1.5;

// x: the log2 exposed luminance the glare starts at, y: what is left of each
// stop past it (1: no glare; exposure.wgsl `glare`).
fn glare_row(e: vec4<f32>, luminance: texture_2d<f32>) -> vec2<f32> {
  if (e.y < 0.5) { return vec2<f32>(0.0, 1.0); }
  return textureLoad(luminance, vec2<i32>(1, 0), 0).xy;
}

fn glare_log(c: vec3<f32>) -> f32 {
  return log2(clamp(finite_pos(luma(c)), 1e-6, FP16_MAX));
}

// What the exposed colour `c` at `uv` is multiplied by: 1 up to the start,
// so the room is untouched, and falling slower than `c` rises whatever the
// light about it, so a brighter pixel is never drawn darker.
fn glare_gain(c: vec3<f32>, uv: vec2<f32>, e: vec4<f32>, luminance: texture_2d<f32>) -> f32 {
  let row = glare_row(e, luminance);
  if (row.y >= 1.0) { return 1.0; }
  let past = glare_log(c) - row.x;
  if (past <= 0.0) { return 1.0; }
  let about = textureSampleLevel(glare_tex, linear_sampler, uv, 0.0).xy;
  let mean = select(past, about.x / max(about.y, 1e-6) - row.x, about.y > 1e-4);
  let detail = min(GLARE_DETAIL, past * row.y / (1.0 - row.y));
  let base = clamp(mean, past - GLARE_DETAIL, past + detail);
  return exp2((row.y - 1.0) * max(base, 0.0));
}
