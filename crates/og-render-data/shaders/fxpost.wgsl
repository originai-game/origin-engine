// Screen-space effects over the depth-normal prepass: ambient occlusion
// (GTAO and SSAO, then a depth-aware blur), outlines, bokeh depth of field
// (circle of confusion, a half-resolution gather and its post-filter, the
// composite) and motion blur along the prepass velocity. Prepended by
// fullscreen.wgsl. Every pass binds the same
// layout; slots a pass does not use hold placeholders.

@group(0) @binding(0) var<uniform> fxp: FxPost;
@group(0) @binding(1) var fx_linear: sampler;
@group(0) @binding(2) var tex_a: texture_2d<f32>;   // filterable: the lit image, a half-resolution input
@group(0) @binding(3) var tex_depth: texture_2d<f32>;  // the prepass view depth (R32Float)
@group(0) @binding(4) var tex_gbuffer: texture_2d<f32>;  // oct normal, velocity
@group(0) @binding(5) var tex_b: texture_2d<f32>;   // filterable: outline ids, AO, the blurred half
@group(0) @binding(8) var tex_depth_mips: texture_2d<f32>; // half..sixteenth filtered depth pyramid (depth_mips.wgsl)

// The prepass texel under pixel `px` of this pass's frame (`fxp.screen`):
// the same pixel, or after TAA, which resolved the jittered frame to its
// pixels (the output's under TAAU), the one whose sample, drawn at the
// jitter (`fxp.jitter`), lies nearest the pixel's centre, as TAA takes it.
fn prepass_px(px: vec2<i32>, size: vec2<i32>) -> vec2<i32> {
  let p = vec2<i32>(floor((vec2<f32>(px) + 0.5) * vec2<f32>(size) * fxp.screen.zw + fxp.jitter.xy));
  return clamp(p, vec2<i32>(0), size - 1);
}

fn depth_at(px: vec2<i32>) -> f32 {
  let size = vec2<i32>(textureDimensions(tex_depth));
  return textureLoad(tex_depth, prepass_px(px, size), 0).r;
}

fn depth_uv(uv: vec2<f32>) -> f32 {
  return depth_at(vec2<i32>(uv * fxp.screen.xy));
}

// `depth_uv` with the depth's size (`size`, and as floats `size_f`) read
// once by the caller rather than per tap.
fn depth_tap(uv: vec2<f32>, size: vec2<i32>, size_f: vec2<f32>) -> f32 {
  return textureLoad(tex_depth, clamp(vec2<i32>(uv * size_f), vec2<i32>(0), size - 1), 0).r;
}

// Coarsest depth MIP level available (0 when only full-res `tex_depth` is
// bound, 4 when the half..sixteenth `tex_depth_mips` chain is bound).
fn depth_mips_top() -> i32 {
  let dim = textureDimensions(tex_depth_mips);
  return select(0, i32(textureNumLevels(tex_depth_mips)), dim.x > 1u || dim.y > 1u);
}

// The view depth at `uv` on MIP level `level`: level 0 reads full-res
// `tex_depth` directly; levels 1..4 read half..sixteenth `tex_depth_mips`.
fn depth_mip_tap(uv: vec2<f32>, size: vec2<i32>, level: i32) -> f32 {
  if (level <= 0) {
    return textureLoad(tex_depth, clamp(vec2<i32>(uv * vec2<f32>(size)), vec2<i32>(0), size - 1), 0).r;
  }
  let mip = level - 1;
  let s = vec2<i32>(textureDimensions(tex_depth_mips, mip));
  return textureLoad(tex_depth_mips, clamp(vec2<i32>(uv * vec2<f32>(s)), vec2<i32>(0), s - 1), mip).r;
}

// The MIP level a tap `offset_px` pixels from its pixel reads (XeGTAO's
// XE_GTAO_DEPTH_MIP_SAMPLING_OFFSET 3.3: level 0 within 14 pixels,
// each doubling of the distance a level coarser), up to `top`.
fn depth_tap_level(offset_px: f32, top: i32) -> i32 {
  return clamp(i32(round(log2(max(offset_px, 1.0)) - 3.3)), 0, top);
}

fn is_sky(d: f32) -> bool {
  return d >= fxp.cam.x * 0.999;
}

// The prepass's world normal under pixel `px`.
fn gbuffer_normal(px: vec2<i32>) -> vec3<f32> {
  let size = vec2<i32>(textureDimensions(tex_gbuffer));
  return oct_decode(textureLoad(tex_gbuffer, prepass_px(px, size), 0).xy);
}

// The surface's facing under pixel `px` as the lines compare it, and
// whether the one under `q` turns from it past `threshold`
// (line_geometry.wgsl).
fn facing_at(px: vec2<i32>) -> LineFacing {
  let size = vec2<i32>(textureDimensions(tex_depth));
  return line_facing(tex_depth, tex_gbuffer, fxp.inv_proj, prepass_px(px, size));
}

fn turned_at(f: LineFacing, q: vec2<i32>, threshold: f32) -> bool {
  let size = vec2<i32>(textureDimensions(tex_depth));
  return line_turned(f, tex_depth, tex_gbuffer, fxp.inv_proj, prepass_px(q, size), threshold);
}

// The view-space point at `uv` whose view depth is `d`.
fn view_pos(uv: vec2<f32>, d: f32) -> vec3<f32> {
  return view_point(fxp.inv_proj, uv, d);
}

// A 3x3 interleaved ordering of the AO texel (0..8, +0.5, over 9) matched
// to fs_ao_blur's and fs_gi_blur's centred 3x3 windows: every 3x3 window
// holds each of the nine rotations and offsets once with zero half-pixel
// shift and no residue on a flat surface.
fn ao_noise(px: vec2<f32>) -> f32 {
  let p = vec2<u32>(px);
  let idx = ((p.x % 3u) * 3u + (p.y % 3u) * 5u) % 9u;
  return (f32(idx) + 0.5) / 9.0;
}

// Pixels per world unit at view depth `d` (vertically).
fn pixels_per_unit(d: f32) -> f32 {
  let s = fxp.proj[1][1] * 0.5 * fxp.screen.y;
  return select(s / max(d, 1e-4), s, fxp.cam.y > 0.5);
}

// How many full-resolution pixels an AO target's texel spans in x and y:
// 1, or 2 at half resolution (crate::AoResolution), where the AO of texel
// q is searched at full-resolution pixel 2q and its depth is read there.
fn ao_divisor() -> i32 {
  return select(1, 2, fxp.ao.z > 1.5);
}

// The full-resolution pixel the AO texel at `pos` (its fragment position)
// is searched at, and that pixel's uv (the interpolated one at full
// resolution, so that path reads exactly what it always has).
fn ao_pixel(pos: vec2<f32>) -> vec2<i32> {
  return vec2<i32>(pos) * ao_divisor();
}

fn ao_uv(px: vec2<i32>, uv: vec2<f32>) -> vec2<f32> {
  return select(uv, (vec2<f32>(px) + 0.5) * fxp.screen.zw, ao_divisor() > 1);
}

@fragment
fn fs_gtao(in: VsOut) -> @location(0) vec4<f32> {
  let px = ao_pixel(in.pos.xy);
  if (is_sky(depth_at(px))) { return vec4<f32>(1.0); }
  // Stored over XeGTAO's XE_GTAO_OCCLUSION_TERM_SCALE (fxp.ao2.z): a
  // pixel's few slices overshoot 1 on open ground as often as they fall
  // short, and only the blur's mean of them is 1. Clamped here, before
  // the blur, only the shortfalls survived: a false occlusion on flat
  // ground, grain under per-pixel noise and lobes under the interleaved
  // pattern. fs_ao_blur scales it back after averaging.
  return vec4<f32>(gtao_term(in) / max(fxp.ao2.z, 1.0), 0.0, 0.0, 1.0);
}

// GTAO with the probe GI (fx.ao.w 2): r the visibility, gba the world
// bent normal (XeGTAO's, third_party/xegtao), blurred and upsampled over
// all four channels by fs_gi_blur and fs_gi_upsample, the lit shaders
// reading the probes' light along it (pbr.wgsl `ambient_normal`).
@fragment
fn fs_gtao_bent(in: VsOut) -> @location(0) vec4<f32> {
  let px = ao_pixel(in.pos.xy);
  if (is_sky(depth_at(px))) { return vec4<f32>(1.0, 0.0, 0.0, 0.0); }
  let g = gtao_bent(in);
  let world = (vec4<f32>(g.yzw, 0.0) * fxp.view).xyz;
  return vec4<f32>(g.x, world);
}

