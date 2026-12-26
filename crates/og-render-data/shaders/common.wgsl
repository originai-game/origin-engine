// What any shader may call, after the hashes (hash.wgsl): one copy each of
// pi, the octahedral map of unit vectors, the triangle that covers the
// screen, the view-space point under a pixel and interleaved gradient
// noise. Pure functions: a module that reads its own uniform passes it in.
// The library's files are LIBRARY_WGSL, which the frame group's text
// starts with (FRAME_WGSL) and a module without the frame group puts first.

// Pi, a full turn (2*pi), and 1/pi as f32.
const PI: f32 = 3.141592653589793;
const TAU: f32 = 6.283185307179586;
const INV_PI: f32 = 0.3183098861837907;
// Jimenez's per-frame interleaved gradient noise shift (pixels per frame).
const IGN_FRAME_SHIFT: f32 = 5.588238;

// Classify the exponent bits, not a floating comparison (which may assume
// finite operands). Neither min nor clamp is a NaN filter on all hosts.
const FP16_MAX: f32 = 65504.0;
fn finite(v: f32) -> bool { return (bitcast<u32>(v) & 0x7f800000u) != 0x7f800000u; }
fn finite_or(v: f32, fallback: f32) -> f32 { return select(fallback, v, finite(v)); }

// Keep finite values (including negative wide-gamut channels), map +Inf to
// FP16_MAX so tone curves roll it off instead of producing NaN, and zero NaN/-Inf.
fn finite_pos(v: f32) -> f32 {
  let b = bitcast<u32>(v);
  if ((b & 0x7f800000u) != 0x7f800000u) { return v; }
  return select(0.0, FP16_MAX, b == 0x7f800000u);
}

fn finite_pos3(v: vec3<f32>) -> vec3<f32> {
  return vec3<f32>(finite_pos(v.x), finite_pos(v.y), finite_pos(v.z));
}

// At an HDR/history write, also prevent overflow in the f32 -> f16 store.
fn finite_half(v: vec4<f32>) -> vec4<f32> {
  return clamp(vec4<f32>(finite_or(v.x, 0.0), finite_or(v.y, 0.0),
    finite_or(v.z, 0.0), finite_or(v.w, 0.0)), vec4<f32>(-FP16_MAX), vec4<f32>(FP16_MAX));
}

fn finite_half3(v: vec3<f32>) -> vec3<f32> {
  return clamp(vec3<f32>(finite_or(v.x, 0.0), finite_or(v.y, 0.0), finite_or(v.z, 0.0)),
    vec3<f32>(-FP16_MAX), vec3<f32>(FP16_MAX));
}

// Texel `i` of a data texture (data_texture.rs): an array a vertex stage
// reads, DATA_WIDTH 16-byte texels a row, since a vertex stage may read no
// storage under WebGPU's compatibility mode.
const DATA_WIDTH: u32 = 1024u;
fn data_at(i: u32) -> vec2<u32> {
  return vec2<u32>(i % DATA_WIDTH, i / DATA_WIDTH);
}

// Safe normalization that returns `fallback` instead of NaN on degenerate vectors.
fn safe_normalize(v: vec3<f32>, fallback: vec3<f32>) -> vec3<f32> {
  let l2 = dot(v, v);
  return select(fallback, v * inverseSqrt(max(l2, 1e-30)), l2 > 1e-20);
}

fn safe_normalize2(v: vec2<f32>, fallback: vec2<f32>) -> vec2<f32> {
  let l2 = dot(v, v);
  return select(fallback, v * inverseSqrt(max(l2, 1e-30)), l2 > 1e-20);
}

// Median of three scalars (MSDF text/icon distance evaluation).
fn median3(r: f32, g: f32, b: f32) -> f32 {
  return max(min(r, g), min(max(r, g), b));
}

