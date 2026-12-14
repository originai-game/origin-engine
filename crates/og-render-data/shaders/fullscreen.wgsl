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

// Candelas per square metre in a unit of the lit image's luminance: the
// sun's illuminance (og_render::SUN_ILLUMINANCE, 3.5) is a clear noon's
// 100 000 lux.
const CANDELAS_PER_UNIT: f32 = 28571.0;

// The key the meter gives a scene whose mean luminance is `avg` (log2):
// the display luminance that mean is exposed to, by the light the eye
// adapts to (in cd/m², CANDELAS_PER_UNIT).
// - Photopic, from PHOTOPIC (30 cd/m², a lit room's walls) up, the eye
//   adapts whole: one key, 0.15, which brings a clear noon's colonnade to
//   +0.8 EV under the AgX curve (middle grey at 0.124), so a noon, an
//   overcast day and a lit interior are exposed alike and what tells them
//   apart is the light the meter takes in (exposure.wgsl: mostly the light
//   at the eye, so a white world stays white).
// - Mesopic, below it, the eye no longer makes up for the light it lacks:
//   the key falls as Krawczyk, Myszkowski and Seidel's does ("Perceptual
//   Effects in Real-Time Tone Mapping", 2005: 1.03 - 2 / (2 + log10(Y + 1)),
//   their fit to how light a scene of luminance Y is seen), taken over its
//   value at PHOTOPIC. A dim interior of 10 cd/m² is drawn a third of a
//   stop under a lit one, one of 3 cd/m² (a room by a small lamp) 0.8
//   stops, a candle's 1 cd/m² a stop and a half: dark and legible, not
//   brought to middle grey.
// - No further than NIGHT_KEY (0.045, 1.7 stops under a day), reached
//   under 1 cd/m²: what moonlight and starlight are opened up to, so the
//   land of a night still reads (and in the rods' bluish grey, post.wgsl
//   `night_vision`).
const PHOTOPIC: f32 = 30.0;
const NIGHT_KEY: f32 = 0.045;
fn krawczyk_key(candelas: f32) -> f32 {
  return 1.03 - 2.0 / (2.0 + log2(candelas + 1.0) * 0.30103);
}
fn metered_key(avg: f32) -> f32 {
  let y = min(exp2(avg) * CANDELAS_PER_UNIT, PHOTOPIC);
  return max(0.15 * krawczyk_key(y) / krawczyk_key(PHOTOPIC), NIGHT_KEY);
}

// The exposure EV the meter asks for: the scene's mean luminance (`avg` its
// log2) brought to its key (metered_key), moved by `compensation` EV, within
// `lo`..`hi`.
fn metered_ev(avg: f32, compensation: f32, lo: f32, hi: f32) -> f32 {
  return clamp(log2(metered_key(avg)) - avg + compensation, lo, hi);
}

// The parallel incident samples (exposure_incident.wgsl): an 18% card
// over the surfaces alone, a white frame including its background, and
// the fraction of rays that see the background.
fn incident_log(grid: texture_2d<f32>) -> vec3<f32> {
  let size = vec2<i32>(textureDimensions(grid));
  var white = 0.0;
  var upper = 0.0;
  var hits = 0.0;
  var valid = 0.0;
  for (var y = 0; y < size.y; y++) {
    for (var x = 0; x < size.x; x++) {
      let t = textureLoad(grid, vec2<i32>(x, y), 0).rg;
      if (!finite(t.x) || !finite(t.y) || t.y < 0.0) { continue; }
      valid += 1.0;
      // Each card sets an exposure in stops. Their mean gives equal
      // weight to a card one stop above and one stop below the target.
      // The independent frame meter still measures the image itself.
      if (t.x >= 0.0) { white += log2(max(t.x, 1e-12)); }
      hits += f32(t.x >= 0.0);
      upper += t.y;
    }
  }
  let dome = finite_or(-textureLoad(grid, vec2<i32>(0), 0).r, 1.0);
  let mean = select(dome, exp2(white / max(hits, 1.0)), hits > 0.0);
  let levels = log2(max(vec2<f32>(0.18 * mean, upper / max(valid, 1.0)), vec2<f32>(1e-12)));
  return vec3<f32>(levels, (valid - hits) / max(valid, 1.0));
}

// The log2 of the luminance the eye is adapted to under the exposure
// multiplier `e`: the key over the exposure, the key taken at that
// estimate and once more (it changes slowly with the light: each step
// halves what is left of the error or better).
fn adapting_log(e: f32) -> f32 {
  let first = log2(metered_key(log2(0.15 / e)) / e);
  return log2(metered_key(first) / e);
}

// What a pass multiplies the HDR target's colours by to expose them. The
// target holds the frame in its pre-exposure (frame.wgsl `exposed`): under
// a manual exposure (`e` is post.exposure, y 0) that is the whole of it;
// under auto exposure (y 1) `luminance` holds what is left over it in g
// (exposure.wgsl).
fn exposure_from(e: vec4<f32>, luminance: texture_2d<f32>) -> f32 {
  if (e.y > 0.5) { return exp2(textureLoad(luminance, vec2<i32>(0), 0).g); }
  return 1.0;
}

// The whole exposure the frame is shown with: what a pass multiplies an
// unexposed radiance by (a light's own, not read from the HDR target).
fn shown_exposure(e: vec4<f32>, luminance: texture_2d<f32>) -> f32 {
  if (e.y > 0.5) { return exp2(textureLoad(luminance, vec2<i32>(0), 0).b); }
  return exp2(e.x);
}

// The scale the HDR target holds the frame's radiance in (its
// pre-exposure): exposure.wgsl keeps its inverse in a.
fn stored_exposure(e: vec4<f32>, luminance: texture_2d<f32>) -> f32 {
  if (e.y > 0.5) { return 1.0 / textureLoad(luminance, vec2<i32>(0), 0).a; }
  return exp2(e.x);
}