// The rotation taking unit `src` to unit `dst` applied to `x` (XeGTAO's
// XeGTAO_RotFromToMatrix, Rodrigues with the unnormalised axis).
fn gtao_rotate(src: vec3<f32>, dst: vec3<f32>, x: vec3<f32>) -> vec3<f32> {
  let a = cross(src, dst);
  let e = dot(src, dst);
  return x * e + cross(a, x) + a * (dot(a, x) / max(1.0 + e, 1e-5));
}

// The GTAO term at the AO texel `in.pos` (1 on the sky; fs_gtao, and
// fs_ssgi's occlusion with PostEffects.ao's GTAO). Skips bent-normal math.
fn gtao_term(in: VsOut) -> f32 {
  return gtao_core(in, false).x;
}

// The GTAO visibility (x) and the view-space bent normal (yzw; the normal
// itself where nothing is searched) at the AO texel `in.pos`. Jimenez et
// al. 2016, "Practical Realtime Strategies for Accurate Indirect
// Occlusion", the bent normal of its Algorithm 2 extension as XeGTAO
// computes it (MIT, third_party/xegtao/LICENSE).
fn gtao_bent(in: VsOut) -> vec4<f32> {
  return gtao_core(in, true);
}

fn gtao_core(in: VsOut, want_bent: bool) -> vec4<f32> {
  let px = ao_pixel(in.pos.xy);
  let uv = ao_uv(px, in.uv);
  let d = depth_at(px);
  if (is_sky(d)) { return vec4<f32>(1.0, 0.0, 0.0, 1.0); }
  let ortho_cam = fxp.cam.y > 0.5;
  // Linear view-space unprojection (avoids 36 full mat4x4 multiplies per pixel).
  let unproject = 1.0 / vec2<f32>(fxp.proj[0][0], fxp.proj[1][1]);
  let centre = select(
    vec2<f32>(fxp.proj[2][0], fxp.proj[2][1]),
    -vec2<f32>(fxp.proj[3][0], fxp.proj[3][1]),
    ortho_cam,
  ) * unproject;
  let ndc0 = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
  let p = vec3<f32>((ndc0 * unproject + centre) * select(d, 1.0, ortho_cam), -d);
  let n = normalize((fxp.view * vec4<f32>(gbuffer_normal(px), 0.0)).xyz);
  let v = select(normalize(-p), vec3<f32>(0.0, 0.0, 1.0), ortho_cam);
  let radius = select(fxp.ao.x, min(fxp.ao.x, fxp.ao2.x * length(p)), fxp.ao2.x > 0.0);
  let radius_px = radius * pixels_per_unit(d);
  if (radius_px < 1.0) { return vec4<f32>(1.0, n); }
  let noise = ao_noise(in.pos.xy);
  let slices = 3u;
  let steps = 6u;
  var vis = 0.0;
  var bent = vec3<f32>(0.0);
  // Loop invariants held outside the loops: the depth's size and its
  // coarsest level, and each slice's jitter.
  let dsize = vec2<i32>(textureDimensions(tex_depth));
  let top = depth_mips_top();
  for (var s = 0u; s < slices; s++) {
    let jitter = fract(noise * 4.0 + f32(s) * 0.37);
    let phi = (f32(s) + noise) * PI / f32(slices);
    // The slice's direction in the frame where the view runs along +z,
    // turned to the view ray v, so the slices are even about v. XeGTAO's
    // (cos, sin, 0) are even about the screen's axis instead, and off the
    // screen's centre their sum over a flat floor came to 0.95 to 1.03 of
    // its true visibility: a fan of false occlusion up the far ground and
    // an arch below the frame's centre. On the screen the taps march along
    // the direction the slice's line through p projects to (d(xy / -z)).
    let slice = vec2<f32>(cos(phi), sin(phi));
    let dir = gtao_rotate(vec3<f32>(0.0, 0.0, 1.0), v, vec3<f32>(slice, 0.0));
    let step = select(-p.z * dir.xy + p.xy * dir.z, dir.xy, ortho_cam);
    let omega = normalize(vec2<f32>(step.x, -step.y));
    let ortho = dir - dot(dir, v) * v;
    let axis = normalize(cross(ortho, v));
    let proj_n = n - axis * dot(n, axis);
    let proj_len = length(proj_n);
    let sign_n = sign(dot(ortho, proj_n));
    let cos_n = clamp(dot(proj_n, v) / max(proj_len, 1e-5), 0.0, 1.0);
    let ang_n = sign_n * acos(cos_n);
    let sin_n = sin(ang_n);
    let low0 = cos(ang_n + PI * 0.5);
    let low1 = cos(ang_n - PI * 0.5);
    var h0 = low0;
    var h1 = low1;
    for (var k = 1u; k <= steps; k++) {
      let t = (f32(k) - 0.5 + jitter) / f32(steps);
      // At least 1.3 pixels out (XeGTAO's pixelTooCloseThreshold), so no
      // tap reads the pixel itself.
      let offset_px = round(omega * (t * t * radius_px + 1.3));
      let offset = offset_px * fxp.screen.zw;
      // The far taps from the depth's MIP chain (XeGTAO): the 2^k
      // pixels around the tap filtered towards the farthest of them.
      let level = depth_tap_level(length(offset_px), top);
      let uv0 = uv + offset;
      let uv1 = uv - offset;
      let d0 = depth_mip_tap(uv0, dsize, level);
      let d1 = depth_mip_tap(uv1, dsize, level);
      let ndc_off = vec2<f32>(offset.x * 2.0, -offset.y * 2.0);
      let s0 = vec3<f32>(((ndc0 + ndc_off) * unproject + centre) * select(d0, 1.0, ortho_cam), -d0) - p;
      let s1 = vec3<f32>(((ndc0 - ndc_off) * unproject + centre) * select(d1, 1.0, ortho_cam), -d1) - p;
      let l0 = length(s0);
      let l1 = length(s1);
      let w0 = clamp(2.0 - 2.0 * l0 / radius, 0.0, 1.0);
      let w1 = clamp(2.0 - 2.0 * l1 / radius, 0.0, 1.0);
      h0 = max(h0, mix(low0, dot(s0 / max(l0, 1e-5), v), w0));
      h1 = max(h1, mix(low1, dot(s1 / max(l1, 1e-5), v), w1));
    }
    var a0 = -acos(clamp(h1, -1.0, 1.0));
    var a1 = acos(clamp(h0, -1.0, 1.0));
    a0 = ang_n + clamp(a0 - ang_n, -PI * 0.5, PI * 0.5);
    a1 = ang_n + clamp(a1 - ang_n, -PI * 0.5, PI * 0.5);
    let arc0 = (cos_n + 2.0 * a0 * sin_n - cos(2.0 * a0 - ang_n)) * 0.25;
    let arc1 = (cos_n + 2.0 * a1 * sin_n - cos(2.0 * a1 - ang_n)) * 0.25;
    vis += proj_len * (arc0 + arc1);
    if (want_bent) {
      // The slice's bent normal in its own frame (the view along +z), then
      // turned to the view direction.
      let t0 = (6.0 * sin(a0 - ang_n) - sin(3.0 * a0 - ang_n) + 6.0 * sin(a1 - ang_n) - sin(3.0 * a1 - ang_n)
        + 16.0 * sin_n - 3.0 * (sin(a0 + ang_n) + sin(a1 + ang_n))) / 12.0;
      let t1 = (-cos(3.0 * a0 - ang_n) - cos(3.0 * a1 - ang_n) + 8.0 * cos_n
        - 3.0 * (cos(a0 + ang_n) + cos(a1 + ang_n))) / 12.0;
      let local = vec3<f32>(slice * t0, t1);
      bent += gtao_rotate(vec3<f32>(0.0, 0.0, 1.0), v, local) * proj_len;
    }
  }
  // Not clamped to 1 (fs_gtao): the denoise averages the overshoot out.
  // The cosine-weighted visibility to XeGTAO's FinalValuePower (2.2) at
  // intensity 1: the plain visibility leaves a corner or an object's
  // foot about a sixth darker than open ground, which reads as no
  // contact at all.
  vis = max(vis / f32(slices), 0.0);
  let power = GTAO_POWER * max(fxp.ao.y, 0.0);
  if (!want_bent) {
    return vec4<f32>(pow(vis, power), n);
  }
  let bl = length(bent);
  return vec4<f32>(pow(vis, power), select(n, bent / bl, bl > 1e-5));
}

// XeGTAO's default XE_GTAO_DEFAULT_FINAL_VALUE_POWER: the power GTAO's
// visibility is raised to at intensity 1 (gtao_core). At 1 the cracks of a
// cliff and the foot of a crate lose their contact; what 2.2 takes too much
// of a pale corner, the light between its walls gives back (screen_ao.wgsl
// `open_to`).
const GTAO_POWER: f32 = 2.2;

