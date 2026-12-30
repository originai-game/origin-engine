// Temporal antialiasing and temporal upscaling (TAAU): the jittered frame
// blended into the history. The history is reprojected through the depth
// buffer with the unjittered matrices (camera motion), or along the
// prepass's velocity where the prepass drew the pixel (moving and skinned
// objects: `still.y`), rejected off the frame, clamped to the current 3x3
// neighbourhood's colour box, and blended with luminance weights so bright
// pixels do not flicker. A surface whose colour moves by itself, which has no
// motion to follow, gives the history up where it shows something else than
// it did (`colour_news`). Under TAAU (`upscale.z`) the scene is drawn
// smaller than the output and this pass writes the output-sized history:
// each output pixel takes the scene sample nearest its centre this frame
// (the jitter walks those samples over it), weighted by how near it lies,
// so the history converges to the full resolution over the jitter's
// phases. A moving history is read with a 5-tap Catmull-Rom
// (history_catmull_rom), which keeps it sharp under motion; the tonemap
// sharpens after it (RenderDesc::taa_sharpen, post.wgsl `sharpened`). The
// alpha (the tone-mapped fraction of a pixel where untonemapped sprites
// lowered it, post.wgsl `tonemapped`) is blended with the colour's
// weights, the history's clamped to the neighbourhood's range as the
// colour is, so it follows a moving sprite without a trail. Prepended by
// fullscreen.wgsl.
@group(0) @binding(0) var current: texture_2d<f32>;
@group(0) @binding(1) var history: texture_2d<f32>;
// The depth buffer (Depth32Float) read as an unfilterable float texture:
// GLSL cannot textureLoad a texture_depth_2d.
@group(0) @binding(2) var depth: texture_2d<f32>;
@group(0) @binding(3) var linear_sampler: sampler;
@group(0) @binding(4) var<uniform> taa: Taa;
// The depth is read through this nearest sampler at the pixel's centre,
// which reads the texel textureLoad reads.
@group(0) @binding(5) var depth_sampler: sampler;
// The prepass's gbuffer (zw: velocity, uv per frame) and view depth (r:
// far where the prepass drew nothing); placeholders without a prepass.
@group(0) @binding(6) var velocity_tex: texture_2d<f32>;
@group(0) @binding(7) var view_depth_tex: texture_2d<f32>;
// The reactive target (post/reactive.rs): what the frame drew with no
// depth or motion of its own (blended surfaces, particles, strips) marked
// its coverage and light there, so under it the history is trusted less:
// its weight scaled by one minus the reactivity (reactive.wgsl; black,
// none, without it).
@group(0) @binding(8) var reactive_tex: texture_2d<f32>;
// The previous frame's scene depth. Unlike colour clipping, visibility
// can distinguish an uncovered surface from the occluder in its history.
@group(0) @binding(9) var previous_depth: texture_2d<f32>;
// The previous clip depth of the same surface as the prepass's XY motion.
@group(0) @binding(10) var motion_depth: texture_2d<f32>;
// The frame's pre-exposure (pre_exposure.wgsl): x its scale, z the inverse
// of the frame before's. The current image holds its light in the frame's
// scale, about the exposure it is shown at, so the HDR compression of the
// neighbourhood clip and the anti-flicker weights judge a colour at the
// brightness the tone curve will show it at, not as lit (a night scene's
// highlights are compressed as a day's are). The history holds the frame
// before's scale.
@group(0) @binding(11) var pre_exposure: texture_2d<f32>;

