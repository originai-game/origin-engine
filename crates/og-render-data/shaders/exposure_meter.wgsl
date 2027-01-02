// What auto exposure meters, alike in its compute histogram
// (exposure_hist.wgsl, exposure_hist_sg.wgsl) and its fragment fallback
// (luminance.wgsl), so a scene exposes the same on every host: the log2
// of the mean luminance of the frame's pixels (sorted by their log2
// luminance, from MIN_LOG_LUM, a luminance of 1e-5, to MAX_LOG_LUM, past
// any lit scene's), each weighted by its place (`meter_centre_weight`),
// over the part of their weight between the window's `low` and `high`
// fractions, darkest first (`meter_window_share`;
// PostEffects::exposure_meter). The whole window and no centre weight take
// every pixel alike.
//
// The mean of the luminance, not of its logarithm: it is the light the
// frame sends the eye, which is what the eye adapts to (Moon and Spencer,
// "The Visual Effect of Non-Uniform Surrounds", 1945: the adapting
// luminance is a weighted mean of the field's luminance; the pupil follows
// the flux at the cornea, Watson and Yellott 2012), and the incident
// meter's own quantity (an illuminance is a mean of luminance:
// exposure.wgsl mixes the two). A mean of logarithms counts the pixels,
// not their light: a dark hall with a few lamps and their glints on its
// floor meters as a dark scene to open up, its floor shown grey and all
// that is lit white.

const MIN_LOG_LUM: f32 = -16.609640474;
const MAX_LOG_LUM: f32 = 16.0;
const LOG_RANGE: f32 = MAX_LOG_LUM - MIN_LOG_LUM;

struct HistParams {
  flags: vec4<f32>,  // x: what alpha is times to be the tone-mapped fraction (0: none)
  window: vec4<f32>, // low, high, centre weight
};

// One vote per source texel, never a filtered sample. A non-finite
// pixel has no vote (not even a vote in the darkest bin).
fn meter_vote(c: vec4<f32>, px: vec2<u32>, size: vec2<u32>, params: HistParams) -> vec2<u32> {
  if (!(finite(c.x) && finite(c.y) && finite(c.z) && finite(c.w))) { return vec2<u32>(0); }
  let a = select(4.0, round(clamp(c.a * params.flags.x, 0.0, 1.0) * 4.0), params.flags.x > 0.5);
  let uv = (vec2<f32>(px) + 0.5) / vec2<f32>(size);
  let w = round(a * 4.0 * meter_centre_weight(uv, params.window.z));
  let lum = dot(max(c.rgb, vec3<f32>(0.0)), LUMA);
  let t = clamp((log2(max(lum, 1e-5)) - MIN_LOG_LUM) / LOG_RANGE, 0.0, 1.0);
  // A flat area otherwise jumps a whole bin (~0.128 EV) as the frame's
  // pre-exposure moves it across a midpoint. Distribute its votes between
  // adjacent bins in linear light, using the same fixed screen pattern on
  // both paths: still one integer vote per pixel, no temporal noise.
  let bin = t * 255.0;
  let step_ev = LOG_RANGE / 255.0;
  let upper = (exp2(fract(bin) * step_ev) - 1.0) / (exp2(step_ev) - 1.0);
  return vec2<u32>(u32(bin) + select(0u, 1u, ign(vec2<f32>(px)) < upper), u32(w));
}

fn meter_light(bin: u32) -> f32 { return exp2(MIN_LOG_LUM + (f32(bin) / 255.0) * LOG_RANGE); }

fn meter_result(sum: vec2<f32>) -> vec4<f32> {
  var avg = MIN_LOG_LUM;
  if (sum.y > 0.0) { avg = log2(sum.x / sum.y); }
  return vec4<f32>(avg, 1.0, 0.0, 1.0);
}

// Each pass reads its bins in place. Copying 256 shared values into a
// function array made the cold NVIDIA compiler spend seconds on this loop.
fn meter_reduce(window: vec2<f32>) -> vec4<f32> {
  var total = 0.0;
  for (var i = 0u; i < 256u; i++) { total += meter_bin(i); }
  var below = 0.0;
  var sum = vec2<f32>(0.0);
  for (var i = 0u; i < 256u; i++) {
    let w = meter_bin(i);
    let share = select(meter_window_share(below, w, total, window), w, meter_window_whole(window));
    sum += share * vec2<f32>(meter_light(i), 1.0);
    below += w;
  }
  return meter_result(sum);
}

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