// AoMethod::Screen: three.js-era post SSAO. A disc of 14 taps (a Vogel spiral, rotated per pixel) whose radius is a
// share of the screen width, clamp(1.6 / depth, 0.004, 0.06); a tap occludes by how much nearer the depth buffer is
// there than this pixel, against a range of 0.25 + 0.06 depth (beyond 3 ranges: a separate object in front, none).
// No normals: ground seen at a low angle occludes itself a little, as those games look. Faded out from 120 to 300 m,
// squared; ao.y scales the occlusion. Not blurred (fs_ao_blur passes it through), as the original: its per-pixel noise
// then goes through tone mapping and CAS as there, which lifts the mean of the noisy dark pixels.
fn ao_tap(uv: vec2<f32>, o: vec2<f32>, cz: f32, range: f32) -> f32 {
  let diff = cz - depth_uv(uv + o);
  return smoothstep(0.02, 0.35, diff / range) * (1.0 - smoothstep(range, range * 3.0, diff));
}
fn ao_screen(in: VsOut, cz: f32) -> f32 {
  if (cz >= 300.0) { return 1.0; }
  let rad = clamp(1.6 / cz, 0.004, 0.06);
  // The original's pixel (gl_FragCoord, rows from the bottom) and its uv offsets (y up): the same per-pixel pattern.
  let px = floor(in.pos.xy);
  let rot = ign(vec2<f32>(px.x, fxp.screen.y - 1.0 - px.y)) * 6.2832;
  let c0 = cos(rot);
  let s0 = sin(rot);
  let asp = fxp.screen.x / fxp.screen.y;
  let range = 0.25 + cz * 0.06;
  var taps = array<vec3<f32>, 14>(
    vec3<f32>(1.000000000, 0.000000000, 0.188982237), vec3<f32>(-0.737368723, 0.675490464, 0.327326835),
    vec3<f32>(0.087425267, -0.996171081, 0.422577127), vec3<f32>(0.608439408, 0.793600332, 0.500000000),
    vec3<f32>(-0.984713645, -0.174181046, 0.566946710), vec3<f32>(0.843754678, -0.536729022, 0.626783171),
    vec3<f32>(-0.259602974, 0.965715432, 0.681385144), vec3<f32>(-0.460908452, -0.887447688, 0.731925055),
    vec3<f32>(0.939321927, 0.343036905, 0.779193722), vec3<f32>(-0.924344767, 0.381558320, 0.823754471),
    vec3<f32>(0.423843914, -0.905735246, 0.866025404), vec3<f32>(0.299286276, 0.954163364, 0.906326967),
    vec3<f32>(-0.865212592, -0.501405196, 0.944911183), vec3<f32>(0.976675132, -0.214722346, 0.981980506));
  var occ = 0.0;
  for (var i = 0u; i < 14u; i++) {
    let t = taps[i];
    let o = vec2<f32>(c0 * t.x - s0 * t.y, -(s0 * t.x + c0 * t.y) * asp) * (rad * t.z);
    occ += ao_tap(in.uv, o, cz, range);
  }
  let ao = clamp(1.0 - occ / 14.0 * 0.8 * fxp.ao.y, 0.0, 1.0);
  return mix(1.0, ao * ao, 1.0 - smoothstep(120.0, 300.0, cz));
}

// Normal-oriented hemisphere SSAO: 8 fixed samples, rotated per pixel.
@fragment
fn fs_ssao(in: VsOut) -> @location(0) vec4<f32> {
  let px = ao_pixel(in.pos.xy);
  let d = depth_at(px);
  if (fxp.cam.w > 0.5 && fxp.cam.w < 1.5) { return vec4<f32>(fract(d), 0.0, 0.0, 1.0); }
  if (is_sky(d)) { return vec4<f32>(1.0); }
  return vec4<f32>(ssao_term(in), 0.0, 0.0, 1.0);
}

// The SSAO term (or the screen method's, `ao2.y`) at the AO texel
// `in.pos`, off the sky (fs_ssao, and fs_ssgi's occlusion with
// PostEffects.ao's SSAO or screen AO).
fn ssao_term(in: VsOut) -> f32 {
  let px = ao_pixel(in.pos.xy);
  let d = depth_at(px);
  if (fxp.ao2.y > 0.5) { return ao_screen(in, d); }
  let p = view_pos(ao_uv(px, in.uv), d);
  let n = normalize((fxp.view * vec4<f32>(gbuffer_normal(px), 0.0)).xyz);
  let radius = select(fxp.ao.x, min(fxp.ao.x, fxp.ao2.x * length(p)), fxp.ao2.x > 0.0);
  let a = ign(in.pos.xy) * 2.0 * PI;
  var helper = vec3<f32>(cos(a), sin(a), 0.0);
  if (abs(dot(helper, n)) > 0.95) { helper = vec3<f32>(0.0, 0.0, 1.0); }
  let t = normalize(helper - n * dot(helper, n));
  let b = cross(n, t);
  var kernel = array<vec3<f32>, 8>(
    vec3<f32>(0.53, 0.18, 0.42), vec3<f32>(-0.38, 0.47, 0.30), vec3<f32>(-0.20, -0.55, 0.52),
    vec3<f32>(0.62, -0.31, 0.21), vec3<f32>(0.10, 0.78, 0.55), vec3<f32>(-0.71, -0.12, 0.40),
    vec3<f32>(0.27, -0.83, 0.38), vec3<f32>(-0.14, 0.09, 0.95));
  var occlusion = 0.0;
  for (var i = 0u; i < 8u; i++) {
    let k = kernel[i] * (0.35 + 0.65 * f32(i + 1u) / 8.0);
    let s = p + (t * k.x + b * k.y + n * k.z) * radius;
    let clip = fxp.proj * vec4<f32>(s, 1.0);
    let ndc = clip.xy / clip.w;
    let uv = vec2<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5);
    let scene = depth_uv(uv);
    let sample_depth = -s.z;
    let range = clamp(radius / max(abs(d - scene), 1e-4), 0.0, 1.0);
    if (scene < sample_depth - 0.02 * radius) { occlusion += range; }
  }
  let ao = 1.0 - occlusion / 8.0;
  return pow(ao, max(fxp.ao.y, 0.0));
}

// The blur's answer without its taps, when it is known: 1 on the cleared
// sky. There every sky tap weighs exp(0) = 1 and holds the raw AO's 1, and
// a surface tap (nearer than 1e8 m, so with a far plane under it) weighs
// below exp(-22) = 3e-10, which sixteen of cannot move a sum of whole ones
// in f32: the 4x4 blur returns exactly 1 there too.
fn ao_blur_sky(d0: f32) -> bool {
  return is_sky_depth(d0) && fxp.cam.x < 1.0e8;
}

// A centred 3x3 normal- and depth-aware blur of the raw AO (tex_b) over
// its 3x3 interleaved noise pattern, at the AO's resolution (each texel's
// depth and normal where it was searched).
@fragment
fn fs_ao_blur(in: VsOut) -> @location(0) vec4<f32> {
  let px = vec2<i32>(in.pos.xy);
  // The screen method is not blurred (the original's post AO is used as it comes); nor are the AO debug views' (DebugView::AoDepth, AoRaw).
  if (fxp.cam.w > 0.5 && fxp.cam.w < 1.5) { return textureLoad(tex_b, px, 0); }
  // GTAO's raw term is stored over fxp.ao2.z (fs_gtao); 1 for the others.
  let term = max(fxp.ao2.z, 1.0);
  if (fxp.cam.w > 1.5 || fxp.ao2.y > 0.5) { return vec4<f32>(min(textureLoad(tex_b, px, 0).r * term, 1.0), 0.0, 0.0, 1.0); }
  let k = ao_divisor();
  let d0 = depth_at(px * k);
  if (ao_blur_sky(d0)) { return vec4<f32>(1.0, 0.0, 0.0, 1.0); }
  let n0 = gbuffer_normal(px * k);
  let size = vec2<i32>(textureDimensions(tex_b));
  let scale = max(d0 * 0.04, 1e-3);
  var sum = 0.0;
  var weight = 0.0;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let q = clamp(px + vec2<i32>(x, y), vec2<i32>(0), size - 1);
      let facing = max(dot(gbuffer_normal(q * k), n0), 0.0);
      let w = exp(-abs(depth_at(q * k) - d0) / scale) * facing * facing * facing * facing + 1e-6;
      sum += textureLoad(tex_b, q, 0).r * w;
      weight += w;
    }
  }
  return vec4<f32>(min(sum / max(weight, 1e-5) * term, 1.0), 0.0, 0.0, 1.0);
}

