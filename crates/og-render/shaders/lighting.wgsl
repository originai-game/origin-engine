// Lighting shared by the lit passes (pbr.wgsl, terrain.wgsl, water.wgsl):
// the GGX BRDF (its lobe is ggx.wgsl's), the directional light's
// cascaded shadows and the local lights' shadows, read with explicit
// compares. Prepended after frame.wgsl.

fn f_schlick(cos_theta: f32, f0: vec3<f32>) -> vec3<f32> {
  return f0 + (1.0 - f0) * pow(saturate(1.0 - cos_theta), 5.0);
}

fn f_schlick_roughness(cos_theta: f32, f0: vec3<f32>, roughness: f32) -> vec3<f32> {
  return f0 + (max(vec3<f32>(1.0 - roughness), f0) - f0) * pow(saturate(1.0 - cos_theta), 5.0);
}

// Bilinear PCF over one layer of an R32Float array: the four texels around
// the sample compared explicitly (ref <= stored means lit) and blended by the
// sample's position between them, as a hardware comparison sampler with
// linear filtering would, so edges ramp over one texel instead of stepping.
// textureLoad and explicit compares give the same result on every backend.
// `slope` is the receiver plane's depth change per texel
// ([`receiver_slope`]): each texel is compared against the receiver's own
// depth there, so a surface tilted from the light does not shadow itself
// across the kernel.
fn pcf(uv: vec2<f32>, layer: u32, ref_depth: f32, slope: vec2<f32>) -> f32 {
  let size = vec2<i32>(textureDimensions(cascade_map));
  let p = uv * vec2<f32>(size) - 0.5;
  let base = vec2<i32>(floor(p));
  let f = fract(p);
  var lit: array<f32, 4>;
  for (var i = 0; i < 4; i++) {
    let o = vec2<i32>(i & 1, i >> 1u);
    let at = clamp(base + o, vec2<i32>(0), size - 1);
    let r = ref_depth + dot(slope, vec2<f32>(o) - f);
    lit[i] = select(0.0, 1.0, r <= textureLoad(cascade_map, at, i32(layer)).r);
  }
  return mix(mix(lit[0], lit[1], f.x), mix(lit[2], lit[3], f.x), f.y);
}

// A wider PCF for the sun's shadows on lit surfaces (the local lights'
// take [`local_wide`]): two bilinear PCFs half a texel either side of uv
// per axis, summed, as one pass over the 3x3 texels around it with
// separable tent weights (1 - f, 1, f) / 2 per axis (Castaño's filter for
// The Witness at its smallest, as Unity's
// SampleShadow_ComputeSamples_Tent_3x3). Edges ramp over two texels and
// run straight instead of stepping texel by texel, while a caster a texel
// thin (a wire, a character's arm) keeps its shadow: the 4x4 tent's three
// PCFs a texel apart averaged those to a faint haze (Metal: smaa's wire
// grid, gltf-reference's figures). The receiver plane (`slope`, as pcf's)
// keeps the kernel off the surface's own depth.
fn pcf_tent(uv: vec2<f32>, layer: u32, ref_depth: f32, slope: vec2<f32>) -> f32 {
  let size = vec2<i32>(textureDimensions(cascade_map));
  let p = uv * vec2<f32>(size) - 1.0;
  let base = vec2<i32>(floor(p));
  let f = fract(p);
  let wx = array<f32, 3>(1.0 - f.x, 1.0, f.x);
  let wy = array<f32, 3>(1.0 - f.y, 1.0, f.y);
  var lit = 0.0;
  for (var j = 0; j < 3; j++) {
    var row = 0.0;
    for (var i = 0; i < 3; i++) {
      let at = clamp(base + vec2<i32>(i, j), vec2<i32>(0), size - 1);
      let r = ref_depth + dot(slope, vec2<f32>(f32(i), f32(j)) - 0.5 - f);
      row += wx[i] * select(0.0, 1.0, r <= textureLoad(cascade_map, at, i32(layer)).r);
    }
    lit += wy[j] * row;
  }
  return lit / 4.0;
}

// Receiver-plane depth bias (Isidoro, "Shadow Mapping: GPU-based Tips and
// Techniques", GDC 2006): the receiver's depth change per shadow texel,
// from `a` (the sample's uv and reference depth) and `b`, `c` (two points
// a little way along the surface, projected the same way). Taken from the
// surface's plane rather than screen derivatives, which these lookups'
// control flow does not allow. Towards a grazing light the plane runs
// along the light's rays and the slope grows without bound: it is held to
// what a light at tan 4 (76 degrees) gives, as PCSS's slope term, and the
// constant biases cover the rest.
fn receiver_slope(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, size: vec2<f32>, n_dot_l: f32) -> vec2<f32> {
  let d1 = (b.xy - a.xy) * size;
  let d2 = (c.xy - a.xy) * size;
  let det = d1.x * d2.y - d1.y * d2.x;
  if (abs(det) < 1e-12) { return vec2<f32>(0.0); }
  let z1 = b.z - a.z;
  let z2 = c.z - a.z;
  let g = vec2<f32>(z1 * d2.y - z2 * d1.y, z2 * d1.x - z1 * d2.x) / det;
  let sin_l = sqrt(max(1.0 - n_dot_l * n_dot_l, 0.0));
  return g * min(1.0, 4.0 * n_dot_l / max(sin_l, 1e-6));
}

// How far p is from the point the cascades are nested round (the camera;
// shadow_fit.rs): what picks its cascade, the same in every view of the
// frame.
fn cascade_distance(p: vec3<f32>) -> f32 {
  return distance(p, frame.cascade_anchor.xyz);
}

// The first cascade that shades the point (the finest one); CASCADES
// beyond the last one. Checks projection bounds so forward-fitted frustum
// cascades cleanly fall through for points behind the camera (probes/mirrors).
fn cascade_index(p: vec3<f32>) -> u32 {
  let count = u32(frame.light_dir.w);
  let far = cascade_distance(p);
  for (var c = 0u; c < count; c++) {
    if (far <= frame.cascade_bias[c].z) {
      let sp = frame.cascade_view_proj[c] * vec4<f32>(p, 1.0);
      if (sp.z >= 0.0 && sp.z <= 1.0 && abs(sp.x) <= 0.985 && abs(sp.y) <= 0.985) {
        return c;
      }
    }
  }
  return CASCADES;
}