// A history texel's light (its alpha is none) in this frame's scale.
fn history_now(h: vec4<f32>) -> vec4<f32> {
  let pre = textureLoad(pre_exposure, vec2<i32>(0), 0);
  return vec4<f32>(h.rgb * (pre.x * pre.z), h.a);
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

// 5-tap Catmull-Rom over the 4x4 texels around `uv` (Jimenez, "Filmic SMAA",
// 2016): drops the four outer corners (weight <= 1/64) and renormalises the
// five cross bilinear taps, returning RGB and alpha together.
fn history_catmull_rom(uv: vec2<f32>) -> vec4<f32> {
  let size = vec2<f32>(textureDimensions(history));
  let p = uv * size;
  let t1 = floor(p - 0.5) + 0.5;
  let f = p - t1;
  let f2 = f * f;
  let f3 = f2 * f;
  let w0 = f * (-0.5 + f * (1.0 - 0.5 * f));
  let w1 = 1.0 + f2 * (-2.5 + 1.5 * f);
  let w2 = f * (0.5 + f * (2.0 - 1.5 * f));
  let w3 = f2 * (-0.5 + 0.5 * f);
  let w12 = w1 + w2;
  let t0 = (t1 - 1.0) / size;
  let t3 = (t1 + 2.0) / size;
  let t12 = (t1 + w2 / w12) / size;
  let wt = w12.x * w0.y;
  let wl = w0.x * w12.y;
  let wc = w12.x * w12.y;
  let wr = w3.x * w12.y;
  let wb = w12.x * w3.y;
  var c = sample_exact(history, linear_sampler, vec2<f32>(t12.x, t0.y)) * wt;
  c += sample_exact(history, linear_sampler, vec2<f32>(t0.x, t12.y)) * wl;
  c += sample_exact(history, linear_sampler, vec2<f32>(t12.x, t12.y)) * wc;
  c += sample_exact(history, linear_sampler, vec2<f32>(t3.x, t12.y)) * wr;
  c += sample_exact(history, linear_sampler, vec2<f32>(t12.x, t3.y)) * wb;
  let norm = 1.0 / (wt + wl + wc + wr + wb);
  c *= norm;
  return vec4<f32>(max(c.rgb, vec3<f32>(0.0)), clamp(c.a, 0.0, 1.0));
}

// Float32 roundoff in inverse/project matrix products, not a scene-depth
// threshold.
const DEPTH_ROUNDOFF: f32 = 32.0 * 1.1920929e-7;

fn saved_depth(at: vec2<i32>) -> f32 {
  let size = vec2<i32>(textureDimensions(previous_depth));
  let q = clamp(at, vec2<i32>(0), size - 1);
  return textureSampleLevel(previous_depth, depth_sampler, (vec2<f32>(q) + 0.5) / vec2<f32>(size), 0.0).r;
}

// Use the spatial reconstruction's same-surface depth allowance for history
// too: a smooth surface's depth changes across a texel, but sky and an
// unrelated foreground must not leak through a fractional motion tap.
fn same_surface(a: f32, b: f32) -> bool {
  return abs(a - b) <= max(b * 0.05, DEPTH_ROUNDOFF * 4.0);
}

// Moving geometry carries the previous depth of its own surface alongside
// its velocity. Reject each unrelated bilinear history tap and renormalise,
// rather than filtering background into the object's silhouette first.
struct SurfaceHistory { color: vec4f, weight: f32 };
fn surface_history(uv: vec2<f32>, expected: f32) -> SurfaceHistory {
  let size = vec2<i32>(textureDimensions(history));
  let p = uv * vec2<f32>(size) - 0.5;
  let base = vec2<i32>(floor(p));
  let f = fract(p);
  var sum = vec4<f32>(0.0);
  var weight = 0.0;
  for (var y = 0; y < 2; y++) {
    for (var x = 0; x < 2; x++) {
      let q = clamp(base + vec2<i32>(x, y), vec2<i32>(0), size - 1);
      let tap_uv = (vec2<f32>(q) + 0.5) / vec2<f32>(size);
      let scene = vec2<i32>(floor(tap_uv * vec2<f32>(textureDimensions(previous_depth)) + taa.previous_jitter.xy));
      let w = select(1.0 - f.x, f.x, x == 1) * select(1.0 - f.y, f.y, y == 1);
      if (same_surface(saved_depth(scene), expected)) {
        sum += textureLoad(history, q, 0) * w;
        weight += w;
      }
    }
  }
  if (weight > 1e-5) { return SurfaceHistory(sum / weight, weight); }
  return SurfaceHistory(vec4f(0.0), 0.0);
}

// Blackman-Harris spatial window weight for squared distance `d2` (in scene
// pixels squared, support radius 1.5): smooth anti-aliased spatial fallback
// on disocclusion under TAA and TAAU without ringing.
fn blackman_harris(d2: f32) -> f32 {
  return exp(-2.29 * d2);
}

// A new history takes only the current frame, with the same jittered
// bilinear upscale as the full resolve. Its own entry point lets the
// first frame compile without reprojection or neighbourhood rejection.
fn fresh(in: VsOut) -> vec4<f32> {
  if (taa.upscale.z > 0.5) {
    let size = taa.params.yz;
    let s = in.pos.xy / taa.upscale.xy * size;
    return sample_exact(current, linear_sampler, (s + taa.still.zw) / size);
  }
  return textureLoad(current, vec2<i32>(in.pos.xy), 0);
}

@fragment
fn fs_fresh(in: VsOut) -> @location(0) vec4<f32> {
  return finite_half(fresh(in));
}

@fragment
fn fs(in: VsOut) -> @location(0) vec4<f32> {
  return finite_half(resolve(in, false));
}

// SMAA T2x's two-frame mean (Jimenez et al., MIT:
// third_party/smaa/LICENSE.txt), using the engine's existing reprojection
// and neighbourhood rejection instead of storing velocity in opacity.
// Both inputs are raw SMAA frames; the result never feeds the history.
@fragment
fn fs_smaa(in: VsOut) -> @location(0) vec4<f32> {
  let c = resolve(in, true);
  return vec4<f32>(to_output(c.rgb, in.pos.xy, true), c.a);
}

fn resolve(in: VsOut, smaa: bool) -> vec4<f32> {
  if (taa.params.x >= 1.0) { return fresh(in); }
  let size = vec2<i32>(taa.params.yz);
  let inv_size = 1.0 / vec2<f32>(size);
  let out_size = taa.upscale.xy;
  let upscale = taa.upscale.z > 0.5;
  let jitter = taa.still.zw;
  let px = vec2<i32>(in.pos.xy);
  // This pixel's place in the (unjittered) image, in scene pixels, and the
  // scene sample nearest it this frame: scene pixel k shows the image at
  // k + 0.5 - jitter. `off` is how far that sample lies, in output pixels.
  var at = px;
  var off = vec2<f32>(0.0);
  var s = in.pos.xy;
  if (upscale) {
    s = in.pos.xy / out_size * vec2<f32>(size);
    at = clamp(vec2<i32>(floor(s + jitter)), vec2<i32>(0), size - 1);
    off = (s - (vec2<f32>(at) + 0.5 - jitter)) * out_size * inv_size;
  }
  let cur4 = textureLoad(current, at, 0);
  var cur = cur4.rgb;
  let center_depth = textureSampleLevel(depth, depth_sampler, (vec2<f32>(at) + 0.5) * inv_size, 0.0).r;

  // Single 3x3 sweep computes:
  // 1. Reversible-tonemapped YCoCg moments (m1, m2) and min/max bounds for
  //    variance clipping (Salvi 2016) without HDR firefly inflation.
  // 2. Closest-depth texel (`motion_at`) for universal 3x3 velocity dilation
  //    in both 1x TAA and TAAU (reversed-Z: largest depth is closest).
  // 3. Depth-aware Blackman-Harris spatial reconstruction for crisp
  //    disocclusion fallback at zero extra texture fetch cost.
  var lo = vec3<f32>(1e9);
  var hi = vec3<f32>(-1e9);
  var m1 = vec3<f32>(0.0);
  var m2 = vec3<f32>(0.0);
  var a_lo = 1e9;
  var a_hi = -1e9;
  var motion_at = at;
  var closest_depth = center_depth;
  var farthest_depth = center_depth;
  var spatial = vec4<f32>(0.0);
  var spatial_w = 0.0;
  var footprint = vec4f(0.0);
  var nearer = vec4f(0.0);
  let bh_center = s + jitter;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let q = clamp(at + vec2<i32>(x, y), vec2<i32>(0), size - 1);
      let t = textureLoad(current, q, 0);
      let c = tonemap_ycocg(t.rgb);
      lo = min(lo, c);
      hi = max(hi, c);
      m1 += c;
      m2 += c * c;
      a_lo = min(a_lo, t.a);
      a_hi = max(a_hi, t.a);
      let d = select(
        textureSampleLevel(depth, depth_sampler, (vec2<f32>(q) + 0.5) * inv_size, 0.0).r,
        center_depth,
        x == 0 && y == 0,
      );
      if (d > closest_depth) {
        closest_depth = d;
        motion_at = q;
      }
      farthest_depth = min(farthest_depth, d);
      // Same-surface Blackman-Harris weight for disocclusion reconstruction.
      let delta = vec2<f32>(q) + 0.5 - bh_center;
      let surface_w = select(0.0, 1.0, same_surface(d, center_depth));
      if (!upscale && !smaa && d > center_depth && surface_w == 0.0) {
        nearer += vec4f(c, 1.0);
      }
      let w = blackman_harris(dot(delta, delta));
      footprint += vec4f(c, 1.0) * w;
      let bw = w * select(surface_w, 1.0, x == 0 && y == 0);
      spatial += t * bw;
      spatial_w += bw;
    }
  }
  // A rejected history leaves just one jittered sample even at native
  // resolution. Reconstruct the pixel from its own depth layer there too;
  // otherwise gaps between moving leaves flash their raw background.
  // SMAA's input already went through its spatial pass.
  var fallback = select(cur4, spatial / max(spatial_w, 1e-5), !smaa && spatial_w > 0.0);

  // A jitter sample sees either a needle or the sky through it. Where
  // both share the footprint, reconstruct coverage across layers on a
  // history miss. The 5% tolerance for reprojecting a surface can fit a
  // whole tuft. Detect layers a few scene pixels apart in depth instead.
  // Never mix different tonemap layers or SMAA frames.
  let mean = m1 * (1.0 / 9.0);
  let sigma = sqrt(max(m2 * (1.0 / 9.0) - mean * mean, vec3<f32>(0.0)));
  let spread = closest_depth - farthest_depth;
  let leaf_edge = !smaa && taa.still.y > 0.5 && a_lo == a_hi &&
    spread > max(closest_depth * 3.0 * inv_size.y, DEPTH_ROUNDOFF) &&
    textureLoad(view_depth_tex, motion_at, 0).g < 0.0 && prepass_matches_hw(motion_at, closest_depth);
  if (leaf_edge) {
    // A lone dark gap or bright tip can own the centre of the jittered
    // kernel. Bound its contribution by the same neighbourhood moments
    // used for history. A continuous edge has support on both sides.
    let covered = clamp(footprint.xyz / footprint.w, mean - sigma, mean + sigma);
    fallback = vec4f(untonemap_ycocg(covered), cur4.a);
  }

  // Motion: camera reprojection through depth, or prepass velocity where the
  // prepass surface matches the final hardware depth (rejecting the velocity
  // of what lies behind a surface the main pass drew in front of it).
  let here = in.pos.xy / out_size;
  let reprojected = camera_reprojection(at, size, center_depth);
  var motion = reprojected.xy;
  var own_motion = false;
  var own_motion_at = at;
  if (taa.still.y > 0.5 && prepass_matches_hw(at, center_depth)) {
    let v = textureLoad(velocity_tex, at, 0).zw;
    own_motion = any(abs(v - motion) * out_size > vec2<f32>(0.5));
    motion = v;
  }
  let depth_valid = taa.previous_jitter.z > 0.5;
  // Visibility compares the actual raster sample, not this output pixel's
  // unjittered centre. Otherwise a static sloping floor can reject valid
  // history every few jitter phases and leave dotted edges and seams.
  let sample_uv = (vec2<f32>(at) + 0.5 - jitter) * inv_size;
  var previous_sample = sample_uv - motion;
  var check_visibility = !smaa && !own_motion && depth_valid;
  var expected = select(reprojected.z, closest_depth, taa.still.x > 0.5 && !upscale);
  if (any(motion_at != at)) {
    let foreground = camera_reprojection(motion_at, size, closest_depth);
    var fg_motion = foreground.xy;
    var fg_own = false;
    if (taa.still.y > 0.5 && prepass_matches_hw(motion_at, closest_depth)) {
      let v = textureLoad(velocity_tex, motion_at, 0).zw;
      fg_own = any(abs(v - fg_motion) * out_size > vec2<f32>(0.5));
      fg_motion = v;
    }
    if (leaf_edge || upscale || fg_own || any(abs(fg_motion - motion) * out_size > vec2<f32>(0.25))) {
      motion = fg_motion;
      own_motion = fg_own;
      own_motion_at = motion_at;
    } else {
      // A gap between leaves can expose a different stem on each jitter.
      // When both layers travel together within a quarter pixel, the
      // foreground still covers this footprint. Compare in previous clip
      // space even while the camera moves forward.
      expected = max(expected, foreground.z);
    }
  }
  // A gap can hit soil at the centre while the nearest blade supplies
  // the history lookup. Test that blade's drawn previous position,
  // including subpixel wind, rather than rejecting it against the soil.
  // Faster motion already checks each history tap in surface_history.
  if (leaf_edge && depth_valid) {
    previous_sample = sample_uv - motion;
    expected = textureLoad(motion_depth, motion_at, 0).r;
    if (expected < 0.0) { return fallback; }
    check_visibility = !own_motion;
  }
  if (check_visibility && was_occluded(previous_sample, expected)) {
    // A straight edge can occupy at most half the neighbours. Beyond
    // that, ease into this frame's coverage estimate for a narrow gap.
    // Keep different tonemap layers separate and bound HDR outliers.
    if (!leaf_edge && nearer.w > 4.0 && a_lo == a_hi) {
      let coverage = smoothstep(4.0, 7.0, nearer.w) * (nearer.w / 9.0);
      let mixed = mix(tonemap_ycocg(fallback.rgb), nearer.xyz / nearer.w, coverage);
      return vec4f(untonemap_ycocg(mixed), fallback.a);
    }
    return fallback;
  }

  var hist4: vec4<f32>;
  var history_weight = 1.0;
  let motion_px = abs(motion) * out_size;
  // Camera and object motion can cancel on screen without implying
  // visibility in the previous frame. Check such objects at zero UV speed too.
  if (all(motion_px < vec2<f32>(1e-3)) && !(own_motion && depth_valid)) {
    hist4 = textureLoad(history, px, 0);
  } else {
    let prev_uv = here - motion;
    if (any(prev_uv < vec2<f32>(0.0)) || any(prev_uv > vec2<f32>(1.0))) {
      return fallback;
    }
    if (own_motion && depth_valid) {
      let taps = surface_history(prev_uv, textureLoad(motion_depth, own_motion_at, 0).r);
      if (taps.weight == 0.0) { return fallback; }
      hist4 = taps.color;
      history_weight = min(taps.weight, 1.0);
    } else {
      // Repeated bilinear reprojection diffuses thin geometry during a
      // subpixel pan (the fractional-pan TAAU contract).
      hist4 = history_catmull_rom(prev_uv);
    }
  }
  // (SMAA's two frames are the display's, after the tone curve: no scale between them.)
  if (!smaa) { hist4 = history_now(hist4); }

  // Under TAAU a sample counts as much as it is near this pixel's centre
  // (a Gaussian of about half an output pixel).
  let near = select(1.0, exp(-2.0 * dot(off, off)), upscale);
  // Variance-guided YCoCg clipping box intersected with min/max bounds:
  // tighter (gamma = 1.0) under motion to suppress ghosting, slightly wider
  // (gamma = 1.25) when still to preserve subpixel detail.
  let speed = length(motion_px);
  let gamma = select(mix(1.25, 0.95, clamp(speed * 0.25, 0.0, 1.0)), 0.95, own_motion);
  let box_min = max(lo, mean - gamma * sigma);
  let box_max = min(hi, mean + gamma * sigma);

  let hist_tm = tonemap_ycocg(hist4.rgb);
  // Component-wise YCoCg variance clamp (Salvi 2016): strictly 1-Lipschitz on
  // each channel so 1-ULP FP16 chroma drift on low-chroma surfaces never
  // collapses luminance Y in TAA/SSR feedback loops.
  let clipped_tm = clamp(hist_tm, box_min, box_max);
  // Under static TAAU, ease clipping far from this frame's jitter sample so
  // subpixel thin geometry survives between jitter hits; disable relaxation
  // whenever the pixel or dilated foreground moves.
  var relax = select(0.0, 0.85 * (1.0 - near) * (1.0 - clamp(speed * 0.5, 0.0, 1.0)), upscale && !own_motion);
  // Background a moving object uncovered over the jitter cycle shows
  // through on alternate jitter phases as a checker in its wake unless
  // clipped: no relaxation near anything moving on its own.
  if (relax > 0.0 && taa.still.y > 0.5 && moving_near(at)) {
    relax = 0.0;
  }
  let hist = untonemap_ycocg(mix(clipped_tm, hist_tm, relax));
  let hist_a = mix(clamp(hist4.a, a_lo, a_hi), hist4.a, relax);

  // Drop stale bright transients (vanished flash/lightning/light off) whose
  // history luminance exceeds 2x the brightest current neighbour.
  let top = untonemap_ycocg(hi).r * 0.25 + untonemap_ycocg(hi).g * 0.5 + untonemap_ycocg(hi).b * 0.25;
  let gone = clamp((rgb_to_ycocg(hist4.rgb).x - top) / max(top, 1e-4) - 1.0, 0.0, 1.0);

  if (smaa) { return mix(cur4, vec4<f32>(hist, hist_a), 0.5 * (1.0 - gone) * history_weight); }
  var current_weight = taa.params.x;
  if (leaf_edge) {
    // In a two-tone 3x3 footprint a line of three is sqrt(2) deviations
    // from the mean, a lone tip sqrt(8). Keep the line's raw sample when
    // history agrees, but retain coverage across gaps to distant layers.
    let y = tonemap_ycocg(cur).x;
    let error = max(abs(y - mean.x), abs(y - hist_tm.x)) / max(sigma.x, 1e-5);
    let support = history_weight * (1.0 - smoothstep(sqrt(2.0), 2.0, error))
      * (1.0 - smoothstep(0.05, 0.20, spread / closest_depth));
    cur = mix(cur, fallback.rgb, 0.5 * (1.0 - support));
    current_weight = mix(current_weight, 1.0, 0.15 * support * smoothstep(0.5, 2.0, speed));
  }
  let reactive_size = vec2<i32>(textureDimensions(reactive_tex));
  let mask = textureLoad(reactive_tex, min(at, reactive_size - 1), 0).rg;
  var react = reactivity(mask, max(dot(cur, LUMA), 0.0));
  if (taa.still.y > 0.5 && textureLoad(view_depth_tex, at, 0).g >= 16777216.0 && prepass_matches_hw(at, center_depth)) {
    let seen = footprint.xyz / footprint.w;
    // (Most of it shows what it did: only the rest reads the history around.)
    if (length(seen - hist_tm) > 0.5 * NEWS.x * max(length(max(hi, hist_tm) - min(lo, hist_tm)), 0.05)) {
      let news = colour_news(seen, lo, hi, here - motion, max(round(out_size * inv_size), vec2<f32>(1.0)));
      cur = mix(cur, untonemap_ycocg(seen), news);
      react = max(react, REACTIVE_CAP * news);
    }
  }
  let a = mix(1.0 - (1.0 - current_weight * near) * (1.0 - react), 1.0, gone);
  // Compressed-luma anti-flicker weights (Tardif): preserve HDR specular
  // energy while keeping bright subpixel flicker bounded to 2:1, on the
  // pre-exposed luma.
  let lc = max(dot(cur, LUMA), 0.0);
  let lh = max(dot(hist, LUMA), 0.0);
  let wc = a / (1.0 + lc / (1.0 + lc));
  let wh = (1.0 - a) / (1.0 + lh / (1.0 + lh));
  // Renormalising the visible taps recovers their colour, not their
  // coverage. Fill the rejected fraction with this frame's reconstruction
  // so a sliver of surviving history cannot carry the whole silhouette.
  let blended = (vec4f(cur, cur4.a) * wc + vec4f(hist, hist_a) * wh) / (wc + wh);
  return mix(fallback, blended, history_weight);
}

