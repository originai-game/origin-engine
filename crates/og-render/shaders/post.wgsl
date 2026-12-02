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
  exposure: vec4<f32>,  // x: manual ev, y: manual (0) or auto (1: `luminance` holds the adapted exposure and what the frame is shown with), z: min ev, w: max ev
  bloom: vec4<f32>,     // x: threshold, y: knee, z: intensity (0: off)
  mode: vec4<f32>,      // x: tonemap (0 ACES, 1 none, 2 AgX, 3 Khronos PBR Neutral), y: 1 when the lit image's alpha is the tone-mapped fraction (untonemapped sprites), z: 1 when the lit image feeds bloom, w: 1 when the glow buffer does
  grade: vec4<f32>,     // x: LUT intensity (0 off), y: vignette intensity (0 off), z: vignette radius, w: vignette smoothness
  vignette: vec4<f32>,  // rgb: vignette colour, w: chromatic aberration at the corners (uv units, 0 off)
  grain: vec4<f32>,     // x: grain intensity (0 off), y: its size in pixels, z: its seed (0..1), w: the sharpening's strength (0 off)
  flash: vec4<f32>,     // rgb: flash colour, w: amount (0 off)
  unreal: vec4<f32>,    // x: 1 for three.js UnrealBloomPass bloom, y: its radius, z: the first bloom level's width, w: the contrast its high pass sees
  hdr: vec4<f32>,       // the HDR curves (post/display.rs `curve`): x headroom (0 SDR), y ACES and z AgX input scales
  flare: vec4<f32>,     // the lens flare (lens_flare.wgsl): x intensity (0 off), y 1 with the starburst, z its turn with the camera
};
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var<uniform> post: Post;
@group(0) @binding(3) var luminance: texture_2d<f32>;
@group(0) @binding(4) var bloom_tex: texture_2d<f32>;
@group(0) @binding(5) var grade_lut: texture_3d<f32>;
@group(0) @binding(6) var flare_tex: texture_2d<f32>;

fn exposure() -> f32 {
  return exposure_from(post.exposure, luminance);
}

// The eye's night vision under auto exposure (Kirk and O'Brien,
// "Perceptually Based Tone Mapping for Low-Light Conditions", 2011, in the
// simple form games take it): as the light the eye adapts to falls from
// photopic (3 cd/m²) through mesopic to scotopic (0.003 cd/m²), the rods
// take over from the cones, so colour fades into a single bluish
// luminance, their spectral response (peak at 507 nm: blue-green bright,
// red dark). The adapting luminance is the one the adapted exposure was
// metered for (fullscreen.wgsl `adapting_log`, in cd/m² by
// CANDELAS_PER_UNIT); a pixel far brighter than it (a lamp, the moon) is
// seen by its cones. `c` is the pixel as the frame shows it.
fn night_vision(c: vec3<f32>) -> vec3<f32> {
  if (post.exposure.y < 0.5) { return c; }
  let ev = textureLoad(luminance, vec2<i32>(0), 0);
  let adapting = adapting_log(exp2(ev.r));
  let night = 1.0 - smoothstep(-2.5, 0.5, (adapting + log2(CANDELAS_PER_UNIT)) * 0.30103);
  if (night <= 0.0) { return c; }
  // The pixel's luminance over the adapting one: `c` is it exposed by
  // the exposure the frame is shown with (ev.b).
  let over = log2(max(dot(c, LUMA), 1e-30)) - ev.b - adapting;
  let rods_share = clamp(1.0 - over * 0.25, 0.0, 1.0);
  let rods = dot(c, vec3<f32>(0.02, 0.55, 0.43));
  let tint = vec3<f32>(0.78, 0.9, 1.15) / dot(vec3<f32>(0.78, 0.9, 1.15), LUMA);
  return mix(c, rods * tint, night * rods_share);
}

