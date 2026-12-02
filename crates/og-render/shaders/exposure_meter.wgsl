// What auto exposure meters, alike in its compute histogram
// (exposure_hist.wgsl, exposure_hist_sg.wgsl) and its fragment fallback
// (luminance.wgsl), so a scene exposes the same on every host: the mean
// log2 luminance of the frame's pixels (from MIN_LOG_LUM, a luminance of
// 1e-5, to MAX_LOG_LUM, past any lit scene's), each weighted by its place
// (`meter_centre_weight`), over the part of their weight between the
// window's `low` and `high` fractions, darkest first
// (`meter_window_share`; PostEffects::exposure_meter). The whole window
// and no centre weight take every pixel alike.

const MIN_LOG_LUM: f32 = -16.609640474;
const MAX_LOG_LUM: f32 = 16.0;
const LOG_RANGE: f32 = MAX_LOG_LUM - MIN_LOG_LUM;

// The weight of the pixel at `uv` under a centre weight `centre`: 1 at the
// frame's middle, falling with the square of the distance to 1 - `centre`
// at the edges' midpoints and beyond (0: every pixel alike).
fn meter_centre_weight(uv: vec2<f32>, centre: f32) -> f32 {
  let d = (uv - 0.5) * 2.0;
  return 1.0 - centre * min(dot(d, d), 1.0);
}

// Whether `window` (x low, y high: fractions of the weight, darkest first)
// takes all of it.
fn meter_window_whole(window: vec2<f32>) -> bool {
  return window.x <= 0.0 && window.y >= 1.0;
}

// How much of a bin holding the weight from `below` to `below + w` of the
// frame's `total` lies inside `window`, its pixels taken as spread evenly
// through it.
fn meter_window_share(below: f32, w: f32, total: f32, window: vec2<f32>) -> f32 {
  return max(min(window.y * total, below + w) - max(window.x * total, below), 0.0);
}