// Whether a surface whose colour moves by itself (material.wgsl
// `prepass_material`) shows something else than its history does, 0 to 1:
// this frame's reconstruction of the pixel (`seen`, its Blackman-Harris
// footprint) against the history around `uv` under the same kernel, as a
// share of the colours of the frame's box `lo` to `hi` and the history's.
// An edge that stands still is the same under both, whatever the jitter
// hits, and stays antialiased; `step` is a scene pixel in history texels.
fn colour_news(seen: vec3<f32>, lo: vec3<f32>, hi: vec3<f32>, uv: vec2<f32>, step: vec2<f32>) -> f32 {
  let last = vec2<i32>(taa.upscale.xy) - 1;
  let place = uv * taa.upscale.xy;
  let at = floor(place) + 0.5;
  var was = vec4<f32>(0.0);
  var least = lo;
  var most = hi;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let q = at + step * vec2<f32>(f32(x), f32(y));
      let h = tonemap_ycocg(history_now(textureLoad(history, clamp(vec2<i32>(floor(q)), vec2<i32>(0), last), 0)).rgb);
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

// Whether the prepass surface at `q` matches the final hardware depth `hw_d`
// (rejecting the prepass's velocity under a surface it does not hold: a blended one in front).
fn prepass_matches_hw(q: vec2<i32>, hw_d: f32) -> bool {
  let pd = textureLoad(view_depth_tex, q, 0).r;
  if (is_sky_depth(pd)) { return false; }
  let vd = hw_view_depth(hw_d, taa.device_to_view, 1.0e20);
  return abs(vd - pd) <= max(0.05, 0.02 * pd);
}

// xy: camera motion (uv/frame); z: this surface's previous window depth.
fn camera_reprojection(q: vec2<i32>, size: vec2<i32>, d: f32) -> vec3<f32> {
  if (taa.still.x > 0.5) { return vec3<f32>(0.0, 0.0, d); }
  let uv = (vec2<f32>(q) + 0.5) / vec2<f32>(size);
  let w = taa.inv_view_proj * vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, d, 1.0);
  if (abs(w.w) <= 1e-6) { return vec3<f32>(0.0, 0.0, d); }
  let world = w.xyz / w.w;
  let cur_clip = taa.cur_view_proj * vec4<f32>(world, 1.0);
  let prev_clip = taa.prev_view_proj * vec4<f32>(world, 1.0);
  if (cur_clip.w <= 1e-4 || prev_clip.w <= 1e-4) { return vec3<f32>(0.0, 0.0, d); }
  let motion = (cur_clip.xy / cur_clip.w - prev_clip.xy / prev_clip.w) * vec2<f32>(0.5, -0.5);
  return vec3<f32>(motion, prev_clip.z / prev_clip.w);
}