// Half-resolution AO (tex_b, blurred) brought to full resolution: the 2x2
// half texels around the pixel, each weighed bilinearly and by how near
// its depth (the depth where it was searched, at twice its coordinate) is
// to the pixel's, as the blur weighs its taps. Where none is near (an edge
// or a thin surface the half grid missed), the one nearest in depth.
@fragment
fn fs_ao_upsample(in: VsOut) -> @location(0) vec4<f32> {
  let px = vec2<i32>(in.pos.xy);
  let d0 = depth_at(px);
  if (ao_blur_sky(d0)) { return vec4<f32>(1.0, 0.0, 0.0, 1.0); }
  let size = vec2<i32>(textureDimensions(tex_b));
  let base = px / 2;
  // 0 on the texel's own pixel, 0.5 between two texels.
  let f = vec2<f32>(px - base * 2) * 0.5;
  let scale = max(d0 * 0.04, 1e-3);
  var sum = 0.0;
  var weight = 0.0;
  var nearest = 1.0;
  var nearest_dz = 3.4e38;
  for (var y = 0; y <= 1; y++) {
    for (var x = 0; x <= 1; x++) {
      let q = min(base + vec2<i32>(x, y), size - 1);
      let a = textureLoad(tex_b, q, 0).r;
      let dz = abs(depth_at(q * 2) - d0);
      let bilinear = select(1.0 - f.x, f.x, x == 1) * select(1.0 - f.y, f.y, y == 1);
      let w = bilinear * exp(-dz / scale);
      sum += a * w;
      weight += w;
      if (dz < nearest_dz) {
        nearest_dz = dz;
        nearest = a;
      }
    }
  }
  return vec4<f32>(select(nearest, sum / max(weight, 1e-5), weight > 1e-3), 0.0, 0.0, 1.0);
}

// Outlines inside silhouettes (a neighbour at the line width farther than
// the surface would be there) and along creases (a neighbour of about the
// same depth whose surface faces past the threshold away), in each
// object's own colour and width (tex_b: the prepass outline target,
// lighting.wgsl `outline_bytes`) or the scene's. An object's own outline
// is a hull outline: a crease is lined only where it meets another object
// (another id), never between its own faces, so a voxel, flat-shaded or
// hard-edged mesh keeps clean faces inside its silhouette.
//
// Both tests read the shapes: a crease turns the shape as well as the
// shading normal (line_geometry.wgsl line_turned), so a normal map, a
// puddle's ripples or a cobble's relief draws none, and the silhouette
// test follows the depths alone, so a far, grazing floor stays one face.
//
// "Farther than the surface would be": a surface seen at a grazing angle
// (a large ground plane) recedes fast across the screen, so its neighbour
// at the line width is farther than the pixel by more than the threshold
// without any edge between them. Where the pixel, the neighbour and the
// one opposite are one object, the opposite one gives where its surface
// goes on (surface_ahead: 1/depth is affine across a plane in screen
// space), and the test is against that depth, so a plane is lined only
// where it ends however steeply it recedes, and a curved surface only
// where it turns away faster than the threshold. A neighbour of another
// object or the sky is tested against the pixel's own depth.
//
// MaterialStyle.outlinePlace (fxp.outline.w: 0 inside, 1 outside, 2 both)
// moves the silhouette's line: inside here; outside on the pixels round
// the object (the jump flood below, fs_outline_seed to fs_outline_wide),
// so the shape keeps its own pixels and a far character is not blacked
// out by its own line; both, half each side. Creases stay inside.
//
// The line is anti-aliased by coverage: the test runs at half a pixel
// inside and outside the width and the two are averaged, so a slanted or
// fractional edge takes an intermediate value instead of a binary step.
@fragment
fn fs_outline(in: VsOut) -> @location(0) vec4<f32> {
  let px = vec2<i32>(in.pos.xy);
  let c = textureLoad(tex_a, px, 0);
  let id = outline_texel(px);
  var width = f32(id.z) / 8.0;
  let packed = (id.x << 8u) | id.y;
  var color = vec4<f32>(line_color(packed), 1.0);
  let own = width > 0.0;
  // A clump (lighting.wgsl outline_bytes: a crown, the grass, the
  // ground): lined against the sky or another id only, and by no crease
  // (two crowns' leaves at one depth are no fold).
  let clump = line_clump(packed);
  if (!own) {
    width = fxp.outline.x;
    color = fxp.outline_color;
  }
  if (width <= 0.0) { return c; }
  let d0 = depth_at(px);
  if (is_sky(d0)) { return c; }
  let f0 = facing_at(px);
  let place = u32(fxp.outline.w + 0.5);
  // The silhouette's share inside: all of it, none (outside) or half.
  let inside = select(select(width, 0.5 * width, place == 2u), 0.0, place == 1u);
  var cover = 0.0;
  for (var ring = 0; ring < 2; ring++) {
    let r = select(width + 0.5, max(width - 0.5, 1.0), ring == 0);
    let ri = select(inside + 0.5, max(inside - 0.5, 1.0), ring == 0);
    var edges = 0.0;
    for (var i = 0u; i < 8u; i++) {
      let a = f32(i) * PI * 0.25;
      let dir = vec2<f32>(cos(a), sin(a));
      // The crease test at the line's width; the silhouette's at its
      // inside share.
      let step = vec2<i32>(round(dir * r));
      let q = px + step;
      let d = depth_at(q);
      if (abs(d - d0) < d0 * fxp.outline.y * 4.0
          && !clump && !line_clump((outline_texel(q).x << 8u) | outline_texel(q).y)
          && (!own || outline_texel(q).w != id.w)
          && turned_at(f0, q, fxp.outline.z)) {
        edges += 1.0;
        continue;
      }
      if (inside <= 0.0) { continue; }
      let si = vec2<i32>(round(dir * ri));
      let qs = px + si;
      let ds = depth_at(qs);
      if (clump && !is_sky(ds) && (outline_texel(qs).w == id.w || clump_gap(px, dir, id.w))) { continue; }
      let back = px - si;
      let one = !is_sky(ds) && outline_texel(qs).w == id.w && outline_texel(back).w == id.w;
      let ahead = select(d0, surface_ahead(d0, depth_at(back)), one);
      // Full past twice the threshold, so a step that hovers about it (a
      // balcony on a far facade) fades instead of breaking into dashes.
      edges += clamp((ds / ahead - 1.0) / fxp.outline.y - 1.0, 0.0, 1.0);
    }
    cover += 0.5 * clamp(edges, 0.0, 1.0);
  }
  // A line narrower than a pixel (outlineDistance's falloff far off)
  // covers its width of it: the rings test at least a pixel out, and
  // without this a ground's far edge kept a full line along the horizon
  // (stylise-outline-ground) where the width had fallen to a tenth.
  let k = cover * color.a * clamp(width, 0.0, 1.0);
  return vec4<f32>(mix(c.rgb, drawn(color.rgb), k), c.a);
}

// --- outlines outside the silhouette: a jump flood -----------------------
//
// Wide outlines round objects (Ben Golus, "The Quest for Very Wide
// Outlines", 2020; the jump flood algorithm of Rong and Tan 2006,
// re-implemented from their descriptions): every pixel finds the nearest
// silhouette pixel of an outlined object in log2 passes, and is lined where
// that object lies in front of it within its width, the coverage from the
// true distance, so a line of any width up to 31 pixels is round at the
// corners and anti-aliased.
//
// The field (Rgba32Float, outline-jfa.a/b): x the offset to the nearest
// seed, packed ((dx + 64) + 128 (dy + 64)), -1 none; y the seed's line,
// its row and clump bit in the low 16 bits and its width in eighths of a pixel
// above them; z the seed's depth; w the pixel's own depth (carried along).

fn jfa_pack(o: vec2<i32>) -> f32 {
  return f32((o.x + 64) + 128 * (o.y + 64));
}

fn jfa_unpack(p: f32) -> vec2<i32> {
  let v = i32(p);
  return vec2<i32>(v % 128 - 64, v / 128 - 64);
}

fn jfa_field(px: vec2<i32>) -> vec4<f32> {
  return textureLoad(tex_depth, px, 0);
}