// The cascades debug view's colour of cascade `c`: red, green, blue,
// yellow; black beyond the last.
fn cascade_tint(c: u32) -> vec3<f32> {
  switch c {
    case 0u: { return vec3<f32>(1.0, 0.0, 0.0); }
    case 1u: { return vec3<f32>(0.0, 1.0, 0.0); }
    case 2u: { return vec3<f32>(0.0, 0.0, 1.0); }
    case 3u: { return vec3<f32>(1.0, 1.0, 0.0); }
    default: { return vec3<f32>(0.0); }
  }
}

// Whether the surface being lit is a closed, single-sided one
// (StandardMaterial side front or back: material mode bit 32), set by the
// standard and physical fragment stages; every other caller leaves it
// false. Front-sided casters store their far side (shadow_pipeline), so
// such a receiver is never in the map itself: what lies at its own depth
// there is a caster resting on it (a box's bottom face on the floor), and
// it is compared a quarter texel past its depth with no receiver plane,
// so that contact reads as shadow. The receiver plane and a depth bias
// towards the light are for a double-sided surface (a leaf, a cloth),
// which is in the map and would otherwise shadow itself; on a closed
// receiver they read a caster's coplanar base as lit and left a lit line
// along the far side of every box standing on a floor (a CPU model of
// local_shadows_touch_their_casters' scene under a spot: the floor 1 mm
// past the face 53 % lit under the tent with the plane, 24 % without;
// under 1 % this way with local_wide, the floor before its lit face 98 %
// lit 2 mm from it). The cascades alone read it: a local layer holds its
// casters' midpoint ([`local_depth`]), where no receiver is in the map
// itself, closed or not. A closed floor of two coplanar quads facing apart
// (window-room.glb's) is a caster at its own depth and shadows itself
// under this rule; moving the cascades to midpoints too is a follow-up.
var<private> shadow_closed: bool = false;

// A turn in [0, 2π) for PCSS's spiral at `texel` (a position in shadow
// texels): interleaved gradient noise (Jimenez, "Next Generation Post
// Processing in Call of Duty: Advanced Warfare", SIGGRAPH 2014; Bevy turns
// its shadow spirals the same way), so neighbouring pixels turn their
// spirals apart, and under TAA (frame.shadow.w: 1 + the drawn frame of 16)
// every drawn frame again, so the history averages the 16 taps into the
// smooth disc they sample.
fn shadow_turn(texel: vec2<f32>) -> f32 {
  let k = max(frame.shadow.w - 1.0, 0.0);
  return 2.0 * PI * ign(texel + k * 5.588238);
}

// The sun's soft shadows (PCSS, `DirectionalLight::shadow_softness`, and
// the weather's: frame.shadow.x): a blocker search over the widest
// penumbra the cascade allows, then 16 bilinear PCF taps over the penumbra
// the blockers' mean depth gives (softness × the distance from blocker to
// receiver, in texels). A Vogel disc spreads the taps, turned per pixel
// and per drawn frame ([`shadow_turn`]): a fixed disc printed its spiral
// as rings of copies across a wide penumbra. A slope term keeps the wide
// kernel off a receiver tilted from the light (an open one; a closed one
// compares past its own depth, as [`shadow_closed`]). Every read is a
// textureLoad compare, as pcf's.
const PCSS_BLOCKERS: i32 = 12;
const PCSS_TAPS: i32 = 16;
const PCSS_DIFFUSION_TAPS: i32 = 8;
const PCSS_MAX_TEXELS: f32 = 24.0;

fn vogel(i: i32, n: i32, radius: f32, turn: f32) -> vec2<f32> {
  let r = sqrt((f32(i) + 0.5) / f32(n)) * radius;
  let a = f32(i) * 2.39996323 + turn;
  return vec2<f32>(cos(a), sin(a)) * r;
}

fn pcss(uv: vec2<f32>, c: u32, ref_depth: f32, bias: vec4<f32>, tan_l: f32) -> f32 {
  let size = vec2<f32>(textureDimensions(cascade_map));
  let isize = vec2<i32>(size);
  // World units per texel, and the cascade's depth range in world units.
  let texel = bias.x;
  let depth_range = texel / max(bias.y, 1e-12);
  let softness = frame.shadow.x;
  // How the receiver's light-space depth changes per texel along it (an
  // open receiver's; a closed one is compared a quarter texel past its
  // depth instead, as shadow_closed says).
  let closed = shadow_closed && bias.w >= 0.0;
  let slope = select(bias.y * min(tan_l, 4.0), 0.0, closed);
  let reference = select(ref_depth, ref_depth + 1.25 * bias.y, closed);
  let p_tex = uv * size;
  let turn = shadow_turn(p_tex);
  let search = clamp(softness * ref_depth * depth_range / texel, 1.0, PCSS_MAX_TEXELS);
  var blockers = 0.0;
  var sum = 0.0;
  for (var i = 0; i < PCSS_BLOCKERS; i++) {
    let o = vogel(i, PCSS_BLOCKERS, search, turn);
    let at = clamp(vec2<i32>(floor(p_tex + o)), vec2<i32>(0), isize - 1);
    let d = textureLoad(cascade_map, at, i32(c)).r;
    if (d < reference - slope * length(o)) {
      blockers += 1.0;
      sum += d;
    }
  }
  if (blockers < 0.5) { return 1.0; }
  let blocker = sum / blockers;
  let disc = softness * (ref_depth - blocker) * depth_range / texel;
  let penumbra = min(sqrt(disc * disc + 1.0), PCSS_MAX_TEXELS);
  let fill = frame.shadow.z;
  // Full-umbra fast path: every blocker tap hit within the search disc and
  // the penumbra fits inside it, so skip the filter loop completely.
  if (blockers >= f32(PCSS_BLOCKERS) - 0.5 && penumbra <= search && fill <= 0.0) {
    return 0.0;
  }
  var lit = 0.0;
  if (penumbra <= 1.25) {
    // Crisp contact penumbra: 9-tap separable tent avoids 4x redundant PCF reads.
    lit = pcf_tent(uv, c, reference, vec2<f32>(0.0));
  } else {
    // Wide penumbra: 16 IGN-rotated single-load Vogel taps (4x less bandwidth
    // than 16x4 nested bilinear PCF, converging cleanly under TAA).
    for (var i = 0; i < PCSS_TAPS; i++) {
      let o = vogel(i, PCSS_TAPS, penumbra, turn + 0.7);
      let at = clamp(vec2<i32>(floor(p_tex + o)), vec2<i32>(0), isize - 1);
      lit += select(0.0, 1.0, reference - slope * length(o) <= textureLoad(cascade_map, at, i32(c)).r);
    }
    lit /= f32(PCSS_TAPS);
  }
  if (fill <= 0.0) { return lit; }
  // Overcast multiply-scattered fill: 8 IGN-rotated taps over the 45-degree sky cone.
  let cone = min((ref_depth - blocker) * depth_range / texel, 4.0 * PCSS_MAX_TEXELS);
  var open = 0.0;
  for (var i = 0; i < PCSS_DIFFUSION_TAPS; i++) {
    let o = vogel(i, PCSS_DIFFUSION_TAPS, cone, turn + 1.3);
    let at = clamp(vec2<i32>(floor(p_tex + o)), vec2<i32>(0), isize - 1);
    open += select(0.0, 1.0, textureLoad(cascade_map, at, i32(c)).r >= reference - slope * length(o));
  }
  return mix(lit, 1.0, fill * open / f32(PCSS_DIFFUSION_TAPS));
}