// TAAU's guard on its static relaxation: background a moving object
// uncovered over the jitter cycle shows through on alternate jitter phases
// unless clipped. Two passes over MOVING_TILE x MOVING_TILE tiles of the
// scene before the resolve mark the tiles that something moving on its own
// (an object, a skinned mesh: its motion vectors past the camera's) may
// have uncovered: `fs_moving_tiles` the farthest reach of such a sample in
// each tile (eight frames of its motion and two pixels more), then
// `fs_moving_near` each tile within that reach of one, every pixel of it
// counted. The resolve reads the one texel of its pixel (`moving_near`).
const MOVING_TILE: i32 = 8;
// The moving tiles: their reach (the second pass's input), or whether one
// reaches the tile (the resolve's); black without TAAU.
@group(0) @binding(12) var moving_tex: texture_2d<f32>;

// How far round scene pixel `q` the background its sample uncovered over
// the jitter cycle reaches, in scene pixels; 0 where it does not move on
// its own.
fn own_reach(q: vec2<i32>, size: vec2<i32>, out_size: vec2<f32>) -> f32 {
  let hw_d = textureSampleLevel(depth, depth_sampler, (vec2<f32>(q) + 0.5) / vec2<f32>(size), 0.0).r;
  if (!prepass_matches_hw(q, hw_d)) { return 0.0; }
  let own = textureLoad(velocity_tex, q, 0).zw - camera_reprojection(q, size, hw_d).xy;
  if (!any(abs(own) * out_size > vec2<f32>(0.5))) { return 0.0; }
  return 2.0 + 8.0 * length(own * vec2<f32>(size));
}