// The seeds: the pixels of an outlined object on its silhouette (a
// neighbour farther by the depth threshold than its surface would be there,
// as fs_outline tests it, another object behind or the sky), each carrying
// its line (its own, else the scene's).
@fragment
fn fs_outline_seed(in: VsOut) -> @location(0) vec4<f32> {
  let px = vec2<i32>(in.pos.xy);
  let d0 = depth_at(px);
  let none = vec4<f32>(-1.0, 0.0, 0.0, d0);
  if (is_sky(d0)) { return none; }
  let id = outline_texel(px);
  var width = f32(id.z) / 8.0;
  var packed = (id.x << 8u) | id.y;
  if (width <= 0.0) {
    width = fxp.outline.x;
    packed = 0u;
  }
  if (width <= 0.0) { return none; }
  let clump = line_clump(packed);
  if (fxp.lines.x > 0.0) {
    let w = drawn_line(px, d0, id, clump, width);
    if (w <= 0.0) { return none; }
    return vec4<f32>(jfa_pack(vec2<i32>(0)), jfa_line(packed, w), d0, d0);
  }
  var silhouette = false;
  for (var i = 0; i < 4; i++) {
    let o = select(select(vec2<i32>(0, -1), vec2<i32>(0, 1), i == 2), select(vec2<i32>(-1, 0), vec2<i32>(1, 0), i == 0), i < 2);
    let q = clamp(px + o, vec2<i32>(0), vec2<i32>(fxp.screen.xy) - 1);
    let d = depth_at(q);
    let back = clamp(px - o, vec2<i32>(0), vec2<i32>(fxp.screen.xy) - 1);
    let ahead = select(d0, surface_ahead(d0, depth_at(back)), outline_texel(back).w == id.w);
    // Farther past the threshold than the surface goes on, or another
    // object behind at all (a near hill over a far one, whose depths differ
    // by less than the threshold along much of the overlap: the line came
    // out dashed).
    if (is_sky(d) || (!clump && d > ahead * (1.0 + fxp.outline.y)) || (d > d0 && outline_texel(q).w != id.w)) { silhouette = true; }
  }
  if (!silhouette) { return none; }
  return vec4<f32>(jfa_pack(vec2<i32>(0)), jfa_line(packed, width), d0, d0);
}

// A seed's line: its row and clump bit, and its width.
fn jfa_line(packed: u32, width: f32) -> f32 {
  return f32(packed) + 65536.0 * round(clamp(width, 0.0, 31.875) * 8.0);
}

// With MaterialStyle.outlineFolds the flood draws every line, an object's
// own folds and steps as well as its silhouette, all centred on their edge
// and all before TAA: the jitter moves a seed by a part of a pixel and the
// resolve averages it, so a line is anti-aliased and holds still. (Lines
// told pixel by pixel after TAA, from depths TAA never resolved, broke into
// dashes along window frames and crawled.)
//
// A line is told over six pixels across it, three each side of the pair it
// runs between, and never from that pair alone: a bevel turns by halves, and
// a side a pixel wide is there in one row and gone in the next, so each
// broke the line into dashes. The pair with the sharpest change holds it; a
// change spread evenly over the six is a rounded shoulder and draws none.
//
// The width of the line at the pixel, 0 for none. What stands far before
// what is behind it takes the whole width, a shallow step (a frame on its
// wall) or a fold `lines.x` of it, and that thins with distance to nothing
// where a silhouette keeps its pixel: a far facade is not filled with ink.
fn drawn_line(px: vec2<i32>, d0: f32, id: vec4<u32>, clump: bool, width: f32) -> f32 {
  // The least step that is an edge: a centimetre, and what a pixel spans
  // far off; and the one that is a silhouette.
  let least = 0.012 + 2.0 * d0 / (fxp.proj[1][1] * fxp.screen.y);
  let most = d0 * fxp.outline.y;
  var far = 1.0;
  if (fxp.lines.y > 0.0) { far = min(fxp.lines.z * fxp.lines.y / (d0 * width), 1.0); }
  let fold = width * fxp.lines.x * far;
  var w = 0.0;
  for (var i = 0; i < 4; i++) {
    let o = select(select(vec2<i32>(0, -1), vec2<i32>(0, 1), i == 2), select(vec2<i32>(-1, 0), vec2<i32>(1, 0), i == 0), i < 2);
    let q = px + o;
    let d = depth_at(q);
    let sky = is_sky(d);
    let ahead = surface_ahead(d0, depth_at(px - o));
    if (clump) {
      // Round the crown, never round the sky between its leaves; and the
      // ground's own ridges (the ground is clump 0).
      if (((sky || (outline_texel(q).w != id.w && d > d0 + most)) && !clump_gap(px, vec2<f32>(o), id.w))
          || (id.w == 0u && !sky && d > ahead * (1.0 + 2.0 * fxp.outline.y))) {
        w = max(w, line_room(px, o, d0, width));
      }
      continue;
    }
    if (sky || d > ahead + most) {
      w = max(w, line_room(px, o, d0, width));
      continue;
    }
    // 1/depth falls evenly along a plane: what it falls beyond the pace of
    // the near side is the step.
    var inv: array<f32, 6>;
    for (var k = 0; k < 6; k++) { inv[k] = 1.0 / depth_at(px + (k - 2) * o); }
    let near = inv[0] - inv[1];
    let here = inv[2] - inv[3];
    let beyond = inv[4] - inv[5];
    let fall = inv[0] - inv[5];
    let gap = d0 * d0 * (fall - 5.0 * near);
    let rise = d0 * d0 * (5.0 * beyond - fall);
    if (gap > least && here > near && here > inv[1] - inv[2] && here >= inv[3] - inv[4] && here >= beyond) {
      let sharp = smoothstep(0.28, 0.45, (here - near) / max(fall - 5.0 * near, 1e-9));
      w = max(w, sharp * mix(fold * smoothstep(least, least * 1.5, gap), width, smoothstep(0.5 * most, most, gap)));
    }
    // One side of the fold alone holds its line.
    if (i % 2 == 0 && max(gap, rise) < least * 1.5 && !line_clump((outline_texel(q).x << 8u) | outline_texel(q).y)) {
      w = max(w, fold * fold_along(px, o));
    }
  }
  return w;
}

// How sharply the surface folds between `px` and its neighbour along `o`, 0
// to 1: where it turns the most of the six pixels across, and past the
// threshold over them. The shape turns with its normals, as in line_turned.
fn fold_at(px: vec2<i32>, o: vec2<i32>) -> f32 {
  let b = gbuffer_normal(px);
  let c = gbuffer_normal(px + o);
  let turn = dot(b, c);
  if (turn >= 0.9) { return 0.0; }
  let far_a = gbuffer_normal(px - 2 * o);
  let a = gbuffer_normal(px - o);
  let e = gbuffer_normal(px + 2 * o);
  let far_e = gbuffer_normal(px + 3 * o);
  if (1.0 - dot(far_a, far_e) <= fxp.outline.z) { return 0.0; }
  if (turn >= dot(far_a, a) || turn >= dot(a, b) || turn > dot(c, e) || turn > dot(e, far_e)) { return 0.0; }
  let size = vec2<i32>(textureDimensions(tex_depth));
  let from_shape = shape_normal(tex_depth, fxp.inv_proj, prepass_px(px - 2 * o, size));
  let to_shape = shape_normal(tex_depth, fxp.inv_proj, prepass_px(px + 3 * o, size));
  if (1.0 - dot(from_shape, to_shape) <= 0.1 * fxp.outline.z) { return 0.0; }
  return smoothstep(0.1, 0.28, 1.0 - turn);
}

// fold_at where the fold runs on to both sides: a pixel that turns alone, on a
// grazing board or a far frame, is a speck, not a line.
fn fold_along(px: vec2<i32>, o: vec2<i32>) -> f32 {
  var f = fold_at(px, o);
  let along = vec2<i32>(o.y, o.x);
  for (var s = -1; s <= 1 && f > 0.0; s += 2) {
    let q = px + s * along;
    f = min(f, max(fold_at(q, o), max(fold_at(q - o, o), fold_at(q + o, o))));
  }
  return f;
}

// `width` where the thing under `px` leaves room for it behind its edge
// towards `o`: a bar or a petal a few pixels wide keeps its colour between
// its two lines.
fn line_room(px: vec2<i32>, o: vec2<i32>, d0: f32, width: f32) -> f32 {
  for (var k = 1; k < 7; k++) {
    if (depth_at(px - k * o) > d0 * (1.0 + fxp.outline.y)) { return min(width, max(0.6 * f32(k), 0.7)); }
  }
  return width;
}