// Whether a pipeline has the sun's soft shadows (pipeline_features.rs).
override OG_PCSS: bool = true;

// One cascade's shadow at p (-1: beyond its depth, lit). The bias is in
// world units scaled by the cascade's texel size (a normal offset growing
// with the light's angle to the surface, plus a depth bias converted to the
// cascade's normalized depth), so it holds at any scene scale.
// `wide` filters a lit surface's shadow: the sun's soft shadows (PCSS)
// where the frame has them, else the tent (over the receiver plane for an
// open receiver; [`shadow_closed`]). Without it, one bilinear 2x2 PCF:
// what averages many lookups anyway (the volumetric march, a particle, a
// probe's ray) or is too small to show a penumbra (a blade, a scattered
// card).

fn cascade_sample(c: u32, p: vec3<f32>, n: vec3<f32>, n_dot_l: f32, wide: bool) -> f32 {
  let bias = frame.cascade_bias[c];
  let sin_l = sqrt(max(1.0 - n_dot_l * n_dot_l, 0.0));
  let offset = p + n * bias.x * (0.25 + sin_l);
  let sp = frame.cascade_view_proj[c] * vec4<f32>(offset, 1.0);
  let uv = vec2<f32>(sp.x * 0.5 + 0.5, 0.5 - sp.y * 0.5);
  // Outside the map (a fixed shadow box, fit_box) reads as lit, as three.js's
  // inFrustum does; the PCF taps clamp to the edge texel and would otherwise
  // extend whatever caster sits on the border across everything beyond it.
  if (sp.z > 1.0 || any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0))) { return -1.0; }
  if (!wide) { return pcf(uv, c, sp.z - bias.y, vec2<f32>(0.0)); }
  // Nested, so a pipeline without soft shadows folds the search away.
  if (OG_PCSS) {
    if (frame.shadow.x > 0.0) {
      return pcss(uv, c, sp.z - bias.y, bias, sin_l / max(n_dot_l, 0.05));
    }
  }
  // A closed receiver: a quarter texel past its own depth, flat. Else
  // along the receiver plane, a texel along each tangent (orthographic:
  // exact). A fixed box (bias.w < 0) always compares towards the light
  // by the game's bias. One tent filter for both (one copy of its code).
  var depth = sp.z + 0.25 * bias.y;
  var slope = vec2<f32>(0.0);
  if (!shadow_closed || bias.w < 0.0) {
    let t = orthonormal_basis(n);
    let sb = frame.cascade_view_proj[c] * vec4<f32>(offset + t[0] * bias.x, 1.0);
    let sc = frame.cascade_view_proj[c] * vec4<f32>(offset + t[1] * bias.x, 1.0);
    let size = vec2<f32>(textureDimensions(cascade_map));
    slope = receiver_slope(
      vec3<f32>(uv, sp.z),
      vec3<f32>(sb.x * 0.5 + 0.5, 0.5 - sb.y * 0.5, sb.z),
      vec3<f32>(sc.x * 0.5 + 0.5, 0.5 - sc.y * 0.5, sc.z),
      size,
      n_dot_l,
    );
    depth = sp.z - bias.y;
  }
  return pcf_tent(uv, c, depth, slope);
}

// The cascades' shadow at p: across a cascade's blend band (cascade_bias.w
// to its edge, `DirectionalLight::cascade_blend`) it fades into the next
// one, which holds all of it. Shadows fade out over the last
// tenth of the shadow distance. The light a cloud cover or the weather has
// scattered (`DirectionalLight::diffusion`, frame.shadow.z) fills them in
// where the sky round the sun is open ([`pcss`]).
fn cascade_shadow(p: vec3<f32>, n: vec3<f32>, n_dot_l: f32) -> f32 {
  return cascade_shadow_lookup(p, n, n_dot_l, true);
}

fn cascade_shadow_lookup(p: vec3<f32>, n: vec3<f32>, n_dot_l: f32, wide: bool) -> f32 {
  return cloud_shadow(p) * cascade_occlusion(p, n, n_dot_l, wide);
}

