// What the UI's modules share (og_render_data::ui::UI_COMMON_WGSL): the
// overlay's (overlay.wgsl) and the UI materials' (ui_material.wgsl). sRGB's
// transfer on clamped colour, and text ink's coverage.

const TAU: f32 = 6.28318531;

fn encode(c: vec3<f32>) -> vec3<f32> {
  let x = clamp(c, vec3<f32>(0.0), vec3<f32>(1.0));
  let lo = x * 12.92;
  let hi = 1.055 * pow(x, vec3<f32>(1.0 / 2.4)) - 0.055;
  return select(hi, lo, x <= vec3<f32>(0.0031308));
}

fn decode(c: vec3<f32>) -> vec3<f32> {
  let lo = c / 12.92;
  let hi = pow((c + 0.055) / 1.055, vec3<f32>(2.4));
  return select(hi, lo, c <= vec3<f32>(0.04045));
}

// A mask's fraction `m` restated for linear-light blending of a
// colour `rgb`: the alpha drawing the luminance CSS's sRGB blend draws
// with `m` over the colour's opposite (sRGB 1 − its own: white under a
// dark scrim, black under light text), the ground a fade shows against.
// Dark content is close to exact over any ground; mid grey has no
// contrast to fade and keeps `m`. Applying `m` directly fades in linear
// light, where a dark scrim barely darkens until the mask is nearly
// whole and light text stays bright until its very edge: either fade
// reads as a line, not a fade.
fn mask_weight(m: f32, rgb: vec3<f32>) -> f32 {
  let lc = dot(rgb, vec3<f32>(0.2126, 0.7152, 0.0722));
  let cs = encode(vec3<f32>(lc)).x;
  let gs = 1.0 - cs;
  let lg = decode(vec3<f32>(gs)).x;
  if (abs(lc - lg) < 1e-3) {
    return m;
  }
  let drawn = decode(vec3<f32>(mix(gs, cs, m))).x;
  return clamp((drawn - lg) / (lc - lg), 0.0, 1.0);
}

// A text fill's coverage for its ink `rgb`: never less than `fill`,
// raised toward the coverage CSS's sRGB blend shows for dark ink
// (mask_weight). Linear-light coverage thins dark strokes on a light
// ground (a 14 px label on a light primary reads pale grey, though its
// ink is near black) and fattens light ones on a dark ground; only the
// first is a loss of legibility, so light ink keeps its coverage.
fn ink_cover(fill: f32, rgb: vec3<f32>) -> f32 {
  return max(fill, mask_weight(fill, rgb));
}