// The stroke over the field of `drawn_line`: half the width each side of
// the edge, over nothing that stands before it.
fn drawn_stroke(c: vec4<f32>, r: vec4<f32>, o: vec2<i32>) -> vec4<f32> {
  if (r.w < r.z * (1.0 - fxp.outline.y)) { return c; }
  let line = u32(r.y);
  let width = f32(line >> 16u) / 8.0;
  let k = min(width, 1.0) * clamp(0.5 * max(width, 1.0) - length(vec2<f32>(o)) + 0.5, 0.0, 1.0);
  return vec4<f32>(mix(c.rgb, drawn(line_color(line & 65535u)), k), c.a);
}

// How near a seed at `o` lies: to the edge of its stroke where lines of
// several widths meet (drawn_line), so a thin one cuts none out of a wide.
fn jfa_distance(o: vec2<i32>, line: f32) -> f32 {
  return length(vec2<f32>(o)) - select(0.0, floor(line / 65536.0) / 16.0, fxp.lines.x > 0.0);
}

// One jump of `k` pixels: the nearest seed among the pixel's own and its
// eight neighbours' at k.
fn jfa_step(px: vec2<i32>, k: i32) -> vec4<f32> {
  let size = vec2<i32>(fxp.screen.xy);
  let here = jfa_field(px);
  var best = here;
  var best_d = 1e9;
  if (here.x >= 0.0) { best_d = jfa_distance(jfa_unpack(here.x), here.y); }
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      if (x == 0 && y == 0) { continue; }
      let step = vec2<i32>(x, y) * k;
      let q = px + step;
      if (any(q < vec2<i32>(0)) || any(q >= size)) { continue; }
      let r = jfa_field(q);
      if (r.x < 0.0) { continue; }
      let o = jfa_unpack(r.x) + step;
      if (any(abs(o) > vec2<i32>(63))) { continue; }
      let d = jfa_distance(o, r.y);
      if (d < best_d) {
        best_d = d;
        best = vec4<f32>(jfa_pack(o), r.y, r.z, here.w);
      }
    }
  }
  return best;
}

@fragment
fn fs_jfa_16(in: VsOut) -> @location(0) vec4<f32> { return jfa_step(vec2<i32>(in.pos.xy), 16); }
@fragment
fn fs_jfa_8(in: VsOut) -> @location(0) vec4<f32> { return jfa_step(vec2<i32>(in.pos.xy), 8); }
@fragment
fn fs_jfa_4(in: VsOut) -> @location(0) vec4<f32> { return jfa_step(vec2<i32>(in.pos.xy), 4); }
@fragment
fn fs_jfa_2(in: VsOut) -> @location(0) vec4<f32> { return jfa_step(vec2<i32>(in.pos.xy), 2); }
@fragment
fn fs_jfa_1(in: VsOut) -> @location(0) vec4<f32> { return jfa_step(vec2<i32>(in.pos.xy), 1); }

// The line outside: a pixel behind its nearest seed (or the sky) within the
// seed's width (half of it with place both), covered by how far inside the
// width its distance to the seed pixel's edge lies.
@fragment
fn fs_outline_wide(in: VsOut) -> @location(0) vec4<f32> {
  let px = vec2<i32>(in.pos.xy);
  let c = textureLoad(tex_a, px, 0);
  let r = jfa_field(px);
  if (r.x < 0.0) { return c; }
  let o = jfa_unpack(r.x);
  if (fxp.lines.x > 0.0) { return drawn_stroke(c, r, o); }
  if (o.x == 0 && o.y == 0) { return c; }
  // Behind the seed: the sky, farther past the threshold, or another object
  // (as fs_outline_seed: the seed lies at px + o).
  let other = r.w > r.z && outline_texel(px + o).w != outline_texel(px).w;
  let line = u32(r.y);
  // A clump's line (the seed's) falls on the sky or another object only,
  // and never in a gap between its own leaves.
  let clump = line_clump(line);
  if (!(is_sky(r.w) || (!clump && r.w > r.z * (1.0 + fxp.outline.y)) || other)) { return c; }
  if (clump && clump_gap(px + o, -normalize(vec2<f32>(o)), outline_texel(px + o).w)) { return c; }
  var width = f32(line >> 16u) / 8.0;
  if (u32(fxp.outline.w + 0.5) == 2u) { width *= 0.5; }
  let packed = line & 65535u;
  let color = line_color(packed);
  let dist = length(vec2<f32>(o)) - 0.5;
  let k = clamp(width - dist + 0.5, 0.0, 1.0);
  return vec4<f32>(mix(c.rgb, drawn(color), k), c.a);
}

// Where the surface at a pixel of depth `d0` goes on one step ahead, from
// the depth `back` one step behind: on a plane 1/depth is affine in screen
// space. Never nearer than d0 nor farther than twice it (in the last
// pixels before its horizon the plane's own depth runs away, and a step
// to a farther surface there is still an edge: the ground's far end); d0
// itself when the step behind is sky, not nearer, or less than half as
// deep (no receding plane to follow).
fn surface_ahead(d0: f32, back: f32) -> f32 {
  if (is_sky(back) || back >= d0 || back < d0 * 0.5) { return d0; }
  let inv = 2.0 / d0 - 1.0 / back;
  return select(d0 * 2.0, clamp(1.0 / inv, d0, d0 * 2.0), inv > 0.5 / d0);
}

// A line's colour from its 16 bits (lighting.wgsl outline_bytes: its row,
// the clump bit in it): the scene's, or the table's (post/line_colors.rs,
// 256 rows to a line of texels), in the depth pyramid's slot.
fn line_color(packed: u32) -> vec3<f32> {
  let row = ((packed >> 6u) << 5u) | (packed & 31u);
  if (row == 0u) { return fxp.outline_color.rgb; }
  return textureLoad(tex_depth_mips, vec2<u32>(row & 255u, row >> 8u), 0).rgb;
}

// A drawn colour (a line's, a depth band's, the fog of war's) as the HDR target holds it. It is ink, not light: what the
// meter does to the scene's light is undone (frame.wgsl `unmetered`), so a dark one stays dark at night; the camera's own
// exposure stays on it.
fn drawn(color: vec3<f32>) -> vec3<f32> {
  return color * fxp.exposure.x * fxp.exposure.w;
}

// Whether the clump `id` goes on beyond its edge at `px` towards `dir`: a
// gap between a crown's leaves, which shows what stands behind it and is
// no silhouette of the crown. Looked for a 120th and a 36th of the
// frame's height out (6 and 20 px at 720p); the ground (id 0) has none.
fn clump_gap(px: vec2<i32>, dir: vec2<f32>, id: u32) -> bool {
  if (id == 0u) { return false; }
  let near = px + vec2<i32>(round(dir * fxp.screen.y / 120.0));
  let far = px + vec2<i32>(round(dir * fxp.screen.y / 36.0));
  return outline_texel(near).w == id || outline_texel(far).w == id;
}

// Whether a line's 16 bits are a clump's.
fn line_clump(packed: u32) -> bool {
  return (packed & 32u) != 0u;
}

// The outline target's bytes at `px` (clamped to the image).
fn outline_texel(px: vec2<i32>) -> vec4<u32> {
  let size = vec2<i32>(textureDimensions(tex_b));
  return vec4<u32>(round(textureLoad(tex_b, clamp(px, vec2<i32>(0), size - 1), 0) * 255.0));
}

// Extrema of every non-sky pixel, stored in log
// space so RGBA16F covers the entire camera range without overflow.
@fragment
fn fs_depth_range(in: VsOut) -> @location(0) vec4<f32> {
  let tile = vec2<u32>(in.pos.xy);
  let size = textureDimensions(tex_depth);
  let start = tile * size / 64u;
  let end = (tile + 1u) * size / 64u;
  var lo = FP16_MAX;
  var hi = -FP16_MAX;
  for (var y = start.y; y < end.y; y++) {
    for (var x = start.x; x < end.x; x++) {
      let d = textureLoad(tex_depth, vec2<i32>(i32(x), i32(y)), 0).r;
      if (!is_sky(d) && d > 0.0) {
        lo = min(lo, log2(d));
        hi = max(hi, log2(d));
      }
    }
  }
  return vec4<f32>(lo, hi, 0.0, 1.0);
}

@fragment
fn fs_depth_range_reduce(in: VsOut) -> @location(0) vec4<f32> {
  let start = vec2<i32>(in.pos.xy) * 8;
  var lo = FP16_MAX;
  var hi = -FP16_MAX;
  for (var y = 0; y < 8; y++) {
    for (var x = 0; x < 8; x++) {
      let range = textureLoad(tex_a, start + vec2<i32>(x, y), 0).rg;
      lo = min(lo, range.x);
      hi = max(hi, range.y);
    }
  }
  return vec4<f32>(lo, hi, 0.0, 1.0);
}