fn cascade_occlusion(p: vec3<f32>, n: vec3<f32>, n_dot_l: f32, wide: bool) -> f32 {
  let c = cascade_index(p);
  if (c >= CASCADES) { return 1.0; }
  let count = u32(frame.light_dir.w);
  let depth = cascade_distance(p);
  let band = frame.cascade_bias[c].w;
  var shadow = 1.0;
  let in_band = c + 1u < count && depth > band;
  // Under TAA, dither cascade selection across the blend band with temporal IGN
  // so each pixel evaluates 1 cascade instead of 2 (50% lower blend-band cost).
  if (in_band && frame.shadow.w > 0.5) {
    let blend = smoothstep(band, frame.cascade_bias[c].z, depth);
    let sp = frame.cascade_view_proj[c] * vec4<f32>(p, 1.0);
    let texel_pos = (vec2<f32>(sp.x * 0.5 + 0.5, 0.5 - sp.y * 0.5)) * vec2<f32>(textureDimensions(cascade_map));
    let dither = ign(texel_pos + (frame.shadow.w - 1.0) * 5.588238);
    let chosen = select(c, c + 1u, blend > dither);
    let s = cascade_sample(chosen, p, n, n_dot_l, wide);
    shadow = select(s, 1.0, s < 0.0);
  } else {
    // Non-TAA fallback: smooth two-cascade blend in one loop.
    let taps = select(1u, 2u, in_band);
    for (var k = 0u; k < taps; k++) {
      var s = cascade_sample(c + k, p, n, n_dot_l, wide);
      if (k == 0u) {
        if (s < 0.0) { return 1.0; }
        shadow = s;
      } else {
        if (s < 0.0) { s = 1.0; }
        shadow = mix(shadow, s, smoothstep(band, frame.cascade_bias[c].z, depth));
      }
    }
  }
  let last = frame.cascade_bias[count - 1u].z;
  return mix(shadow, 1.0, smoothstep(0.9 * last, last, depth));
}

// A point light's cube face (+x, -x, +y, -y, +z, -z) for a direction from it.
fn cube_face(d: vec3<f32>) -> u32 {
  let a = abs(d);
  if (a.x >= a.y && a.x >= a.z) { return select(1u, 0u, d.x > 0.0); }
  if (a.y >= a.z) { return select(3u, 2u, d.y > 0.0); }
  return select(5u, 4u, d.z > 0.0);
}

// Dual-paraboloid point shadows (shadows.rs): hemisphere 0 holds what lies
// below the light, 1 what lies above, each the paraboloid projection of
// its half of the sphere scaled into 0.9 of the disc (shadow_pass.wgsl
// draws them).
const PARABOLOID_SCALE: f32 = 0.9;

// A point on hemisphere `sigma`'s paraboloid (sigma 1 below the light):
// its uv and its distance / range scaled by `k` (the depth bias,
// [`local_bias`]).
fn paraboloid_uv_ref(light: LocalLight, q: vec3<f32>, sigma: f32, k: f32) -> vec3<f32> {
  let to = q - light.position_range.xyz;
  let l = vec3<f32>(to.x, sigma * to.z, -sigma * to.y);
  let d = max(length(l), 1e-6);
  let u = l / d;
  let ndc = vec2<f32>(-u.x, u.y) * (PARABOLOID_SCALE / (1.0 + u.z));
  return vec3<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, d * k / light.position_range.w);
}

// A point seen by local shadow layer `layer` (a spot's or a cube face's):
// its uv and its distance / range scaled by `k` (w <= 0: behind the
// layer's view).
fn perspective_uv_ref(light: LocalLight, layer: u32, q: vec3<f32>, k: f32) -> vec4<f32> {
  let clip = frame.local_view_proj[layer] * vec4<f32>(q, 1.0);
  let ndc = clip.xy / clip.w;
  let r = length(q - light.position_range.xyz) * k / light.position_range.w;
  return vec4<f32>(ndc.x * 0.5 + 0.5, 0.5 - ndc.y * 0.5, r, clip.w);
}

// The factor on a receiver's distance it is compared at: a tenth of a
// texel towards the light (`cone.w`). Every receiver is open here: a local
// layer holds its casters' midpoint ([`local_depth`]), inside a closed caster
// and at a zero-thickness one's plane, so a surface lies before the depth
// it is compared with and the receivers behind a caster past it. The flat,
// past-its-depth rule of a closed receiver (`shadow_closed`) is the
// cascades' alone.
fn local_bias(light: LocalLight) -> f32 {
  return 1.0 - light.cone.w;
}

// Local shadows store distance / range; the fragment compares its own,
// filtered with [`local_wide`] (`local_shadow_lookup`'s `wide`).
fn local_shadow(light: LocalLight, p: vec3<f32>, n: vec3<f32>) -> f32 {
  return local_shadow_lookup(light, p, n, true);
}

// The local lights' filter for lit surfaces: contact hardening between
// two box-filtered bilinear PCFs over the same 8x8 texels, the tent's 3x3
// (its width at contact) and 7x7 (Castaño's separable weights, as
// pcf_tent's, widened: (1 - f, 1, ..., 1, f) / 7 per axis), mixed by how
// far behind the casters the receiver lies: the casters' mean distance
// among those texels (Fernando's PCSS blocker search, "Percentage-Closer
// Soft Shadows", 2005), all 7x7 at 30 % of their distance behind them. A
// shadow's edge far from its caster crosses the map's texels at a shallow
// angle, and the 3x3 printed their steps along it: a CPU model of the
// spot box's far edge (texels 2.45 cm there) put its 0.5 contour 0.53 cm
// rms (1.13 at most) off a straight line under the 3x3, 0.27 (0.61)
// under a 5x5, 0.14 (0.24) under the 7x7. Nearer contact the edge stays
// the tent's. The light has no size: the widening is in texels, an
// antialiasing filter of the map, not a penumbra. 64 reads a shadowed
// light per pixel, against the tent's 16.
// Adaptive 12-tap IGN-rotated Vogel disc local shadow filter with contact
// hardening (replacing the former 64-tap 8x8 grid for 5.3x lower bandwidth).
fn local_wide(uv: vec2<f32>, layer: u32, ref_depth: f32, slope: vec2<f32>) -> f32 {
  let size_f = vec2<f32>(textureDimensions(local_shadow_map));
  let size = vec2<i32>(size_f);
  let p = uv * size_f;
  let turn = shadow_turn(p);
  var blockers = 0.0;
  var blocker_sum = 0.0;
  for (var i = 0; i < 8; i++) {
    let o = vogel(i, 8, 3.5, turn);
    let at = clamp(vec2<i32>(floor(p + o)), vec2<i32>(0), size - 1);
    let d = local_depth(at, layer);
    let r = ref_depth + dot(slope, o);
    if (r > d) {
      blockers += 1.0;
      blocker_sum += d;
    }
  }
  if (blockers <= 0.0) { return 1.0; }
  let blocker = max(blocker_sum / blockers, 1e-6);
  let t = clamp((ref_depth - blocker) / blocker / 0.3, 0.0, 1.0);
  let radius = mix(1.25, 3.5, t);
  var lit = 0.0;
  for (var i = 0; i < 12; i++) {
    let o = vogel(i, 12, radius, turn);
    let at = clamp(vec2<i32>(floor(p + o)), vec2<i32>(0), size - 1);
    let d = local_depth(at, layer);
    let r = ref_depth + dot(slope, o);
    lit += select(0.0, 1.0, r <= d);
  }
  return lit / 12.0;
}