@fragment
fn fs_moving_tiles(in: VsOut) -> @location(0) vec4<f32> {
  let size = vec2<i32>(taa.params.yz);
  let base = vec2<i32>(in.pos.xy) * MOVING_TILE;
  var reach = 0.0;
  for (var y = 0; y < MOVING_TILE; y++) {
    for (var x = 0; x < MOVING_TILE; x++) {
      let q = base + vec2<i32>(x, y);
      if (all(q < size)) { reach = max(reach, own_reach(q, size, taa.upscale.xy)); }
    }
  }
  return vec4<f32>(reach, 0.0, 0.0, 1.0);
}

// How many tiles away a moving sample counts: the guard looks 15 scene
// pixels round a pixel at most, and a tile 3 away starts 17 off.
const MOVING_REACH_TILES: i32 = 2;

@fragment
fn fs_moving_near(in: VsOut) -> @location(0) vec4<f32> {
  let tiles = vec2<i32>(textureDimensions(moving_tex));
  let t = vec2<i32>(in.pos.xy);
  for (var y = -MOVING_REACH_TILES; y <= MOVING_REACH_TILES; y++) {
    for (var x = -MOVING_REACH_TILES; x <= MOVING_REACH_TILES; x++) {
      let n = t + vec2<i32>(x, y);
      if (any(n < vec2<i32>(0)) || any(n >= tiles)) { continue; }
      // The nearest two pixels of the tiles lie this far apart (the
      // larger of the two axes'): the reach a sample of `n` needs.
      let gap = max(abs(vec2<i32>(x, y)) - 1, vec2<i32>(0)) * MOVING_TILE + select(vec2<i32>(0), vec2<i32>(1), vec2<i32>(x, y) != vec2<i32>(0));
      let reach = textureLoad(moving_tex, n, 0).r;
      if (reach > 0.0 && reach >= f32(max(gap.x, gap.y))) {
        return vec4<f32>(1.0, 0.0, 0.0, 1.0);
      }
    }
  }
  return vec4<f32>(0.0, 0.0, 0.0, 1.0);
}