// Flat colour bands by depth (stylise.rs DepthBands): the scene between
// near and far cut into `bands` layers; the first is the near colour, the
// last the far colour (from near + (bands - 1) / bands of the range, and
// everything beyond far), those between step evenly from one to the other
// in lightness, chroma and hue (`band_color`), never through grey; the sky
// stays. `flatten` 1 replaces the shading with the band's colour (layered
// silhouettes); 0 tints the lit scene: its own colour times the band's at
// unit luminance, so its shading, its value and its own hues show through
// a coloured filter.
@fragment
fn fs_depth_bands(in: VsOut) -> @location(0) vec4<f32> {
  let px = vec2<i32>(in.pos.xy);
  let c = textureLoad(tex_a, px, 0);
  let d = depth_at(px);
  if (is_sky(d) || fxp.bands.x < 2.0) { return c; }
  let n = fxp.bands.x;
  var t = clamp((d - fxp.bands.y) / max(fxp.bands.z - fxp.bands.y, 1e-3), 0.0, 1.0);
  if (fxp.bands_near.w > 0.5) {
    let range = textureLoad(tex_b, vec2<i32>(0), 0).rg;
    t = clamp((log2(max(d, 1e-6)) - range.x) / max(range.y - range.x, 1e-3), 0.0, 1.0);
  }
  let band = min(floor(t * n), n - 1.0) / (n - 1.0);
  let color = band_color(fxp.bands_near.rgb, fxp.bands_far.rgb, band);
  let tinted = c.rgb * color / max(dot(color, LUMA), 1e-4);
  return vec4<f32>(mix(tinted, drawn(color), fxp.bands.w), c.a);
}

// A view-space point in the frame's world space (`fxp.view` is rigid).
fn world_of_view(v: vec3<f32>) -> vec3<f32> {
  let turn = mat3x3<f32>(fxp.view[0].xyz, fxp.view[1].xyz, fxp.view[2].xyz);
  return (v - fxp.view[3].xyz) * turn;
}

