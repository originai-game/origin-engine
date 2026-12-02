// The fullscreen triangle every post pass draws. Prepended to the post shaders.
struct VsOut { @builtin(position) pos: vec4<f32>, @location(0) uv: vec2<f32> };

@vertex
fn vs(@builtin(vertex_index) i: u32) -> VsOut {
  var o: VsOut;
  o.pos = fullscreen_clip(i);
  o.uv = vec2<f32>(o.pos.x * 0.5 + 0.5, 0.5 - o.pos.y * 0.5);
  return o;
}

// A linear read of `t` at `uv`, exact where `uv` is one of its texel
// centres: there the filter's answer is that texel, so it is loaded. A
// centre is rarely representable ((x + 0.5) / width), and a filter rounds
// it onto its weight grid as it likes: PowerVR (Pixel 10) leaks 1/256 of
// the neighbour, so a 1:1 read through a linear sample was not a copy
// (tests/evidence/compat/android/filter-precision). A read between
// centres (a scaled or offset one) is filtered as before.
fn sample_exact(t: texture_2d<f32>, s: sampler, uv: vec2<f32>) -> vec4<f32> {
  let size = vec2<f32>(textureDimensions(t));
  let texel = uv * size - 0.5;
  let centre = round(texel);
  if (all(abs(texel - centre) < vec2<f32>(1.0 / 1024.0)) && all(centre >= vec2<f32>(0.0)) && all(centre < size)) {
    return textureLoad(t, vec2<i32>(centre), 0);
  }
  return textureSampleLevel(t, s, uv, 0.0);
}

// How a pass that draws into the frame's output writes it, set per pipeline
// (post/mod.rs `OutputEncode`): OUTPUT_ENCODE, the sRGB curve in the shader
// (an 8-bit target the hardware does not encode: web canvases);
// OUTPUT_DITHER, an 8-bit target, dithered by one step (`to_output`). Both
// false: linear as it is (a float target, or the post chain's own between
// its passes).
override OUTPUT_ENCODE: bool = false;
override OUTPUT_DITHER: bool = false;

// One step of an 8-bit target's triangular dither at pixel `px`: the sum of
// two interleaved gradient noises, -1/255 to 1/255.
fn dither_step(px: vec2<f32>) -> f32 {
  return (ign(px) + ign(px + vec2<f32>(17.0, 31.0)) - 1.0) / 255.0;
}

// Linear `c` dithered by one step of the sRGB-encoded 8 bits it is stored
// in (the steps are even there, not in linear light): returned encoded
// (`encoded`: a target the hardware does not encode), else decoded again
// for the hardware's curve.
fn dither_srgb8(c: vec3<f32>, px: vec2<f32>, encoded: bool) -> vec3<f32> {
  let one = vec3<f32>(1.0);
  let enc = clamp(srgb_encode(clamp(c, vec3<f32>(0.0), one)) + vec3<f32>(dither_step(px)), vec3<f32>(0.0), one);
  return select(srgb_decode(enc), enc, encoded);
}

// What the last pass before the output writes for linear `c` at pixel `px`
// (OUTPUT_ENCODE, OUTPUT_DITHER). `dither` false keeps the 8-bit target's
// colours as `c` rounds to them: exact authored colours (Tonemap::None) and
// palette or pixel-art looks, whose flat colours the noise would break.
fn to_output(c: vec3<f32>, px: vec2<f32>, dither: bool) -> vec3<f32> {
  if (OUTPUT_DITHER && dither) { return dither_srgb8(c, px, OUTPUT_ENCODE); }
  if (OUTPUT_ENCODE) { return srgb_encode(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0))); }
  return c;
}

// What a scene's luminance of 1 (a white surface in full sun, at the
// physical daylight's scale) is on the scale of metered_key's curve: a
// calibration of the curve to the frames this engine draws and the AgX
// curve it draws them with (middle grey at 0.124), not the scene's
// luminance in cd/m². At 10 a clear noon (the colonnade under the physical
// sky meters a log2 mean of -3.5) is exposed at +0.8 EV, as bright as its
// fixed exposure drew it under ACES; a moonlit night or a dim interior two
// stops darker keeps one of those stops in the frame, and a twilight five
// stops darker opens up by three and a half: a dark view stays darker than
// a lit one, as an eye that adapts only part of the way sees it.
const KEY_SCALE: f32 = 10.0;

// The key the meter gives a scene of mean log2 luminance `avg`: the display
// luminance its mean is exposed to. Krawczyk, Myszkowski and Seidel,
// "Perceptual Effects in Real-time Tone Mapping" (SCCG 2005), equation 11,
// key = 1.03 - 2 / (2 + log10(Y + 1)), Y the adapting luminance: a bright
// view keeps a high key and a dim one a low key, as an eye that adapts only
// part of the way sees them: from 0.03 in the dark to 0.15 at a clear
// noon's mean and 0.37 at a white in full sun.
//
// A fixed key of 0.18 brought every view's mean to middle grey: it could not
// tell a white under less light from a grey under more, so a cloud deck from
// above or a snowfield came out grey, as bright under a sun of 1 as of 20,
// and a night as bright as a day.
fn metered_key(avg: f32) -> f32 {
  return 1.03 - 2.0 / (2.0 + log(exp2(avg) * KEY_SCALE + 1.0) / log(10.0));
}

// The exposure EV the meter asks for: the scene's mean log2 luminance `avg`
// brought to its key (metered_key), moved by `compensation` EV, within
// `lo`..`hi`.
fn metered_ev(avg: f32, compensation: f32, lo: f32, hi: f32) -> f32 {
  return clamp(log2(metered_key(avg)) - avg + compensation, lo, hi);
}

// The mean log2 luminance a meter texel holds (luminance.wgsl): its
// weighted sum over its weight.
fn metered_log(t: vec4<f32>) -> f32 {
  return t.r / max(t.g, 1e-6);
}

// The exposure multiplier of a pass's Post rows: `e` is post.exposure (x:
// manual EV, y: 0 manual, 1 auto, zw: the auto EV range), `luminance` the
// adapted EV of auto exposure (exposure.wgsl, compensation included).
fn exposure_from(e: vec4<f32>, luminance: texture_2d<f32>) -> f32 {
  if (e.y > 0.5) { return exp2(textureLoad(luminance, vec2<i32>(0), 0).r); }
  return exp2(e.x);
}