// A local layer's depth at a texel: radial distance over range from the
// single-pass back-face shadow map (R32Float).
fn local_depth(at: vec2<i32>, layer: u32) -> f32 {
  return textureLoad(local_shadow_map, at, i32(layer), 0).r;
}

// `pcf` over a local layer's depths ([`local_depth`]).
fn pcf_local(uv: vec2<f32>, layer: u32, ref_depth: f32) -> f32 {
  let size = vec2<i32>(textureDimensions(local_shadow_map));
  let p = uv * vec2<f32>(size) - 0.5;
  let base = vec2<i32>(floor(p));
  let f = fract(p);
  var lit: array<f32, 4>;
  for (var i = 0; i < 4; i++) {
    let at = clamp(base + vec2<i32>(i & 1, i >> 1u), vec2<i32>(0), size - 1);
    lit[i] = select(0.0, 1.0, ref_depth <= local_depth(at, layer));
  }
  return mix(mix(lit[0], lit[1], f.x), mix(lit[2], lit[3], f.x), f.y);
}

// One filter of a local layer: the 2x2 PCF (`wide` false) or
// [`local_wide`].
fn local_filter(uv: vec2<f32>, layer: u32, ref_depth: f32, slope: vec2<f32>, wide: bool) -> f32 {
  if (!wide) { return pcf_local(uv, layer, ref_depth); }
  return local_wide(uv, layer, ref_depth, slope);
}

// Both biases scale with the distance to the light, as its texels widen
// with it (`cone.z`: the normal offset per metre at a grazing light, `cone.w`:
// the depth bias as a fraction of the distance, [`local_bias`]), and the
// normal offset with the light's angle to the surface (a quarter of it
// facing the light), so a box standing on a floor casts its shadow from
// its base, not from a little way out. An open receiver is filtered over
// its plane ([`receiver_slope`]). `wide` filters with [`local_filter`]'s wide
// kernels; the volumetric march takes the 2x2 PCF, as it averages many
// samples anyway.
fn local_shadow_lookup(light: LocalLight, p: vec3<f32>, n: vec3<f32>, wide: bool) -> f32 {
  let slot = i32(light.direction_slot.w);
  if (slot < 0) { return 1.0; }
  let range = light.position_range.w;
  let to_frag = p - light.position_range.xyz;
  let dist = length(to_frag);
  let n_dot_l = clamp(dot(n, -to_frag / max(dist, 1e-6)), 0.0, 1.0);
  let sin_l = sqrt(1.0 - n_dot_l * n_dot_l);
  let offset = p + n * light.cone.z * dist * (0.25 + sin_l);
  var layer = u32(slot);
  let size = vec2<f32>(textureDimensions(local_shadow_map));
  let paraboloid = light.color_kind.w < 0.5 && frame.shadow.y > 0.5;
  let k = local_bias(light);
  let plane = wide;
  // The receiver plane, about a texel along each tangent (a 90-degree
  // face's texel at this distance; the plane is what matters, not the step).
  let t = orthonormal_basis(n);
  let h = dist * 2.0 / size.x;
  if (paraboloid) {
    let below = offset.y - light.position_range.y <= 0.0;
    let sigma = select(-1.0, 1.0, below);
    layer += select(1u, 0u, below);
    let a = paraboloid_uv_ref(light, offset, sigma, k);
    var slope = vec2<f32>(0.0);
    if (plane) {
      slope = receiver_slope(
        a,
        paraboloid_uv_ref(light, offset + t[0] * h, sigma, k),
        paraboloid_uv_ref(light, offset + t[1] * h, sigma, k),
        size,
        n_dot_l,
      );
    }
    return local_filter(a.xy, layer, a.z, slope, wide);
  }
  if (light.color_kind.w < 0.5) { layer += cube_face(to_frag); }
  let a = perspective_uv_ref(light, layer, offset, k);
  if (a.w <= 0.0) { return 1.0; }
  let uv = a.xy;
  if (light.color_kind.w > 0.5 && (any(uv < vec2<f32>(0.0)) || any(uv > vec2<f32>(1.0)))) { return 1.0; }
  let at = clamp(uv, vec2<f32>(0.0), vec2<f32>(1.0));
  var slope = vec2<f32>(0.0);
  if (plane) {
    slope = receiver_slope(
      a.xyz,
      perspective_uv_ref(light, layer, offset + t[0] * h, k).xyz,
      perspective_uv_ref(light, layer, offset + t[1] * h, k).xyz,
      size,
      n_dot_l,
    );
  }
  return local_filter(at, layer, a.z, slope, wide);
}

struct Surface {
  albedo: vec3<f32>,
  metallic: f32,
  roughness: f32,
  f0: vec3<f32>,
  // Clearcoat: a clear specular layer over the base (0: none), its
  // roughness and its normal (the surface's before the normal map).
  coat: f32,
  coat_roughness: f32,
  coat_normal: vec3<f32>,
  translucency: f32,
};

