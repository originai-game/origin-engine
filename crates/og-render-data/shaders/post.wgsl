// Exposure, bloom and the tonemap. Prepended by fullscreen.wgsl.
//
// The lit image holds the frame in its pre-exposure (frame.wgsl `exposed`):
// a manual exposure whole, an auto one as the frame before left it, and
// `exposure()` is what is left of this frame's (exposure.wgsl: the 1x1
// log2-luminance texel brought to its key, fullscreen.wgsl metered_key,
// plus compensation, clamped, and adapted to over time).
// Bloom: a prefilter (exposure, soft threshold) into the first level of a half-resolution chain,
// 13-tap downsamples, then tent upsamples added back level by level; the post
// pass adds the top level. `fs` writes the output as fullscreen.wgsl
// `to_output` encodes it.
struct Post {
  exposure: vec4<f32>,  // x: manual ev, or auto exposure's compensation, y: manual (0) or auto (1: `luminance` holds the adapted exposure and what the frame is shown with), z: min ev, w: max ev
  bloom: vec4<f32>,     // x: threshold, y: knee, z: intensity (0: off)
  mode: vec4<f32>,      // x: tonemap (0 ACES, 1 none, 2 AgX, 3 Khronos PBR Neutral), y: what the lit image's alpha is times to be the tone-mapped fraction (untonemapped sprites; 0: none), z: 1 when the lit image feeds bloom, w: 1 when the glow buffer does
  grade: vec4<f32>,     // x: LUT intensity (0 off), y: vignette intensity (0 off), z: vignette radius, w: vignette smoothness
  vignette: vec4<f32>,  // rgb: vignette colour, w: chromatic aberration at the corners (uv units, 0 off)
  grain: vec4<f32>,     // x: grain intensity (0 off), y: its size in pixels, z: its seed (0..1), w: the sharpening's strength (0 off)
  flash: vec4<f32>,     // rgb: flash colour, w: amount (0 off)
  hdr: vec4<f32>,       // the HDR curves (post/display.rs `curve`): x headroom (0 SDR)
  flare: vec4<f32>,     // the lens flare (lens_flare.wgsl): x intensity (0 off), y 1 with the starburst, z its turn with the camera
  agx: vec4<f32>,       // AgX's look (post/display.rs `agx`): x contrast, y saturation, z input scale
  night: vec4<f32>,     // rgb: the colour a night fades into, of luminance 1, w: how far its shade sinks (0: as lit)
};
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var<uniform> post: Post;
@group(0) @binding(3) var luminance: texture_2d<f32>;
@group(0) @binding(4) var bloom_tex: texture_2d<f32>;
@group(0) @binding(5) var grade_lut: texture_3d<f32>;
@group(0) @binding(6) var flare_tex: texture_2d<f32>;
@group(0) @binding(7) var glare_tex: texture_2d<f32>; // glare.wgsl

fn exposure() -> f32 {
  return exposure_from(post.exposure, luminance);
}

// What moonlight shows on a pale surface, as the frame shows it, and how
// bright a painted night's darkest shade is.
const MOONLIT: f32 = 1.2;
const NIGHT_FLOOR: f32 = 0.05;
// The colour of a painted moonlight, of luminance 1, and how much of its own
// colour a thing keeps in it.
const MOON: vec3<f32> = vec3<f32>(1.1, 0.99, 0.83);
const OWN_COLOR: f32 = 0.6;

