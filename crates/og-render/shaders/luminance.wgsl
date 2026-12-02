// Auto exposure's fragment meter, where there is no compute
// (exposure_hist.wgsl's place), metering what it meters
// (exposure_meter.wgsl). `fs_meter` samples a 64x64 grid of 2x2 bilinear
// taps; a texel holds its mean log2 luminance times its weight in r and the
// weight in g, so the mean is r / g (fullscreen.wgsl `metered_log`): its
// place's weight (`meter_centre_weight`), and in `fs_meter_tonemapped`,
// for a frame whose lit image's alpha is the fraction of each pixel the
// tone curve takes (untonemapped sprites, a camera's background texture),
// that alpha: what is drawn as given never moves the exposure, and a frame
// of nothing else still meters it. `fs_meter_bins` sorts the grid into
// METER_BINS log2 luminance bins over eight slices of its rows (a texel
// each: the bin's mean log2 luminance and its weight), and
// `fs_meter_window` takes their mean over the window into the metered
// texel. Prepended by fullscreen.wgsl and exposure_meter.wgsl.
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var source_sampler: sampler;
// exposure_hist.wgsl's HistParams: flags, and x, y the window's low and
// high fractions, z the centre weight.
struct MeterParams {
  flags: vec4<f32>,
  window: vec4<f32>,
};
@group(0) @binding(2) var<uniform> meter: MeterParams;

// The bins `fs_meter_bins` sorts the grid into, from MIN_LOG_LUM to
// MAX_LOG_LUM, and the slices of its rows it sorts apart (its target's
// size, post/targets.rs `METER_TARGETS`).
const METER_BINS: i32 = 64;
const METER_SLICES: i32 = 8;

fn meter_texel(in: VsOut, tonemapped: bool) -> vec4<f32> {
  let texel = 1.0 / vec2<f32>(textureDimensions(source));
  var sum = vec2<f32>(0.0);
  for (var y = 0; y < 2; y++) {
    for (var x = 0; x < 2; x++) {
      let o = (vec2<f32>(f32(x), f32(y)) - 0.5) * texel * 4.0;
      let c = textureSampleLevel(source, source_sampler, in.uv + o, 0.0);
      let w = select(1.0, max(clamp(c.a, 0.0, 1.0), 1e-3), tonemapped);
      sum += vec2<f32>(log2(max(dot(c.rgb, LUMA), 1e-5)) * w, w);
    }
  }
  return vec4<f32>(sum * 0.25 * meter_centre_weight(in.uv, meter.window.z), 0.0, 1.0);
}

@fragment
fn fs_meter(in: VsOut) -> @location(0) vec4<f32> {
  return meter_texel(in, false);
}

@fragment
fn fs_meter_tonemapped(in: VsOut) -> @location(0) vec4<f32> {
  return meter_texel(in, true);
}

// Bin `pos.x` of the grid's rows in slice `pos.y`: its mean log2
// luminance and its weight.
@fragment
fn fs_meter_bins(in: VsOut) -> @location(0) vec4<f32> {
  let size = vec2<i32>(textureDimensions(source));
  let bin = i32(in.pos.x);
  let rows = max(size.y / METER_SLICES, 1);
  let first = i32(in.pos.y) * rows;
  var lw = 0.0;
  var w = 0.0;
  for (var y = first; y < min(first + rows, size.y); y++) {
    for (var x = 0; x < size.x; x++) {
      let t = textureLoad(source, vec2<i32>(x, y), 0).rg;
      if (t.g <= 0.0) { continue; }
      let l = t.r / t.g;
      let b = clamp(i32(floor((l - MIN_LOG_LUM) / LOG_RANGE * f32(METER_BINS))), 0, METER_BINS - 1);
      if (b == bin) {
        lw += t.r;
        w += t.g;
      }
    }
  }
  return vec4<f32>(lw / max(w, 1e-6), w, 0.0, 1.0);
}

// The bins' mean log2 luminance over the window (as (mean, 1), for
// `metered_log`).
@fragment
fn fs_meter_window(in: VsOut) -> @location(0) vec4<f32> {
  let size = vec2<i32>(textureDimensions(source));
  var total = 0.0;
  var all = 0.0;
  for (var b = 0; b < size.x; b++) {
    for (var s = 0; s < size.y; s++) {
      let t = textureLoad(source, vec2<i32>(b, s), 0).rg;
      total += t.g;
      all += t.r * t.g;
    }
  }
  if (total <= 0.0) { return vec4<f32>(MIN_LOG_LUM, 1.0, 0.0, 1.0); }
  let window = meter.window.xy;
  if (meter_window_whole(window)) { return vec4<f32>(all / total, 1.0, 0.0, 1.0); }
  var taken = 0.0;
  var weight = 0.0;
  var below = 0.0;
  for (var b = 0; b < size.x; b++) {
    var lw = 0.0;
    var w = 0.0;
    for (var s = 0; s < size.y; s++) {
      let t = textureLoad(source, vec2<i32>(b, s), 0).rg;
      lw += t.r * t.g;
      w += t.g;
    }
    let share = meter_window_share(below, w, total, window);
    taken += share * lw / max(w, 1e-6);
    weight += share;
    below += w;
  }
  return vec4<f32>(taken / max(weight, 1e-6), 1.0, 0.0, 1.0);
}