// Geometric specular antialiasing (Kaplanyan and Hill, "Filtering
// Distributions of Normals for Shading Antialiasing", HPG 2016; Tokuyoshi
// and Kaplanyan, "Improved Geometric Specular Antialiasing", I3D 2019): the
// normal's change across the pixel (`dnx`, `dny`) under a screen filter of
// variance σ² = 1/4 pixel², 2σ²(|dnx|² + |dny|²), added to α² and held to
// κ = 0.18; perceptual roughness in and out. The lit meshes pass their
// geometric normal's change ([`normal_dx`] in pbr_fs.wgsl): the one input
// the forward, bindless and visibility-buffer paths all have, so a
// material's highlight is the same on each. A normal map's own spread
// under minification is its texture's, not taken here.
fn specular_aa(roughness: f32, dnx: vec3<f32>, dny: vec3<f32>) -> f32 {
  let kernel = min(0.5 * (dot(dnx, dnx) + dot(dny, dny)), 0.18);
  let a = roughness * roughness;
  return sqrt(sqrt(min(a * a + kernel, 1.0)));
}

// Multi-scattering GGX energy compensation (Turquin 2019, as Filament):
// the energy single-scattering GGX loses, restored as 1 + f0 (1 / E - 1),
// E the BRDF table's directional albedo at n·v and the roughness. It
// depends on the surface and the view alone: taken once per fragment
// and handed to every light's [`source_brdf_kept`].
fn multiscatter(f0: vec3<f32>, n_dot_v: f32, roughness: f32) -> vec3<f32> {
  let dfg = textureSampleLevel(brdf_lut, ibl_sampler, vec2<f32>(n_dot_v, roughness), 0.0).rg;
  let ess = max(dfg.x + dfg.y, 1e-4);
  return vec3<f32>(1.0) + f0 * (1.0 / ess - 1.0);
}

// [`multiscatter`] for `s` seen along `v` from a surface of normal `n`.
fn surface_multiscatter(s: Surface, n: vec3<f32>, v: vec3<f32>) -> vec3<f32> {
  return multiscatter(s.f0, max(dot(n, v), 1e-4), s.roughness);
}

// The sun's disc as a sphere light one unit away: the tangent of its
// angular radius (16′, `SkyLook::PHYSICAL_SUN_SIZE`). Its highlight is the
// representative point's ([`source_brdf`]), so a smooth surface's peak is
// bounded by the disc instead of a point's.
const SUN_RADIUS: f32 = 0.004653;

// SeedThree leaf-cards.js, Copyright (c) 2026 SkyeShark, MIT
// (third_party/vegetation/SeedThree.LICENSE): distorted back-light lobe.
// This is direct light, not emission: the caller applies its shadow/cookie.
fn leaf_transmission(s: Surface, n: vec3f, v: vec3f, l: vec3f) -> vec3f {
  if (s.translucency <= 0.0) { return vec3f(0.0); }
  let back = max(-dot(n, l), 0.0);
  return s.albedo * (1.0 - s.metallic) * s.translucency * back * (3.0 * leaf_forward(n, v, l) + 0.16);
}

// The lobe's forward-scattered part alone, 0..1: strongest looking through
// the leaf (normal `n`, towards the eye `v`) into the light `l`.
fn leaf_forward(n: vec3f, v: vec3f, l: vec3f) -> f32 {
  return pow(max(dot(v, -normalize(l + n * 0.3)), 0.0), 6.0);
}

// Bias a thin leaf towards the incident light on either side. Offsetting
// a backlit card away from the light makes it shadow its own transmission.
fn leaf_shadow_normal(s: Surface, n: vec3f, to_light: vec3f) -> vec3f {
  return select(n, -n, s.translucency > 0.0 && dot(n, to_light) < 0.0);
}

// Karis 2013, equations 10, 11 and 14: closest point on the spherical
// source to the reflection ray, with the widened GGX lobe's normalization.
// Keep the original roughness: broadening D itself makes polished metal dull.
fn sphere_direction(to_light: vec3<f32>, n: vec3<f32>, v: vec3<f32>, radius: f32) -> vec3<f32> {
  let ray = reflect(-v, n);
  let to_ray = max(dot(to_light, ray), 0.0) * ray - to_light;
  let closest = to_light + to_ray * min(radius / max(length(to_ray), 1e-6), 1.0);
  return closest / max(length(closest), 1e-6);
}

fn sphere_energy(roughness: f32, radius: f32, distance: f32) -> f32 {
  let a = roughness * roughness;
  let widened = min(a + radius / (2.0 * max(distance, 1e-4)), 1.0);
  let ratio = a / max(widened, 1e-6);
  return ratio * ratio;
}

// The shadow terminator of a bumped surface (Chiang, Li and Burley,
// "Taming the Shadow Terminator", SIGGRAPH 2019 talks): how much of the
// light along `l` reaches a shading normal `n` (a normal map's, a
// procedural bump's) tilted from the surface it stands on, `geo` (the
// interpolated normal). A bump facing the light on a face turned away from
// it, or grazed by it, lies in the face's own shadow, which the shadow map
// (looked up along `geo`) cannot hold: G = min(1, geo·l / (n·l geo·n)),
// smoothed as -G³ + G² + G, falls to 0 as the face turns from the light and
// is 1 wherever `n` is `geo` (no bump) and the face is lit.
fn shadow_terminator(n: vec3<f32>, geo: vec3<f32>, l: vec3<f32>) -> f32 {
  let g_l = dot(geo, l);
  if (g_l <= 0.0) { return 0.0; }
  let n_l = dot(n, l);
  let n_g = dot(n, geo);
  if (n_l <= 0.0 || n_g <= 0.0) { return 1.0; }
  let g = min(1.0, g_l / (n_l * n_g));
  return g * (1.0 + g * (1.0 - g));
}