// Fog of war (post/sight.rs): the lit image under a team's sight map
// (tex_b: a texel per cell, 0 unseen, a half explored, 1 seen, read
// bilinearly so a cell's edge is a ramp a cell wide). What the team sees
// stays; what it has only explored shows through at `explored`; the rest
// is the fog's colour. On the ground the pixel's surface decides (the sky
// stays); in the x, y plane where its ray meets z = 0. Outside the map
// nothing is covered.
@fragment
fn fs_sight(in: VsOut) -> @location(0) vec4<f32> {
  let px = vec2<i32>(in.pos.xy);
  let c = textureLoad(tex_a, px, 0);
  if (fxp.sight[2].x < 0.5) { return c; }
  let uv_px = (vec2<f32>(px) + 0.5) * fxp.screen.zw;
  var at: vec2<f32>;
  if (fxp.sight[2].y > 0.5) {
    let a = world_of_view(view_pos(uv_px, fxp.cam.z));
    let b = world_of_view(view_pos(uv_px, fxp.cam.x));
    if (abs(a.z - b.z) < 1e-6) { return c; }
    at = mix(a, b, a.z / (a.z - b.z)).xy;
  } else {
    let d = depth_at(px);
    if (is_sky(d)) { return c; }
    at = world_of_view(view_pos(uv_px, d)).xz;
  }
  let uv = (at - fxp.sight[0].xy) * fxp.sight[0].zw;
  if (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { return c; }
  let level = textureSampleLevel(tex_b, fx_linear, uv, 0.0).r;
  let explored = fxp.sight[1].w;
  let shown = mix(explored * min(2.0 * level, 1.0), 1.0, max(2.0 * level - 1.0, 0.0));
  return vec4<f32>(mix(drawn(fxp.sight[1].rgb), c.rgb, shown), c.a);
}

// The colour `t` of the way from `a` to `b` (linear RGB) in OkLCh:
// lightness and chroma straight, hue the short way round (a grey end takes
// the other's hue), so a plum to gold ramp passes through rose and amber
// rather than the grey-brown a straight line in RGB or Oklab crosses.
fn band_color(a: vec3<f32>, b: vec3<f32>, t: f32) -> vec3<f32> {
  if (t <= 0.0) { return a; }
  if (t >= 1.0) { return b; }
  let la = oklab_encode(a);
  let lb = oklab_encode(b);
  let ca = length(la.yz);
  let cb = length(lb.yz);
  var ha = atan2(la.z, la.y);
  var hb = atan2(lb.z, lb.y);
  if (ca < 1e-4) { ha = hb; }
  if (cb < 1e-4) { hb = ha; }
  var dh = hb - ha;
  if (dh > PI) { dh -= 2.0 * PI; }
  if (dh < -PI) { dh += 2.0 * PI; }
  let h = ha + dh * t;
  let chroma = mix(ca, cb, t);
  return max(oklab_decode(vec3<f32>(mix(la.x, lb.x, t), chroma * cos(h), chroma * sin(h))), vec3<f32>(0.0));
}

// The signed circle of confusion in half-resolution pixels (near < 0): uses
// physical thin-lens scaling (`f / d`) outside the focus band so foreground
// objects approaching the lens blur rapidly while far backgrounds saturate
// naturally, or a screen-row band under tilt-shift (`dof2.y`).
fn coc(d: f32, y: f32) -> f32 {
  var off = d - fxp.dof.x;
  var band = fxp.dof.y;
  let tilt_shift = fxp.dof2.y > 0.0;
  if (tilt_shift) {
    off = 0.5 - y;
    band = fxp.dof2.y;
  }
  let focal = max(fxp.dof.x, band);
  let lens_scale = select(focal / max(d, 0.1), 1.0, tilt_shift);
  let excess = max(abs(off) - band, 0.0) * lens_scale;
  let blur = clamp(excess / max(band * fxp.dof.w, 1e-3), 0.0, 1.0) * fxp.dof.z * 0.5;
  return select(blur, -blur, off < 0.0);
}

// Half resolution: CoC-weighted 2x2 downsample of the lit image and its circle
// of confusion so sharp foreground edges do not contaminate blurred background.
@fragment
fn fs_dof_coc(in: VsOut) -> @location(0) vec4<f32> {
  let full = vec2<i32>(in.pos.xy) * 2;
  let max_p = vec2<i32>(textureDimensions(tex_a)) - 1;
  var cols: array<vec3<f32>, 4>;
  var cocs: array<f32, 4>;
  var min_coc = 1e30;
  var max_abs_coc = -1.0;
  var dominant_coc = 0.0;
  for (var i = 0; i < 4; i++) {
    let q = full + vec2<i32>(i & 1, i >> 1u);
    cols[i] = textureLoad(tex_a, clamp(q, vec2<i32>(0), max_p), 0).rgb;
    let ci = coc(depth_at(q), in.uv.y);
    cocs[i] = ci;
    min_coc = min(min_coc, ci);
    if (abs(ci) > max_abs_coc) {
      max_abs_coc = abs(ci);
      dominant_coc = ci;
    }
  }
  let out_coc = select(dominant_coc, min_coc, min_coc < 0.0);
  var col_sum = vec3<f32>(0.0);
  var w_sum = 0.0;
  for (var i = 0; i < 4; i++) {
    let same_field = select(0.1, 1.0, (cocs[i] < 0.0) == (out_coc < 0.0));
    let w = same_field / (1.0 + abs(cocs[i] - out_coc));
    col_sum += cols[i] * w;
    w_sum += w;
  }
  return vec4<f32>(col_sum / max(w_sum, 1e-4), out_coc);
}

// The gather: IGN-rotated golden-angle disc with separated near-field and
// far-field accumulation (near taps bleed over sharp pixels; far taps do not
// bleed into foreground halos).
@fragment
fn fs_dof_blur(in: VsOut) -> @location(0) vec4<f32> {
  let size = vec2<f32>(textureDimensions(tex_a));
  let inv_size = 1.0 / size;
  let center = sample_exact(tex_a, fx_linear, in.uv);
  let c0 = center.a;
  let taps = u32(fxp.dof2.x);
  let max_r = fxp.dof.z * 0.5;
  let c0_lum = dot(center.rgb, LUMA);
  let c0_boost = 1.0 + 2.0 * clamp(c0_lum - 1.0, 0.0, 4.0);
  var far_sum = select(vec3<f32>(0.0), center.rgb * c0_boost, c0 >= 0.0);
  var far_w = select(0.0, c0_boost, c0 >= 0.0);
  var near_sum = select(vec3<f32>(0.0), center.rgb * c0_boost, c0 < 0.0);
  var near_w = select(0.0, c0_boost, c0 < 0.0);
  var near_hits = select(0.0, 1.0, c0 < 0.0);
  // Incremental golden-angle rotation with per-pixel IGN jitter breaks spiral banding.
  const GA_COS: f32 = -0.73736888;
  const GA_SIN: f32 = 0.67549029;
  let rot = ign(in.pos.xy) * 2.0 * PI;
  var dir = vec2<f32>(cos(rot), sin(rot));
  let inv_taps = 1.0 / f32(max(taps, 1u));
  for (var k = 0u; k < taps; k++) {
    let r = sqrt((f32(k) + 0.5) * inv_taps) * max_r;
    let uv = in.uv + dir * (r * inv_size);
    dir = vec2<f32>(dir.x * GA_COS - dir.y * GA_SIN, dir.x * GA_SIN + dir.y * GA_COS);
    let s = textureSampleLevel(tex_a, fx_linear, uv, 0.0);
    let cs = s.a;
    // Bright taps weigh more: visible bokeh.
    let lum = dot(s.rgb, LUMA);
    let boost = 1.0 + 2.0 * clamp(lum - 1.0, 0.0, 4.0);
    if (cs < 0.0) {
      let w = clamp(-cs - r + 1.0, 0.0, 1.0);
      near_sum += s.rgb * w * boost;
      near_w += w * boost;
      near_hits += w;
    } else {
      let reach = min(cs, max(c0, 0.0));
      let w = clamp(reach - r + 1.0, 0.0, 1.0);
      far_sum += s.rgb * w * boost;
      far_w += w * boost;
    }
  }
  let far_col = select(center.rgb, far_sum / max(far_w, 1e-4), far_w > 1e-4);
  let near_col = select(far_col, near_sum / max(near_w, 1e-4), near_w > 1e-4);
  let near_cover = clamp(near_hits * inv_taps * 3.0, 0.0, 1.0);
  let col = mix(far_col, near_col, select(near_cover, 1.0, c0 < 0.0));
  let a = max(clamp(abs(c0) - 0.5, 0.0, 1.0), near_cover);
  return vec4<f32>(col, a);
}

// The gather's post-filter (half resolution): its taps lie about
// `max_r sqrt(pi / taps)` apart, so a small bright source reaches a pixel
// through a few of them and shows as the tap pattern. A 1-2-1 tent of taps
// half that spacing apart cancels the pattern's frequency (less where the
// pixel's own disc, its circle of confusion or the near field's cover over
// it, is smaller), and leaves a smooth disc. Taps weigh by how blurred they
// are, so a sharp neighbour does not bleed into the blur.
@fragment
fn fs_dof_fill(in: VsOut) -> @location(0) vec4<f32> {
  let inv_size = 1.0 / vec2<f32>(textureDimensions(tex_a));
  let center = sample_exact(tex_a, fx_linear, in.uv);
  let max_r = fxp.dof.z * 0.5;
  let spacing = max_r * sqrt(PI / max(fxp.dof2.x, 1.0));
  let own = max(abs(sample_exact(tex_b, fx_linear, in.uv).a), center.a * max_r);
  let d = 0.5 * min(spacing, own);
  if (d < 0.25) { return center; }
  var sum = vec3<f32>(0.0);
  var weight = 0.0;
  for (var j = -1; j <= 1; j++) {
    for (var i = -1; i <= 1; i++) {
      let s = textureSampleLevel(tex_a, fx_linear, in.uv + vec2<f32>(f32(i), f32(j)) * (d * inv_size), 0.0);
      let w = f32((2 - abs(i)) * (2 - abs(j))) * max(s.a, 1e-3);
      sum += s.rgb * w;
      weight += w;
    }
  }
  return vec4<f32>(sum / weight, center.a);
}

@fragment
fn fs_dof_composite(in: VsOut) -> @location(0) vec4<f32> {
  let sharp = textureLoad(tex_a, vec2<i32>(in.pos.xy), 0);
  let b = sample_exact(tex_b, fx_linear, in.uv);
  // A pixel drawn as given (a camera's background texture, an
  // untonemapped sprite: its alpha below 1) is no part of the lens's scene.
  return vec4<f32>(mix(sharp.rgb, b.rgb, b.a * select(1.0, clamp(sharp.a * fxp.dof2.z, 0.0, 1.0), fxp.dof2.z > 0.5)), sharp.a);
}

// Three eight-tap radial stages cover 8^3 positions using 24 reads. In logarithmic radius
// the three strides are exactly 1, 8, 64: composing scales adds offsets,
// without changing the requested 1-strength .. 1+strength footprint.
fn zoom_jitter(pixel: vec2<f32>) -> f32 {
  let p = vec2<u32>(pixel);
  var h = p.x * 1664525u + p.y * 1013904223u;
  h = (h ^ (h >> 16u)) * 2246822519u;
  h = (h ^ (h >> 13u)) * 3266489917u;
  return (f32((h ^ (h >> 16u)) >> 8u) + 0.5) / 16777216.0;
}

fn zoom_stage(in: VsOut, stride: f32, coarse: bool) -> vec4<f32> {
  let strength = abs(fxp.blur.y);
  let low = log(max(1.0 - strength, 1e-4));
  let high = log(1.0 + strength);
  let step = (high - low) * stride / 512.0;
  let centre = select(0.0, (low + high) * 0.5, coarse);
  // Stratify the fine stages independently. The coarse stage integrates
  // their contiguous intervals at their centres: jittering entire intervals
  // by a coarse stride turns the fading tip into large stochastic cells.
  let jitter = zoom_jitter(in.uv * fxp.screen.xy + vec2<f32>(stride * 73.0, stride * 151.0));
  let offset = select(jitter, 0.5, coarse);
  var factor = exp(centre + step * (offset - 4.0));
  let ratio = exp(step);
  var sum = vec3<f32>(0.0);
  var total = 0.0;
  for (var i = 0u; i < 8u; i++) {
    let uv = fxp.blur.zw + (in.uv - fxp.blur.zw) * factor;
    let t = (factor - 1.0) / max(strength, 1e-4);
    let weight = select(1.0, max(1.0 - abs(t), 0.0), coarse);
    sum += textureSampleLevel(tex_a, fx_linear, uv, 0.0).rgb * weight;
    total += weight;
    factor *= ratio;
  }
  var alpha = 1.0;
  if (coarse) { alpha = textureLoad(tex_b, vec2<i32>(in.pos.xy), 0).a; }
  return vec4<f32>(sum / max(total, 1e-6), alpha);
}

@fragment
fn fs_zoom_fine(in: VsOut) -> @location(0) vec4<f32> { return zoom_stage(in, 1.0, false); }
@fragment
fn fs_zoom_middle(in: VsOut) -> @location(0) vec4<f32> { return zoom_stage(in, 8.0, false); }
@fragment
fn fs_zoom_coarse(in: VsOut) -> @location(0) vec4<f32> { return zoom_stage(in, 64.0, true); }
// Spin and directional keep their original single-pass sampling. A zoom
// of strength >= 1 crosses the centre (negative radius); retain direct
// stratified integration there, which cannot be factored in log radius.
@fragment
fn fs_screen_blur(in: VsOut) -> @location(0) vec4<f32> {
  let kind = u32(fxp.blur.x);
  var n = max(u32(fxp.blur2.x), 1u);
  let c = fxp.blur.zw;
  let to_px = fxp.screen.xy;
  let rel = (in.uv - c) * to_px;
  var offset = 0.5;
  if (kind == 1u) {
    n = max(n, u32(clamp(ceil(2.0 * abs(fxp.blur.y) * length(rel)), 1.0, 256.0)));
    offset = zoom_jitter(in.pos.xy);
  }
  var sum = vec3<f32>(0.0);
  var total = 0.0;
  for (var i = 0u; i < n; i++) {
    let t = (f32(i) + offset) / f32(n) * 2.0 - 1.0;
    var uv = in.uv;
    var w = 1.0 - abs(t);
    if (kind == 1u) {
      uv = in.uv + (c - in.uv) * (fxp.blur.y * t);
    } else if (kind == 2u) {
      let a = fxp.blur.y * t;
      let r = vec2<f32>(rel.x * cos(a) - rel.y * sin(a), rel.x * sin(a) + rel.y * cos(a));
      uv = c + r / to_px;
    } else {
      uv = in.uv + fxp.blur2.yz * t;
      w = exp(-2.0 * t * t);
    }
    sum += textureSampleLevel(tex_a, fx_linear, uv, 0.0).rgb * w;
    total += w;
  }
  return vec4<f32>(sum / max(total, 1e-6), textureLoad(tex_a, vec2<i32>(in.pos.xy), 0).a);
}