// Whether something moving on its own may have uncovered the background at
// scene pixel `at` over the jitter cycle (`fs_moving_near`).
fn moving_near(at: vec2<i32>) -> bool {
  let tiles = vec2<i32>(textureDimensions(moving_tex));
  return textureLoad(moving_tex, min(at / MOVING_TILE, tiles - 1), 0).r > 0.5;
}

fn was_occluded(uv: vec2<f32>, expected: f32) -> bool {
  let size = vec2<i32>(textureDimensions(previous_depth));
  // Colour history is unjittered; the saved scene depth is not. The
  // farthest of the four footprint taps is conservative at thin edges:
  // reject only when every tap had a closer surface, not merely one.
  let at = vec2<i32>(floor(uv * vec2<f32>(size) + taa.previous_jitter.xy - 0.5));
  var farthest = 1.0;
  for (var y = 0; y < 2; y++) {
    for (var x = 0; x < 2; x++) {
      let d = saved_depth(at + vec2<i32>(x, y));
      farthest = min(farthest, d);
    }
  }
  return expected < farthest - DEPTH_ROUNDOFF;
}

// The view depth the passes after the resolve read (`depth.resolved`,
// post/graph/temporal.rs): the prepass's (`view_depth_tex`, the visible
// surface's), resolved over the jitter's frames as the colour is, so that
// what those passes find on depth (ink on depth edges, the depth of
// field's focus) stands still where the frame does.
// Each pixel takes the sample TAA takes this frame and blends it into the
// last frame's resolved depth (`resolved_depth`) moved along the prepass's
// velocity and clamped to the 3x3 round the sample, in inverse depth (a
// pixel half over the sky is nearer half the sky than half way to it);
// the green channel (the prepass's material bits) is the sample's own.
@group(0) @binding(13) var resolved_depth: texture_2d<f32>;

