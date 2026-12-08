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