// The eye's night vision under auto exposure (Kirk and O'Brien,
// "Perceptually Based Tone Mapping for Low-Light Conditions", 2011, in the
// simple form games take it): as the light the eye adapts to falls from
// photopic (3 cd/m²) through mesopic to scotopic (0.003 cd/m²), the rods
// take over from the cones, so colour fades into a single bluish
// luminance, their spectral response (peak at 507 nm: blue-green bright,
// red dark). The adapting luminance is the one the adapted exposure was
// metered for (fullscreen.wgsl `adapting_log`, in cd/m² by
// CANDELAS_PER_UNIT), the compensation taken out: a picture shown brighter is
// of no darker a night. A pixel far brighter than it (a lamp, the moon) is
// seen by its cones. `c` is the pixel as the frame shows it.
fn night_vision(c: vec3<f32>) -> vec3<f32> {
  if (post.exposure.y < 0.5) { return c; }
  let ev = textureLoad(luminance, vec2<i32>(0), 0);
  let adapting = adapting_log(exp2(ev.r - post.exposure.x));
  let night = 1.0 - smoothstep(-2.5, 0.5, (adapting + log2(CANDELAS_PER_UNIT)) * 0.30103);
  if (night <= 0.0) { return c; }
  // The pixel's luminance over the adapting one: `c` is it exposed by
  // the exposure the frame is shown with (ev.b).
  let over = log2(max(dot(c, LUMA), 1e-30)) - ev.b - adapting;
  let depth = post.night.w;
  // (A painted night keeps its colour on what the moon lights too.)
  let rods_share = clamp(1.0 - (over - 2.0 * depth) * 0.25, 0.0, 1.0);
  // (Its reds stay as bright as they are, or a brick wall would go black.)
  let rods = mix(dot(c, vec3<f32>(0.02, 0.55, 0.43)), dot(c, LUMA), 0.7 * depth);
  // A painted night: shade falls away from the moonlight, which is pale and a
  // little warm, the darkest of it stops at the night's own colour, and every
  // thing keeps part of its own colour, so that walls, doors and leaves are
  // told apart. (Between the two, not one times the other: shade is blue
  // already.)
  let lit = clamp(rods / MOONLIT, 1e-4, 1.0);
  let sunk = rods * pow(lit, 0.8 * depth) + NIGHT_FLOOR * depth;
  let own = min(c / max(dot(c, LUMA), 1e-30), vec3<f32>(3.0));
  let light = mix(post.night.rgb, MOON, depth * smoothstep(0.25, 0.8, lit));
  let hue = mix(light, own * mix(vec3<f32>(1.0), light, 0.35), OWN_COLOR * depth);
  return mix(c, sunk * hue, night * rods_share);
}

// The fraction of a pixel to tone map, from the lit image's alpha: its upper
// half may hold the sun's reach instead (lighting.wgsl sunlit_alpha, mode.y 2).
fn tone_mapped_share(a: f32) -> f32 {
  return clamp(finite_or(a, 1.0) * post.mode.y, 0.0, 1.0);
}

fn tonemapped(uv: vec2<f32>) -> vec3<f32> {
  let curved = curve(uv);
  if (post.mode.y < 0.5) { return curved; }
  // Untonemapped sprites (sprite.wgsl `fs_untonemapped`) left the alpha at
  // the fraction of the pixel to tone map: the rest is their colour as
  // given, without exposure or the curve.
  let lit = sample_exact(source, linear_sampler, uv);
  var raw = finite_pos3(lit.rgb);
  // The glow its neighbours spread over it (an authored LDR sky behind a
  // bright shot) still lands on it, curved on its own: without it the glow
  // shows only over tone-mapped pixels, outlining every mesh in front.
  if (post.bloom.z > 0.0) {
    let glow = max(finite_half3(textureSampleLevel(bloom_tex, linear_sampler, uv, 0.0).rgb), vec3<f32>(0.0)) * post.bloom.z;
    if (post.hdr.x > 0.0) { raw += tone_curve_hdr(glow, post.mode.x, post.hdr, post.agx); } else { raw += tone_curve(glow, post.mode.x, post.agx); }
  }
  let top = max(post.hdr.x, 1.0);
  return mix(clamp(raw, vec3<f32>(0.0), vec3<f32>(top)), curved, tone_mapped_share(lit.a));
}

// Filament's starburst (colorGrading.mat `starburst`, google/filament
// 5ce4cbf19, Apache-2.0, third_party/lens-flare/filament/): the flare's
// halo (Filament: the whole flare) modulated by two copies of a random
// 256-texel row, read by the angle round the centre and turned in
// opposite directions with the camera, and left whole near the centre.
// Procedural here, no texture or asset: Filament fills its R8 row with
// 0.5 + 0.5 x uniform random values once and samples it linearly,
// repeating; `starburst_row` is that row's linear read, its values the
// engine's own hash (`grain_hash`).
fn starburst_row(u: f32) -> f32 {
  let x = u * 256.0 - 0.5;
  let i = floor(x);
  let a = 0.5 + 0.5 * grain_hash(vec2<u32>(u32(i32(i) & 255), 0u), 0x5eedu);
  let b = 0.5 + 0.5 * grain_hash(vec2<u32>(u32((i32(i) + 1) & 255), 0u), 0x5eedu);
  return mix(a, b, x - i);
}