@fragment
fn fs_resolve_depth(in: VsOut) -> @location(0) vec4<f32> {
  let size = vec2<i32>(taa.params.yz);
  let out_size = taa.upscale.xy;
  var at = vec2<i32>(in.pos.xy);
  if (taa.upscale.z > 0.5) {
    let s = in.pos.xy / out_size * vec2<f32>(size);
    at = clamp(vec2<i32>(floor(s + taa.still.zw)), vec2<i32>(0), size - 1);
  }
  let cur = textureLoad(view_depth_tex, at, 0);
  if (taa.params.x >= 1.0) { return vec4<f32>(cur.rg, 0.0, 1.0); }
  var lo = 1e30;
  var hi = 0.0;
  for (var y = -1; y <= 1; y++) {
    for (var x = -1; x <= 1; x++) {
      let q = clamp(at + vec2<i32>(x, y), vec2<i32>(0), size - 1);
      let inv = 1.0 / max(textureLoad(view_depth_tex, q, 0).r, 1e-6);
      lo = min(lo, inv);
      hi = max(hi, inv);
    }
  }
  let prev_uv = in.pos.xy / out_size - textureLoad(velocity_tex, at, 0).zw;
  let inv_cur = 1.0 / max(cur.r, 1e-6);
  if (any(prev_uv < vec2<f32>(0.0)) || any(prev_uv >= vec2<f32>(1.0))) {
    return vec4<f32>(cur.rg, 0.0, 1.0);
  }
  let prev_size = vec2<i32>(textureDimensions(resolved_depth));
  let prev_at = min(vec2<i32>(prev_uv * vec2<f32>(prev_size)), prev_size - 1);
  let inv_hist = clamp(1.0 / max(textureLoad(resolved_depth, prev_at, 0).r, 1e-6), lo, hi);
  let inv = mix(inv_hist, inv_cur, taa.params.x);
  return vec4<f32>(1.0 / max(inv, 1e-12), cur.g, 0.0, 1.0);
}