fn tonemapped(uv: vec2<f32>) -> vec3<f32> {
  let curved = curve(uv);
  if (post.mode.y < 0.5) { return curved; }
  // Untonemapped sprites (sprite.wgsl `fs_untonemapped`) left the alpha at
  // the fraction of the pixel to tone map: the rest is their colour as
  // given, without exposure or the curve.
  let lit = sample_exact(source, linear_sampler, uv);
  var raw = lit.rgb;
  // The glow its neighbours spread over it (an authored LDR sky behind a
  // bright shot) still lands on it, curved on its own: without it the glow
  // shows only over tone-mapped pixels, outlining every mesh in front.
  if (post.bloom.z > 0.0) {
    let glow = textureSampleLevel(bloom_tex, linear_sampler, uv, 0.0).rgb * post.bloom.z;
    if (post.hdr.x > 0.0) { raw += tone_curve_hdr(glow, post.mode.x, post.hdr); } else { raw += tone_curve(glow, post.mode.x); }
  }
  return mix(clamp(raw, vec3<f32>(0.0), vec3<f32>(1.0)), curved, clamp(lit.a, 0.0, 1.0));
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
  var c = night_vision(lit * exposure());
  if (post.bloom.z > 0.0) {
    c += textureSampleLevel(bloom_tex, linear_sampler, uv, 0.0).rgb * post.bloom.z;
  }
  // Exposed already, as bloom is (lens_flare.wgsl).
  if (post.flare.x > 0.0) {
    // The starburst on the halo's share (its luma in the alpha) alone:
    // its rays from the centre would draw lines across the ghosts.
    let f = textureSampleLevel(flare_tex, linear_sampler, uv, 0.0);
    let halo = clamp(f.a / max(dot(f.rgb, LUMA), 1e-6), 0.0, 1.0);
    c += f.rgb * (post.flare.x * mix(1.0, starburst(uv), halo));
  }
  if (post.hdr.x > 0.0) { return tone_curve_hdr(c, post.mode.x, post.hdr); }
  return tone_curve(c, post.mode.x);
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
  let l = max(luma(textureLoad(source, clamp(px, vec2<i32>(0), last), 0).rgb) * exp_gain, 0.0);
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
  let w = amp * (-1.0 / mix(8.0, 5.0, post.grain.w));
  let sharp_l = clamp((c_l + (n_l + w_l + e_l + s_l) * w) / (1.0 + 4.0 * w), 0.0, 1.0);
  let delta = sharp_l - c_l;
  let highlights = select(vec3<f32>(0.0), max(center - 1.0, vec3<f32>(0.0)), post.hdr.x > 0.0);
  let enc = srgb_encode(clamp(center, vec3<f32>(0.0), vec3<f32>(1.0)));
  return srgb_decode(clamp(enc + vec3<f32>(delta), vec3<f32>(0.0), vec3<f32>(1.0))) + highlights;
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
  if (post.mode.y > 0.5) { return s.rgb * clamp(s.a, 0.0, 1.0); }
  return s.rgb;
}

// three.js UnrealBloomPass (post.unreal.x). Mip i (0..4) is a Gaussian of
// kernel radius 3 + 2i (sigma the same, taps 0..radius-1 each way) in its own
// texels, run on mip i-1 (mip 0: the high pass at half resolution). Level i
// stores mip i times its mix weight, mix(f, 1.2 - f, radius), f = 1 - 0.2 i;
// the upsamples then add the levels (bilinear, as the composite reads them).
fn unreal_weight(level: i32) -> f32 {
  let f = 1.0 - 0.2 * f32(level);
  return mix(f, 1.2 - f, post.unreal.y);
}

fn unreal_tap(i: i32, k: i32) -> f32 {
  let x = f32(i);
  let r = f32(k);
  return 0.39894 * exp(-0.5 * x * x / (r * r)) / r;
}