fn starburst(uv: vec2<f32>) -> f32 {
  if (post.flare.y < 0.5) { return 1.0; }
  let offset = post.flare.z;
  let center = uv - vec2<f32>(0.5001);
  let d = max(length(center), 1e-6);
  let radial = atan2(center.y, center.x) / (2.0 * PI) + 0.5;
  let mask = starburst_row(fract(radial + offset)) * starburst_row(fract(radial - offset * 0.5));
  return clamp(mask + (1.0 - smoothstep(0.0, 0.3, d)), 0.0, 1.0);
}

// The lit image exposed, with bloom and the lens flare, through
// the tone curve (the HDR output's too).
fn curve(uv: vec2<f32>) -> vec3<f32> {
  var lit: vec3<f32>;
  if (post.vignette.w > 0.0) {
    // Chromatic aberration: red and blue pulled apart, growing towards the corners.
    let d = uv - 0.5;
    let off = d * length(d) * 2.0 * post.vignette.w;
    lit = vec3<f32>(
      textureSampleLevel(source, linear_sampler, uv - off, 0.0).r,
      sample_exact(source, linear_sampler, uv).g,
      textureSampleLevel(source, linear_sampler, uv + off, 0.0).b);
  } else {
    lit = sample_exact(source, linear_sampler, uv).rgb;
  }
  var c = finite_pos3(lit) * exposure();
  c = night_vision(c * glare_gain(c, uv, post.exposure, luminance));
  if (post.bloom.z > 0.0) {
    c += max(finite_half3(textureSampleLevel(bloom_tex, linear_sampler, uv, 0.0).rgb), vec3<f32>(0.0)) * post.bloom.z;
  }
  // Exposed already, as bloom is (lens_flare.wgsl).
  if (post.flare.x > 0.0) {
    // The starburst on the halo's share (its luma in the alpha) alone:
    // its rays from the centre would draw lines across the ghosts.
    let f = finite_half(textureSampleLevel(flare_tex, linear_sampler, uv, 0.0));
    let frgb = max(f.rgb, vec3<f32>(0.0));
    let halo = clamp(max(f.a, 0.0) / max(dot(frgb, LUMA), 1e-6), 0.0, 1.0);
    c += frgb * (post.flare.x * mix(1.0, starburst(uv), halo));
  }
  if (post.hdr.x > 0.0) { return tone_curve_hdr(c, post.mode.x, post.hdr, post.agx); }
  return tone_curve(c, post.mode.x, post.agx);
}

fn grain_hash(p: vec2<u32>, seed: u32) -> f32 {
  var h = p.x * 1664525u + p.y * 1013904223u + seed * 2654435761u;
  h = (h ^ (h >> 16u)) * 2246822519u;
  h = (h ^ (h >> 13u)) * 3266489917u;
  h = h ^ (h >> 16u);
  return f32(h >> 8u) / 16777216.0;
}

// The graded display colour (linear 0..1): tone curve, LUT, vignette.
fn graded(uv: vec2<f32>) -> vec3<f32> {
  var c = tonemapped(uv);
  if (post.grade.x > 0.0) {
    let highlights = select(vec3<f32>(0.0), max(c - 1.0, vec3<f32>(0.0)), post.hdr.x > 0.0);
    let n = f32(textureDimensions(grade_lut).x);
    let e = clamp(srgb_encode(clamp(c, vec3<f32>(0.0), vec3<f32>(1.0))), vec3<f32>(0.0), vec3<f32>(1.0));
    let graded = textureSampleLevel(grade_lut, linear_sampler, e * ((n - 1.0) / n) + 0.5 / n, 0.0).rgb;
    c = mix(c, srgb_decode(graded) + highlights, post.grade.x);
  }
  if (post.grade.y > 0.0) {
    let d = length((uv - 0.5) * 2.0) / 1.41421356;
    let v = smoothstep(post.grade.z, post.grade.z + max(post.grade.w, 1e-3), d);
    c = mix(c, post.vignette.rgb, v * post.grade.y);
  }
  return c;
}

