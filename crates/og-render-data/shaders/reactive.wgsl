// The reactive target as the temporal resolves read it (post/reactive.rs;
// TAA's module and FSR's): how little a pixel's history is trusted.
// `mask` is the target's texel (r: the share of the pixel a surface with
// no history of its own covers, g: the light such surfaces add or take
// away, luminance), `pixel_luma` the pixel's own luminance in the same
// light. The larger of the coverage and the light's share of the pixel
// (times `REACTIVE_LIGHT`), never quite 1 (AMD's guidance for FSR's
// reactive mask: 1 is for what has no history at all).

const REACTIVE_CAP: f32 = 0.9;

// How far added light, which draws over the jitter's samples as the scene
// does, gives up the history: at its full share a still beam or glow
// shows the jitter (a static additive strip over the dark flickered about
// ten times what it did with none), at none a moving one smears. Measured
// on fx-shrine's trails and showcase (16 to 24 frames, TAA).
const REACTIVE_LIGHT: f32 = 0.6;

fn reactivity(mask: vec2<f32>, pixel_luma: f32) -> f32 {
  let share = REACTIVE_LIGHT * max(mask.g, 0.0) / max(pixel_luma, 1e-4);
  return clamp(max(mask.r, share), 0.0, REACTIVE_CAP);
}

// Reversible Karis tonemap in YCoCg so HDR fireflies do not inflate the
// neighbourhood variance box during temporal clipping; `c` pre-exposed.
fn tonemap_ycocg(c: vec3<f32>) -> vec3<f32> {
  let yc = rgb_to_ycocg(max(c, vec3<f32>(0.0)));
  return yc / (1.0 + max(yc.x, 0.0));
}

fn untonemap_ycocg(yc: vec3<f32>) -> vec3<f32> {
  let inv = 1.0 / max(1.0 - yc.x, 1e-4);
  return max(ycocg_to_rgb(yc * inv), vec3<f32>(0.0));
}

// Blackman-Harris spatial window weight for squared distance `d2` (in scene
// pixels squared, support radius 1.5): smooth anti-aliased spatial fallback
// on disocclusion under TAA and TAAU without ringing.
fn blackman_harris(d2: f32) -> f32 {
  return exp(-2.29 * d2);
}

// Whether a surface whose colour moves by itself (material.wgsl
// `prepass_material`) shows something else than its history does, 0 to 1:
// this frame's reconstruction of the pixel (`seen`, its Blackman-Harris
// footprint) against the history around `uv` under the same kernel, as a
// share of the colours of the frame's box `lo` to `hi` and the history's.
// An edge that stands still is the same under both, whatever the jitter
// hits, and stays antialiased; `step` is a scene pixel in `history`'s texels,
// `scale` what brings its light to the frame's exposure.
fn colour_news(history: texture_2d<f32>, scale: f32, seen: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>, uv: vec2<f32>, step: vec2<f32>) -> f32 {
  let size = vec2<i32>(textureDimensions(history));
  let last = size - 1;
  let place = uv * vec2<f32>(size);
  let at = floor(place) + 0.5;
  var was = vec4<f32>(0.0);
  var least = lo;
  var most = hi;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let q = at + step * vec2<f32>(f32(x), f32(y));
      let h = tonemap_ycocg(textureLoad(history, clamp(vec2<i32>(floor(q)), vec2<i32>(0), last), 0).rgb * scale);
      let delta = (q - place) / step;
      was += vec4<f32>(h, 1.0) * blackman_harris(dot(delta, delta));
      least = min(least, h);
      most = max(most, h);
    }
  }
  return smoothstep(NEWS.x, NEWS.y, length(seen - was.xyz / was.w) / max(length(most - least), 0.05));
}
// (Under 0.2 the jitter alone made a still line flicker.)
const NEWS: vec2<f32> = vec2<f32>(0.25, 0.5);

// Whether the prepass marked its texel (view depth, material) as such a surface.
fn moving_colour(prepass: vec4<f32>) -> bool {
  return prepass.g >= 16777216.0;
}

// Most of such a surface shows what it did: only where one texel of its
// history, `was`, differs is the history around it read.
fn may_be_news(seen: vec3<f32>, was: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>) -> bool {
  return length(seen - was) > 0.5 * NEWS.x * max(length(max(hi, was) - min(lo, was)), 0.05);
}