// The light a surface's own crevices hide from a light along a direction
// at `n_dot_l` to its normal (Chan, "Material Advances in Call of Duty:
// WWII", SIGGRAPH 2018): its material's ambient occlusion `ao` read as a
// cone of open directions, aperture 2 ao², so a crevice lit at a grazing
// angle darkens and one facing the light does not.
fn micro_shadow(ao: f32, n_dot_l: f32) -> f32 {
  return saturate(abs(n_dot_l) + 2.0 * ao * ao - 1.0);
}

// A spherical source of `radius` at `to_light` (its centre from the
// surface; `l` towards it) on `s`, shaded along `n` on a surface whose own
// normal is `geo` ([`shadow_terminator`]): its highlight from the
// representative point with Karis's normalization, a point light's at
// radius 0.
fn source_brdf(s: Surface, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, l: vec3<f32>, to_light: vec3<f32>, radius: f32) -> vec3<f32> {
  return source_brdf_kept(s, n, geo, v, l, to_light, radius, 1.0, surface_multiscatter(s, n, v));
}

// source_brdf with `kept` of its diffuse light (and what passes through a
// leaf): a static light's past its reach is the far field's
// (static_far.wgsl). `ms`: the surface's [`multiscatter`] along `n`. What
// the surface reflects takes the terminator; what a leaf lets through
// from behind does not.
fn source_brdf_kept(s: Surface, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, l: vec3<f32>, to_light: vec3<f32>, radius: f32, kept: f32, ms: vec3<f32>) -> vec3<f32> {
  var ls = l;
  var energy = 1.0;
  if (radius > 0.0) {
    ls = sphere_direction(to_light, n, v, radius);
    energy = sphere_energy(s.roughness, radius, length(to_light));
  }
  let h = normalize(v + ls);
  let n_dot_l = max(dot(n, l), 0.0);
  let n_dot_ls = max(dot(n, ls), 0.0);
  let n_dot_v = max(dot(n, v), 1e-4);
  let n_dot_h = max(dot(n, h), 0.0);
  let h_dot_v = max(dot(h, v), 0.0);
  let a = s.roughness * s.roughness;
  let d = d_ggx(n_dot_h, a);
  let f = f_schlick(h_dot_v, s.f0);
  let spec = d * v_ggx(n_dot_v, n_dot_ls, a) * f * ms * energy;
  let kd = (vec3<f32>(1.0) - f) * (1.0 - s.metallic);
  let terminator = shadow_terminator(n, geo, l);
  var base = (kd * s.albedo / PI * kept + spec) * n_dot_l * terminator + leaf_transmission(s, n, v, l) * kept;
  if (radius > 0.0) {
    base = (kd * s.albedo / PI * n_dot_l * kept + spec * n_dot_ls) * terminator + leaf_transmission(s, n, v, l) * kept;
  }
  if (s.coat <= 0.0) { return base; }
  // The coat: GGX with 4% dielectric reflectance and height-correlated
  // Smith-GGX visibility (avoids Kelemen grazing-angle fireflies); what it
  // reflects never reaches the base.
  let nc = s.coat_normal;
  var lc = l;
  var coat_energy = 1.0;
  if (radius > 0.0) {
    lc = sphere_direction(to_light, nc, v, radius);
    coat_energy = sphere_energy(s.coat_roughness, radius, length(to_light));
  }
  let hc = normalize(v + lc);
  let hc_dot_v = max(dot(hc, v), 0.0);
  let c_dot_v = max(dot(nc, v), 1e-4);
  let c_dot_l = max(dot(nc, lc), 0.0);
  let ac = s.coat_roughness * s.coat_roughness;
  let fc = f_schlick(hc_dot_v, vec3<f32>(0.04)).x * s.coat;
  let dc = d_ggx(max(dot(nc, hc), 0.0), ac);
  let vc = v_ggx(c_dot_v, c_dot_l, ac);
  return base * (1.0 - fc) + vec3<f32>(dc * vc * fc * c_dot_l * coat_energy);
}

// The sun on `s` (`l` towards it): its disc, [`SUN_RADIUS`], on a surface
// shaded along its own normal `n` (a bumped one takes [`source_brdf`] with
// its geometric normal).
fn brdf(s: Surface, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>) -> vec3<f32> {
  return source_brdf(s, n, n, v, l, l, SUN_RADIUS);
}

// The frame's material style (og.MaterialStyle; frame.toon,
// frame.outline_style, frame.shadow_tint): one shading rule for every lit
// surface, so a style changes the whole picture and not only its meshes.
// A mesh's material adds its own ramp, highlight and rim over the same
// bands (pbr.wgsl toon_ramp); the terrain, the grass, scattered copies,
// impostors and crowd cards, which carry no such maps, call style_sun,
// style_irradiance and style_local.

// The outline target's texel (Rgba8Unorm, read back as bytes by
// fxpost.wgsl `fs_outline`): the colour in 5:5:5 with the clump bit
// between green and blue (r the high byte, g the low), the width in
// eighths of a pixel (0: no line of its own), the object's id. A clump
// (a tree's crown, a scattered copy, the terrain) is lined only against
// the sky or another id, never between its own leaves or folds.
fn outline_bytes(color: vec3<f32>, width: f32, object: u32, clump: bool) -> vec4<f32> {
  let c = vec3<u32>(round(clamp(color, vec3<f32>(0.0), vec3<f32>(1.0)) * 31.0));
  let packed = (c.r << 11u) | (c.g << 6u) | (u32(clump) << 5u) | c.b;
  let w = u32(round(clamp(width, 0.0, 31.875) * 8.0));
  return vec4<f32>(f32(packed >> 8u), f32(packed & 255u), f32(w), f32(object)) / 255.0;
}

// A style line's width at the world point `p`: with the style's outline
// distance, nearer than it the line grows up to the near cap (default four
// times its width), farther it thins in proportion (never for an
// orthographic camera). Never under a
// pixel, where a far silhouette wants ink (inked-comic-3d's hills), unless
// `thin` (foliage): its line never grows past its width and fades out by
// coverage far off, so a wood is not filled with ink near or far.
fn style_line_width(width: f32, p: vec3<f32>, thin: bool) -> f32 {
  if (frame.outline_style.x <= 0.0 || frame.view_pos.w >= 0.5 || width <= 0.0) { return width; }
  let depth = max(dot(p - frame.view_pos.xyz, frame.view_forward.xyz), 0.01);
  let w = width * frame.outline_style.x / depth;
  if (thin) { return min(w, width); }
  return clamp(w, 1.0, max(min(31.0, width * frame.outline_style.w), 1.0));
}