// LuminosityHighPassShader: the colour where its luminance passes
// smoothstep(threshold, threshold + smoothWidth), else black. `lit` is the
// lit colour before exposure: graded first (0.18 (c / 0.18)^contrast per
// channel), then exposed, so the threshold stays an exposed brightness.
fn unreal_high_pass(lit: vec3<f32>) -> vec3<f32> {
  let c = 0.18 * pow(max(lit, vec3<f32>(0.0)) / 0.18, vec3<f32>(post.unreal.w)) * exposure();
  let v = luma(c);
  return c * smoothstep(post.bloom.x, post.bloom.x + post.bloom.y, v);
}

// The Gaussian of mip `level` at `uv`, its taps `texel` apart; strided to at
// most 7x7 taps (49 instead of up to 441 at level 4) while preserving the
// exact Gaussian sigma through bilinear filtering.
fn unreal_blur(uv: vec2<f32>, texel: vec2<f32>, level: i32) -> vec3<f32> {
  let k = 3 + 2 * level;
  let stride = max(1, (k - 1) / 3);
  let m = (k - 1) / stride;
  var sum = vec3<f32>(0.0);
  var norm = 0.0;
  for (var j = -m; j <= m; j++) {
    let sj = j * stride;
    let wj = unreal_tap(abs(sj), k);
    for (var i = -m; i <= m; i++) {
      let si = i * stride;
      let w = wj * unreal_tap(abs(si), k);
      let p = uv + texel * vec2<f32>(f32(si), f32(sj));
      var c: vec3<f32>;
      if (level == 0) {
        c = unreal_high_pass(bloom_tap(p));
      } else {
        c = textureSampleLevel(source, linear_sampler, p, 0.0).rgb;
      }
      sum += c * w;
      norm += w;
    }
  }
  return sum / norm;
}

@fragment
fn fs_bloom_prefilter(in: VsOut) -> @location(0) vec4<f32> {
  var out = vec3<f32>(0.0);
  if (post.mode.z > 0.5 && post.unreal.x > 0.5) {
    let half_size = max(textureDimensions(source) / 2u, vec2<u32>(1u));
    out = unreal_blur(in.uv, 1.0 / vec2<f32>(half_size), 0) * unreal_weight(0);
  } else if (post.mode.z > 0.5) {
    // Mip 0 from the lit image: with the Karis average, so a lone bright
    // pixel does not bloom into a block.
    // (With untonemapped sprites the taps are weighted by the lit image's
    // alpha, `bloom_tap`, so they never bloom.)
    let c = downsample13_karis(in.uv, exposure()) * exposure();
    out = bloom_threshold(c, post.bloom.x, post.bloom.y);
  }
  if (post.mode.w > 0.0) {
    // The order-independent glow buffer joins without a threshold, scaled by
    // its relative intensity against the bloom composite weight.
    out += textureSampleLevel(bloom_tex, linear_sampler, in.uv, 0.0).rgb * exposure() * post.mode.w;
  }
  return vec4<f32>(out, 1.0);
}

@fragment
fn fs_bloom_down(in: VsOut) -> @location(0) vec4<f32> {
  if (post.unreal.x > 0.5) {
    let size = textureDimensions(source);
    let lv = i32(round(log2(post.unreal.z / f32(size.x))));
    if (lv >= 4) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
    let texel = 1.0 / vec2<f32>(max(size / 2u, vec2<u32>(1u)));
    let c = unreal_blur(in.uv, texel, lv + 1) / unreal_weight(lv) * unreal_weight(lv + 1);
    return vec4<f32>(c, 1.0);
  }
  return vec4<f32>(downsample13(in.uv), 1.0);
}

// The tent upsample (bloom_chain.wgsl), added onto the larger level by blending.
@fragment
fn fs_bloom_up(in: VsOut) -> @location(0) vec4<f32> {
  if (post.unreal.x > 0.5) {
    return vec4<f32>(textureSampleLevel(source, linear_sampler, in.uv, 0.0).rgb, 1.0);
  }
  return vec4<f32>(bloom_tent(in.uv, 1.0), 1.0);
}