// Octahedral encoding of a unit vector into -1..1 (two channels): the
// G-buffer's normals, the probes' maps, a compact vertex's normal
// (compact.rs `oct_encode` is the same map).
fn oct_encode(n: vec3<f32>) -> vec2<f32> {
  let p = n.xy / (abs(n.x) + abs(n.y) + abs(n.z));
  if (n.z >= 0.0) { return p; }
  return (1.0 - abs(p.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), p >= vec2<f32>(0.0));
}

// The unit vector `oct_encode` mapped to `e`.
fn oct_decode(e: vec2<f32>) -> vec3<f32> {
  var n = vec3<f32>(e, 1.0 - abs(e.x) - abs(e.y));
  if (n.z < 0.0) {
    n = vec3<f32>((1.0 - abs(n.yx)) * select(vec2<f32>(-1.0), vec2<f32>(1.0), n.xy >= vec2<f32>(0.0)), n.z);
  }
  return normalize(n);
}

// The outline target's bytes of an object without a line of its own, whose
// foot blends into the ground (seam_ground.wgsl): in place of the colour no
// pass reads at width 0, the band's `reach` (metres, to 2, finer when
// narrow) in the top 6 bits and its `strength` in the next 4, then the
// clump bit (lighting.wgsl `outline_bytes`) and `join_bits`.
fn seam_bytes(reach: f32, strength: f32, object: u32, clump: bool, join: u32) -> vec4<f32> {
  let q = u32(round(sqrt(saturate(reach * 0.5)) * 63.0));
  let packed = (q << 10u) | (u32(round(saturate(strength) * 15.0)) << 6u) | (u32(clump) << 5u) | join;
  return vec4<f32>(f32(packed >> 8u), f32(packed & 255u), 0.0, f32(object)) / 255.0;
}

// The reach and strength `seam_bytes` left in a texel's bytes: none for a
// line's (its width is not 0).
fn seam_of(t: vec4<u32>) -> vec2<f32> {
  if (t.z != 0u) { return vec2<f32>(0.0); }
  let q = f32(t.x >> 2u) / 63.0;
  return vec2<f32>(2.0 * q * q, f32(((t.x & 3u) << 2u) | (t.y >> 6u)) / 15.0);
}

// How far (m) a pixel's object runs into the others that do where they meet
// (join_draw.wgsl), in 5 bits: up to 32 cm, by about one. 0: it does not.
fn join_bits(reach: f32) -> u32 {
  return u32(round(saturate(reach / 0.32) * 31.0));
}

// The reach `seam_bytes` left in a texel's bytes: none for a line's.
fn join_of(t: vec4<u32>) -> f32 {
  return select(f32(t.y & 31u) * (0.32 / 31.0), 0.0, t.z != 0u);
}

// Vertex `i` (0 to 2) of the one triangle that covers the screen, in clip
// space at depth 0: (-1, -1), (3, -1), (-1, 3).
fn fullscreen_clip(i: u32) -> vec4<f32> {
  return vec4<f32>(f32(i32(i & 1u) * 4 - 1), f32(i32(i & 2u) * 2 - 1), 0.0, 1.0);
}

// The view-space point at `uv` whose view depth is `d`, through the
// projection's inverse (perspective or orthographic).
fn view_point(inv_proj: mat4x4<f32>, uv: vec2<f32>, d: f32) -> vec3<f32> {
  let ndc = vec2<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0);
  let a = inv_proj * vec4<f32>(ndc, 1.0, 1.0);
  let b = inv_proj * vec4<f32>(ndc, 0.0, 1.0);
  let p0 = a.xyz / a.w;
  let p1 = b.xyz / b.w;
  let t = (d + p0.z) / (p0.z - p1.z);
  return mix(p0, p1, t);
}

// Positive view depth (metres) of a hardware depth sample from `device_to_view`.
fn hw_view_depth(device_depth: f32, k: vec4<f32>, fallback: f32) -> f32 {
  let w = k.z * device_depth + k.w;
  let z = -(k.x * device_depth + k.y);
  if (abs(w) < 1e-30) { return fallback; }
  return z / w;
}