// A clump's id in the outline target, 1 to 255, from where it stands
// (pbr.wgsl object_id for an instance): neighbouring clumps share one in 255.
fn clump_id(at: vec3<f32>) -> u32 {
  var h = 2166136261u;
  h = (h ^ bitcast<u32>(at.x)) * 16777619u;
  h = (h ^ bitcast<u32>(at.y)) * 16777619u;
  h = (h ^ bitcast<u32>(at.z)) * 16777619u;
  h = h ^ (h >> 16u);
  return 1u + h % 255u;
}

// Whether the frame's style is toon.
fn style_toon() -> bool {
  return frame.outline_style.z > 0.5;
}

// A band's step at `edge`: 0 below, 1 above, over `aa` either side (hard at 0).
fn style_step(x: f32, edge: f32, aa: f32) -> f32 {
  if (aa <= 0.0) { return select(0.0, 1.0, x > edge); }
  return smoothstep(edge - aa, edge + aa, x);
}

// The built-in toon ramp: N·L (times shadow) to the light received, in
// three bands, each edge over `aa`.
fn style_bands(t: f32, aa: f32) -> f32 {
  return 0.22 + 0.38 * style_step(t, 0.08, aa) + 0.4 * style_step(t, 0.45, aa);
}

// A band edge's half width for a fragment whose ramp input is `t`: its
// change over a pixel times the style's softness in pixels, never under
// one pixel (a harder step crawls on blades and leaves). Screen
// derivatives: called in uniform control flow.
fn style_edge(t: f32) -> f32 {
  return clamp(fwidthFine(t), 1e-4, 0.25) * max(frame.toon.x, 1.0);
}

// The sun on a surface under the style, and what the surface keeps of its
// ambient light (the style's shadow darkness).
struct StyleSun {
  direct: vec3<f32>,
  keep: f32,
};

// `shadow`: the sun's visibility; `aa`: style_edge of N·L. Lit: the BRDF,
// shadowed. Toon: the built-in bands on the surface's colour, matte (a
// metal in its own colour). Then the style's shadow darkness and its
// shadow tint, which takes what the shadow took of the light, once.
fn style_sun(s: Surface, n: vec3<f32>, v: vec3<f32>, l: vec3<f32>, shadow: f32, aa: f32) -> StyleSun {
  return style_sun_of(brdf(s, n, v, l) * shadow, s, n, l, shadow, aa);
}

// style_sun for a surface with its own lit term, `sunlit`: the sun's light
// on it per unit of the sun's colour, already shadowed (an impostor's,
// summed over the surfaces of a texel).
fn style_sun_of(sunlit: vec3<f32>, s: Surface, n: vec3<f32>, l: vec3<f32>, shadow: f32, aa: f32) -> StyleSun {
  let n_dot_l = max(dot(n, l), 0.0);
  let toon = style_toon();
  var direct = sunlit;
  var tinted = (1.0 - shadow) * n_dot_l;
  var lit = smoothstep(0.0, 0.25, n_dot_l * shadow);
  if (toon) {
    let dark = style_bands(0.0, 0.0);
    let band = style_bands(n_dot_l * shadow, aa);
    direct = mix(s.albedo, s.f0, s.metallic) / PI * band;
    tinted = style_bands(n_dot_l, aa) - band;
    lit = clamp((band - dark) / (1.0 - dark), 0.0, 1.0);
  }
  var o: StyleSun;
  o.keep = 1.0 - frame.outline_style.y * (1.0 - lit);
  direct *= o.keep;
  if (frame.shadow_tint.w > 0.0) {
    var tint = frame.shadow_tint.rgb * frame.shadow_tint.w;
    // Never more than the diffuse light the ramp took: a white tint fills the shadow, never outshines the lit side.
    if (toon) { tint = min(tint, vec3<f32>(1.0 / PI)); }
    // Tint both cast shadows (`tinted`) and unlit form shadows (`1 - lit`)
    // so shadowed hemispheres on toon/illustrated forms take the look's hue.
    let shade = max(tinted, (1.0 - lit) * select(0.35, 0.5, toon));
    direct += shade * tint * s.albedo;
  }
  o.direct = direct * frame.light_color.rgb;
  return o;
}

// The diffuse ambient light on a surface under the style, from the
// surface's own `irradiance` along its normal: under toon mixed towards one
// flat colour, the light from above and below averaged (MToon's equalised
// ambient; frame.toon.y 0 flat, 1 as given), so the bands sit on flat
// colour; both from the probe GI's gather `gi` at the point where it
// reaches (frame.wgsl ambient_light_from), so a toon room stays as dark as
// its walls make it. No screen derivatives.
fn style_irradiance(irradiance: vec3<f32>, p: vec3<f32>, gi: GiSample) -> vec3<f32> {
  if (!style_toon() || frame.toon.y >= 1.0) { return irradiance; }
  let up = vec3<f32>(0.0, 1.0, 0.0);
  let flat_env = 0.5 * (ambient_light_from(up, p, gi) + ambient_light_from(-up, p, gi));
  return mix(flat_env, irradiance, frame.toon.y);
}

// A point or spot light's light along `l` under the style: the BRDF (`ms`
// the surface's [`multiscatter`], `geo` its geometric normal), or under
// toon the bands, hard-edged.
fn style_local(s: Surface, n: vec3<f32>, geo: vec3<f32>, v: vec3<f32>, l: vec3<f32>, shadow: f32, ms: vec3<f32>) -> vec3<f32> {
  if (style_toon()) {
    return mix(s.albedo, s.f0, s.metallic) / PI * style_bands(max(dot(n, l), 0.0) * shadow, 0.0);
  }
  return source_brdf_kept(s, n, geo, v, l, l, 0.0, 1.0, ms) * shadow;
}