// Contrast-adaptive sharpening (PostEffects.sharpen and RenderDesc.taa_sharpen
// fused into Tonemap, post.grain.w its strength): evaluate graded(uv) once for
// the centre and measure local contrast from the 4 cardinal neighbours of
// `source` in perceptual luma space via direct integer loads.
fn cas_luma(px: vec2<i32>, last: vec2<i32>, exp_gain: f32) -> f32 {
  let l = clamp(finite_pos(luma(textureLoad(source, clamp(px, vec2<i32>(0), last), 0).rgb) * exp_gain), 0.0, FP16_MAX);
  return sqrt(l / (1.0 + l));
}

fn sharpened(uv: vec2<f32>, sharpen: bool) -> vec3<f32> {
  let center = graded(uv);
  if (!sharpen) { return center; }
  let dims = vec2<i32>(textureDimensions(source));
  let last = dims - 1;
  let px = clamp(vec2<i32>(uv * vec2<f32>(dims)), vec2<i32>(0), last);
  let exp_gain = exposure();
  let c_l = cas_luma(px, last, exp_gain);
  let n_l = cas_luma(px + vec2<i32>(0, -1), last, exp_gain);
  let w_l = cas_luma(px + vec2<i32>(-1, 0), last, exp_gain);
  let e_l = cas_luma(px + vec2<i32>(1, 0), last, exp_gain);
  let s_l = cas_luma(px + vec2<i32>(0, 1), last, exp_gain);
  let mn = min(c_l, min(min(n_l, s_l), min(w_l, e_l)));
  let mx = max(c_l, max(max(n_l, s_l), max(w_l, e_l)));
  let amp = sqrt(clamp(min(mn, 2.0 - mx) / max(mx, 1e-4), 0.0, 1.0));
  // Fade from the unsharpened signal. The CAS kernel itself has a
  // non-zero minimum gain even at its softest setting.
  let w = -amp * post.grain.w / 5.0;
  let sharp_l = clamp((c_l + (n_l + w_l + e_l + s_l) * w) / (1.0 + 4.0 * w), 0.0, 1.0);
  let delta = sharp_l - c_l;
  let under = min(center, vec3<f32>(0.0));
  let highlights = select(vec3<f32>(0.0), max(center - 1.0, vec3<f32>(0.0)), post.hdr.x > 0.0);
  let enc = srgb_encode(clamp(center, vec3<f32>(0.0), vec3<f32>(1.0)));
  return under + srgb_decode(clamp(enc + vec3<f32>(delta), vec3<f32>(0.0), vec3<f32>(1.0))) + highlights;
}

// Display-linear colour (paper-white units in HDR): grading, vignette, sharpening, grain, flash.
fn finished(uv: vec2<f32>, pos: vec2<f32>) -> vec3<f32> {
  var c: vec3<f32>;
  c = sharpened(uv, post.grain.w > 0.0);
  if (post.grain.x > 0.0) {
    let cell = vec2<u32>(pos / max(post.grain.y, 1.0));
    let g = grain_hash(cell, u32(post.grain.z * 16777216.0)) - 0.5;
    // Strongest in the mid-tones.
    var l = dot(c, LUMA);
    if (post.hdr.x > 0.0) { l = clamp(l, 0.0, 1.0); }
    c = max(c + vec3<f32>(g * post.grain.x * (1.0 - abs(l * 2.0 - 1.0) * 0.6)), vec3<f32>(0.0));
  }
  if (post.flash.w > 0.0) {
    c = mix(c, post.flash.rgb, post.flash.w);
  }
  return c;
}

// The finished frame: into the output (fullscreen.wgsl `to_output`, an
// 8-bit one dithered by a step but under Tonemap::None, mode.x 1, whose
// authored 2D colours stay as given), or linear into the post chain's first
// target, which its last pass writes out.
@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
  let c = finished(in.uv, in.pos.xy);
  return vec4<f32>(to_output(c, in.pos.xy, abs(post.mode.x - 1.0) > 0.5), 1.0);
}