// Screen-space velocity (uv per frame, xy) and previous window depth (z)
// from current and previous unjittered clip-space positions.
fn pack_motion_depth(cur_clip: vec4<f32>, prev_clip: vec4<f32>) -> vec3<f32> {
  let cur = cur_clip.xy / max(cur_clip.w, 1e-4);
  let prev = prev_clip.xy / max(prev_clip.w, 1e-4);
  let valid = cur_clip.w > 1e-4 && prev_clip.w > 1e-4;
  let vel = select(vec2<f32>(0.0), (cur - prev) * vec2<f32>(0.5, -0.5), valid);
  let md = select(cur_clip.z / max(cur_clip.w, 1e-4), prev_clip.z / max(prev_clip.w, 1e-4), valid);
  return vec3<f32>(vel, md);
}

// `pack_motion_depth` of a fragment at `world`, which has come `moved` since
// the frame before (`now` and `then` the two frames' unjittered
// view-projections). Both places are taken from the one interpolated point,
// so its rounding far from the render origin cancels, and a triangle hands
// on three numbers where the two clip positions are eight.
fn moved_motion_depth(now: mat4x4<f32>, then: mat4x4<f32>, world: vec3<f32>, moved: vec3<f32>) -> vec3<f32> {
  let at = vec4<f32>(world, 1.0);
  return pack_motion_depth(now * at, then * at - then * vec4<f32>(moved, 0.0));
}

// Interleaved gradient noise (Jimenez 2014), 0..1: a fixed pattern over
// the pixels, blue-noise-like without a texture.
fn ign(px: vec2<f32>) -> f32 {
  return fract(52.9829189 * fract(dot(px, vec2<f32>(0.06711056, 0.00583715))));
}

// The one dithered transition (Unity's LOD cross-fade, Unreal's dithered
// LOD transition): whether the dither cuts a pixel of something drawn
// with `hidden` of its pixels cut (0: whole; `hidden_share`). Every tier
// fades by it: a model fading in (instance.wgsl `look_hidden`, `InstanceFx::reveal`), an HLOD proxy and
// the models it stands for, a model between two levels, a scattered copy
// crossing to its impostor (scatter_common.wgsl `scatter_hidden`), a
// crowd member between two levels. The threshold is interleaved gradient
// noise (`ign`; Jimenez, "Next Generation Post Processing in
// Call of Duty: Advanced Warfare", 2014) over the pass's pixels, turned
// each drawn frame by `turn` (the frames drawn since the last capture, the
// TAA jitter's clock: frame.wgsl `frame.drawn.w`, shadow_pass.wgsl
// `shadow_dither_turn()`), so the frames (and a temporal resolve) average
// to the share drawn. A negative `hidden` fades out against one fading
// in: it keeps exactly the pixels that one cuts, the noise under
// 1 - |hidden|, so a cross-fade draws each pixel once. The lit pass and
// the prepass cut the same pixels of a frame; a shadow pass cuts its
// map's texels, which the shadow's filter averages to a lighter shadow.
// Callers fold it into their entry point's one discard.
fn dither_cut(hidden: f32, pixel: vec2<f32>, turn: u32) -> bool {
  if (hidden == 0.0) { return false; }
  let noise = ign(floor(pixel) + IGN_FRAME_SHIFT * f32(turn % 64u));
  if (hidden > 0.0) { return noise < hidden; }
  return noise >= 1.0 + hidden;
}

// The view depth the prepass clears to where it drew nothing (post.rs
// FAR_DEPTH): the sky. A camera's far plane stays far under it.
const SKY_VIEW_DEPTH: f32 = 1.0e9;

// Whether a prepass view depth `d` is the sky's: past half the cleared
// value, so filtering and half-float rounding never decide it.
fn is_sky_depth(d: f32) -> bool {
  return d >= 0.5 * SKY_VIEW_DEPTH;
}