// The bloom chain's source size (bloom_chain.wgsl): each bloom level is a
// texture of its own, so its size is the view's.
fn bloom_source_size() -> vec2<f32> {
  return vec2<f32>(textureDimensions(source));
}

// One tap of the 13-tap downsample (bloom_chain.wgsl): with untonemapped sprites (mode.y)
// the lit image's colour weighted by its alpha, the tone-mapped fraction,
// so those sprites neither bloom nor dim the bloom round them.
fn bloom_tap(uv: vec2<f32>) -> vec3<f32> {
  let s = textureSampleLevel(source, linear_sampler, uv, 0.0);
  let rgb = max(finite_half3(s.rgb), vec3<f32>(0.0));
  if (post.mode.y > 0.5) { return rgb * tone_mapped_share(s.a); }
  return rgb;
}

@fragment
fn fs_bloom_prefilter(in: VsOut) -> @location(0) vec4<f32> {
  var out = vec3<f32>(0.0);
  if (post.mode.z > 0.5) {
    // Mip 0 from the lit image: with the Karis average, so a lone bright
    // pixel does not bloom into a block.
    // (With untonemapped sprites the taps are weighted by the lit image's
    // alpha, `bloom_tap`, so they never bloom.)
    let c = downsample13_karis(in.uv, exposure()) * exposure();
    out = bloom_threshold(c * glare_gain(c, in.uv, post.exposure, luminance), post.bloom.x, post.bloom.y);
  }
  if (post.mode.w > 0.0) {
    // The order-independent glow buffer joins without a threshold, scaled by
    // its relative intensity against the bloom composite weight.
    out += max(finite_half3(textureSampleLevel(bloom_tex, linear_sampler, in.uv, 0.0).rgb), vec3<f32>(0.0)) * exposure() * post.mode.w;
  }
  return finite_half(vec4<f32>(out, 1.0));
}

@fragment
fn fs_bloom_down(in: VsOut) -> @location(0) vec4<f32> {
  return finite_half(vec4<f32>(downsample13(in.uv), 1.0));
}

// The tent upsample (bloom_chain.wgsl), added onto the larger level by blending.
@fragment
fn fs_bloom_up(in: VsOut) -> @location(0) vec4<f32> {
  return finite_half(vec4<f32>(bloom_tent(in.uv, 1.0), 1.0));
}

// The light about each bright part of the frame (glare.wgsl), a tile of it
// to a texel: the mean log2 luminance of the tile's pixels past where the
// glare starts, weighted by how far past, and that weight.
@fragment
fn fs_glare(in: VsOut) -> @location(0) vec4<f32> {
  let row = glare_row(post.exposure, luminance);
  let tile = vec2<f32>(dpdx(in.uv.x), dpdy(in.uv.y));
  if (row.y >= 1.0) { return vec4<f32>(0.0); }
  let gain = exposure();
  var sum = vec2<f32>(0.0);
  for (var i = 0u; i < 64u; i++) {
    let at = (vec2<f32>(f32(i % 8u), f32(i / 8u)) + 0.5) / 8.0 - 0.5;
    let l = glare_log(textureSampleLevel(source, linear_sampler, in.uv + tile * at, 0.0).rgb * gain);
    sum += vec2<f32>(l, 1.0) * smoothstep(row.x, row.x + 1.0, l);
  }
  return vec4<f32>(sum / 64.0, 0.0, 0.0);
}

// That light spread over the tiles round each, by its weight: the dark wall
// round a window has no say in the light about it.
@fragment
fn fs_glare_spread(in: VsOut) -> @location(0) vec4<f32> {
  if (glare_row(post.exposure, luminance).y >= 1.0) { return vec4<f32>(0.0); }
  let last = vec2<i32>(textureDimensions(source)) - 1;
  var sum = vec2<f32>(0.0);
  for (var i = 0; i < 81; i++) {
    let d = vec2<i32>(i % 9, i / 9) - 4;
    let p = vec2<i32>(in.pos.xy) + d;
    if (any(p < vec2<i32>(0)) || any(p > last)) { continue; }
    sum += textureLoad(source, p, 0).xy * exp(-f32(d.x * d.x + d.y * d.y) / 8.0);
  }
  return vec4<f32>(sum / 25.0, 0.0, 0.0);
}