// Corner `i` (mod 6) of a unit quad drawn as two counter-clockwise
// triangles, (0,0) (1,0) (1,1) / (0,0) (1,1) (0,1): the quad every
// vertex-pulled sprite, card and billboard draws (2 * c - 1 for -1..1;
// .yx for the clockwise order in the xz plane).
fn quad_corner(i: u32) -> vec2<f32> {
  let k = i % 6u;
  return vec2<f32>(select(0.0, 1.0, k == 1u || k == 2u || k == 4u), select(0.0, 1.0, k == 2u || k == 4u || k == 5u));
}

// An orthonormal basis about the unit vector `n`: columns (t, b, n),
// right-handed, continuous everywhere but n.z = -1 (Duff et al. 2017,
// "Building an Orthonormal Basis, Revisited"). For anything whose answer
// does not depend on which way the tangents turn about `n`: a plane's
// span, a sampling frame, a fallback for a degenerate direction.
fn orthonormal_basis(n: vec3<f32>) -> mat3x3<f32> {
  let s = select(-1.0, 1.0, n.z >= 0.0);
  let a = -1.0 / (s + n.z);
  let b = n.x * n.y * a;
  let t = vec3<f32>(1.0 + s * n.x * n.x * a, s * b, -s * n.x);
  let bt = vec3<f32>(b, s + n.y * n.y * a, -n.y);
  return mat3x3<f32>(t, bt, n);
}

// The direction of cube face `face`'s point `uv` (NDC, -1..1): the IBL's
// cube maps and the probe grid's captures.
fn face_dir(face: u32, uv: vec2<f32>) -> vec3<f32> {
  // uv is the fragment's NDC position in [-1,1] (y up; texture row 0 is NDC
  // y = +1). Faces in wgpu's order +x,-x,+y,-y,+z,-z with the WebGPU/Vulkan
  // cube convention (sc, tc) = per-face axes, tc = -uv.y. (The spike flipped
  // v a second time, which mirrored the sky vertically; it never drew it.)
  let u = uv.x;
  let v = uv.y;
  switch face {
    case 0u: { return normalize(vec3<f32>(1.0, v, -u)); }
    case 1u: { return normalize(vec3<f32>(-1.0, v, u)); }
    case 2u: { return normalize(vec3<f32>(u, 1.0, -v)); }
    case 3u: { return normalize(vec3<f32>(u, -1.0, v)); }
    case 4u: { return normalize(vec3<f32>(u, v, 1.0)); }
    default: { return normalize(vec3<f32>(-u, v, -1.0)); }
  }
}

// Pure-integer IEEE-754 float32 <-> float16 bit packing for core WebGPU
// without SHADER_FLOAT16_IN_FLOAT32. Subnormals flush cleanly to signed zero
// and values clamp to [-65000, 65000]; the mantissa rounds to nearest even,
// as pack2x16float does (truncating biased every value toward zero).
fn f32_to_f16_bits(x: f32) -> u32 {
  let b = bitcast<u32>(clamp(x, -65000.0, 65000.0));
  let sign = (b >> 16u) & 0x8000u;
  let mag = b & 0x7fffffffu;
  if (mag < 0x38800000u) { return sign; }
  let rebased = mag - 0x38000000u;
  return sign | (((rebased + 0x0fffu + ((rebased >> 13u) & 1u)) >> 13u) & 0x7fffu);
}

fn f16_bits_to_f32(h: u32) -> f32 {
  let sign = (h & 0x8000u) << 16u;
  let body = h & 0x7fffu;
  if (body == 0u) { return bitcast<f32>(sign); }
  return bitcast<f32>(sign | ((body << 13u) + 0x38000000u));
}

fn pack_f16x2(v: vec2<f32>) -> u32 {
  return f32_to_f16_bits(v.x) | (f32_to_f16_bits(v.y) << 16u);
}

fn unpack_f16x2(p: u32) -> vec2<f32> {
  return vec2<f32>(f16_bits_to_f32(p & 0xffffu), f16_bits_to_f32(p >> 16u));
}
