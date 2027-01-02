// The screen-space GI's denoiser (post/gi_denoise.rs), at the GI's
// resolution, between its gather (ssgi.wgsl fs_ssgi, `ao.raw`) and the
// lit passes' AO target: a temporal accumulation, then an edge-avoiding
// à-trous wavelet filter guided by the variance it measured, after
// Schied et al., "Spatiotemporal Variance-Guided Filtering" (HPG 2017)
// and Dammertz et al., "Edge-Avoiding À-Trous Wavelet Transform for fast
// Global Illumination Filtering" (HPG 2010).
//
// cs_gi_temporal reprojects last frame's accumulation along the prepass
// velocity, keeps the history texels whose view depth is where the pixel's
// surface was (a disoccluded or moved texel is dropped), and blends the
// gather in by 1 / the frames accumulated, at most GI_HISTORY and fewer
// where the light has left the history: the bounce, the occlusion and the
// second moments of their luminance and occlusion, from which the filter's
// variance comes. It also writes the guide the
// filter reads: the texel's view depth and the facing of its surface,
// rebuilt from the depths round it (line_geometry.wgsl `shape_normal`), so a normal map's
// relief never stops the filter.
//
// cs_gi_atrous is one of GI_PASSES iterations of a 5 x 5 B3-spline kernel
// with holes 1, 2, 4, 8 texels apart, each tap weighted by whether it lies
// on the centre's surface (the distance from its plane, within the texels'
// footprint) and faces its way, and, for the bounce's luminance and the
// occlusion, by how far its value lies from the centre's in standard
// deviations: the noise is averaged out, an edge of the light or of a
// contact's occlusion is kept. The bounce's chroma (YCoCg) takes the
// geometric weights alone, so the coloured speckle of a few rays seeing a
// red wall or the blue sky is spread over the surface while its brightness
// keeps its edges. The last iteration writes the AO target the lit passes
// (or at half resolution fs_gi_upsample) read. Prepended by
// fxpost_uniform.wgsl and line_geometry.wgsl.

// One iteration's step (gi_denoise.rs `GiStep`).
struct GiStep {
  // Texels between the kernel's taps (1, 2, 4, 8).
  step: i32,
  // 1 on the first iteration: its variance comes from the temporal
  // pass's moments (`in_var` holds them), else from the iteration before.
  first: u32,
  // 1 on the last: the occlusion, which GTAO's term overshoots before it
  // is averaged (fxpost.wgsl gtao_core), is clamped to 1.
  last: u32,
  pad: u32,
};

@group(0) @binding(0) var<uniform> fxp: FxPost;
@group(0) @binding(1) var<uniform> gstep: GiStep;
// The gather at the GI's resolution (ssgi.wgsl: r occlusion, gba bounce).
@group(0) @binding(2) var raw: texture_2d<f32>;
// The prepass view depth and gbuffer (oct normal, velocity), full size.
@group(0) @binding(3) var tex_depth: texture_2d<f32>;
@group(0) @binding(4) var tex_gbuffer: texture_2d<f32>;
// Last frame's accumulation and its moments (second moment of the bounce's
// luminance, of the occlusion, the frames accumulated, the view depth).
@group(0) @binding(5) var prev_color: texture_2d<f32>;
@group(0) @binding(6) var prev_meta: texture_2d<f32>;
@group(0) @binding(7) var out_history: texture_storage_2d<rgba16float, write>;
@group(0) @binding(8) var out_meta: texture_storage_2d<rgba16float, write>;
// The filter's guide: view depth (f32) and view-space normal (oct-packed
// in rg32uint under Caps::RG32_STORAGE, or rgba32float on Compat).
//#hook gi_guide_io
@group(0) @binding(11) var in_color: texture_2d<f32>;
// The first iteration: the moments (prev_meta's layout); later ones: the
// variance of the luminance (x) and of the occlusion (y).
@group(0) @binding(12) var in_var: texture_2d<f32>;
@group(0) @binding(13) var out_color: texture_storage_2d<rgba16float, write>;
@group(0) @binding(14) var out_var: texture_storage_2d<rgba16float, write>;

// The most frames the accumulation averages: about a third of a second at
// 60 Hz, so a change of the light (the bounce reads last frame's image)
// settles within it.
const GI_HISTORY: f32 = 24.0;
// Frames accumulated before the moments give the variance; fewer, it is
// the 3 x 3 neighbourhood's.
const GI_MOMENTS_AFTER: f32 = 4.0;
// The luminance and occlusion weights' width in standard deviations.
const GI_SIGMA_LUMA: f32 = 4.0;
const GI_SIGMA_AO: f32 = 3.0;
// The normal weight's power.
const GI_NORMAL_POWER: f32 = 32.0;

// The bounce's luminance as YCoCg's Y.
fn gi_y(c: vec3<f32>) -> f32 {
  return dot(c, vec3<f32>(0.25, 0.5, 0.25));
}

// How many full-resolution pixels a GI texel spans (1, or 2 at half
// resolution: the texel's gather was searched at pixel 2q).
fn gi_divisor() -> i32 {
  return select(1, 2, fxp.ao.z > 1.5);
}

// The prepass pixel GI texel `q` was searched at.
fn gi_pixel(q: vec2<i32>) -> vec2<i32> {
  return clamp(q * gi_divisor(), vec2<i32>(0), vec2<i32>(textureDimensions(tex_depth)) - 1);
}

// Its uv, the pixel's centre.
fn gi_uv(px: vec2<i32>) -> vec2<f32> {
  return (vec2<f32>(px) + 0.5) * fxp.screen.zw;
}

// The world size of a GI texel at view depth `d`.
fn gi_footprint(d: f32) -> f32 {
  let unit = 2.0 / (fxp.proj[1][1] * fxp.screen.y) * f32(gi_divisor());
  return select(unit * d, unit, fxp.cam.y > 0.5);
}

@compute @workgroup_size(8, 8)
fn cs_gi_temporal(@builtin(global_invocation_id) id: vec3<u32>) {
  let size = textureDimensions(raw);
  if (any(id.xy >= size)) { return; }
  let q = vec2<i32>(id.xy);
  let now = textureLoad(raw, q, 0);
  let px = gi_pixel(q);
  let d = textureLoad(tex_depth, px, 0).r;
  if (is_sky_depth(d)) {
    textureStore(out_history, q, vec4<f32>(1.0, 0.0, 0.0, 0.0));
    textureStore(out_meta, q, vec4<f32>(0.0, 1.0, 0.0, SKY_VIEW_DEPTH));
    gi_store_guide(q, SKY_VIEW_DEPTH, vec3<f32>(0.0, 0.0, 1.0));
    return;
  }
  let ortho = fxp.cam.y > 0.5;
  let n = shape_normal(tex_depth, fxp.inv_proj, px);
  gi_store_guide(q, d, n);
  let uv = gi_uv(px);
  // Where the surface was last frame and how far from the camera: the
  // velocity for its place, the camera's move for its depth.
  let p = view_point(fxp.inv_proj, uv, d);
  let was = fxp.prev_from_view * vec4<f32>(p, 1.0);
  let expected = select(was.w, d, ortho);
  let facing = abs(dot(n, select(normalize(-p), vec3<f32>(0.0, 0.0, 1.0), ortho)));
  let tolerance = expected * (0.01 + 0.04 * (1.0 - facing)) + 2.0 * gi_footprint(d);
  var hist = vec4<f32>(0.0);
  var hmeta = vec4<f32>(0.0);
  var weight = 0.0;
  // gi2.w: the history is last frame's; the AO debug views show the
  // gather as it came.
  if (fxp.gi2.w > 0.5 && fxp.cam.w < 0.5) {
    let prev_uv = uv - textureLoad(tex_gbuffer, px, 0).zw;
    let hsize = vec2<i32>(textureDimensions(prev_color));
    // (A texel stands at its pixel, not at the middle of those it spans.)
    let at = (prev_uv * fxp.screen.xy - 0.5) / f32(gi_divisor());
    let base = vec2<i32>(floor(at));
    let f = at - floor(at);
    for (var k = 0; k < 4; k++) {
      let o = vec2<i32>(k & 1, k >> 1);
      let t = base + o;
      if (any(t < vec2<i32>(0)) || any(t >= hsize)) { continue; }
      let m = textureLoad(prev_meta, t, 0);
      if (m.z < 1.0 || abs(m.w - expected) > tolerance) { continue; }
      let w = select(1.0 - f.x, f.x, o.x == 1) * select(1.0 - f.y, f.y, o.y == 1);
      hist += textureLoad(prev_color, t, 0) * w;
      hmeta += m * w;
      weight += w;
    }
  }
  var frames = 1.0;
  if (weight > 0.05) {
    // The history's light is in the exposure of the frame before
    // (ssgi.wgsl): into this frame's, its second moment by the square.
    let k = fxp.exposure.x * fxp.exposure.z;
    hist = vec4<f32>(hist.r, hist.gba * k) / weight;
    hmeta = vec4<f32>(hmeta.x * k * k, hmeta.yzw) / weight;
    frames = min(hmeta.z + 1.0, GI_HISTORY);
    // History the light has left counts for as few frames as it lies far
    // from what the texels round it gather now: at dusk the exposure rises
    // faster than an average of GI_HISTORY frames forgets the day.
    var sum = vec2<f32>(0.0);
    var count = 0.0;
    for (var j = -2; j <= 2; j++) {
      for (var i = -2; i <= 2; i++) {
        let t = clamp(q + vec2<i32>(i, j), vec2<i32>(0), vec2<i32>(size) - 1);
        if (abs(textureLoad(tex_depth, gi_pixel(t), 0).r - d) > 0.1 * d) { continue; }
        let y = gi_y(textureLoad(raw, t, 0).gba);
        sum += vec2<f32>(y, y * y);
        count += 1.0;
      }
    }
    let mean = sum.x / count;
    let deviation = sqrt(max(sum.y / count - mean * mean, 0.0));
    let far = abs(gi_y(hist.gba) - mean) / (3.0 * deviation + 0.1 * abs(mean) + 1e-6);
    frames = max(frames / max(far, 1.0), 1.0);
  }
  let a = 1.0 / frames;
  let y = gi_y(now.gba);
  let color = mix(hist, now, a);
  let moments = mix(hmeta.xy, vec2<f32>(y * y, now.r * now.r), a);
  textureStore(out_history, q, color);
  textureStore(out_meta, q, vec4<f32>(moments, frames, d));
}

// B3-spline taps, by distance from the centre.
fn gi_kernel(i: i32) -> f32 {
  return select(select(1.0 / 16.0, 0.25, abs(i) == 1), 0.375, i == 0);
}

// The variance of luminance (x) and occlusion (y) at `t` on the first
// iteration, from the temporal pass's moments (in_var).
fn gi_moment_var(t: vec2<i32>) -> vec2<f32> {
  let c = textureLoad(in_color, t, 0);
  let m = textureLoad(in_var, t, 0);
  let y = gi_y(c.gba);
  return max(m.xy - vec2<f32>(y * y, c.r * c.r), vec2<f32>(0.0));
}

@compute @workgroup_size(8, 8)
fn cs_gi_atrous(@builtin(global_invocation_id) id: vec3<u32>) {
  let size = vec2<i32>(textureDimensions(in_color));
  if (any(vec2<i32>(id.xy) >= size)) { return; }
  let q = vec2<i32>(id.xy);
  let g0 = gi_load_guide(q);
  let c0 = textureLoad(in_color, q, 0);
  if (is_sky_depth(g0.x) || fxp.cam.w > 0.5) {
    textureStore(out_color, q, c0);
    textureStore(out_var, q, vec4<f32>(0.0));
    return;
  }
  let first = gstep.first == 1u;
  // The centre's variance: its moments' once enough frames are in them,
  // else (and on later iterations, from what they carried) the 3 x 3
  // neighbourhood's, which steadies the weights as SVGF's prefilter does.
  var var0 = vec2<f32>(0.0);
  if (first && textureLoad(in_var, q, 0).z >= GI_MOMENTS_AFTER) {
    var0 = gi_moment_var(q);
  } else if (first) {
    var sum = vec2<f32>(0.0);
    var sum2 = vec2<f32>(0.0);
    var count = 0.0;
    for (var j = -1; j <= 1; j++) {
      for (var i = -1; i <= 1; i++) {
        let t = clamp(q + vec2<i32>(i, j), vec2<i32>(0), size - 1);
        let gt = gi_load_guide(t);
        if (is_sky_depth(gt.x) || dot(gt.yzw, g0.yzw) < 0.8) { continue; }
        let c = textureLoad(in_color, t, 0);
        let v = vec2<f32>(gi_y(c.gba), c.r);
        sum += v;
        sum2 += v * v;
        count += 1.0;
      }
    }
    let mean = sum / max(count, 1.0);
    var0 = max(sum2 / max(count, 1.0) - mean * mean, vec2<f32>(0.0));
  } else {
    var sum = vec2<f32>(0.0);
    var weight = 0.0;
    for (var j = -1; j <= 1; j++) {
      for (var i = -1; i <= 1; i++) {
        let t = clamp(q + vec2<i32>(i, j), vec2<i32>(0), size - 1);
        let w = select(0.5, 1.0, i == 0) * select(0.5, 1.0, j == 0);
        sum += textureLoad(in_var, t, 0).xy * w;
        weight += w;
      }
    }
    var0 = sum / weight;
  }
  let ortho = fxp.cam.y > 0.5;
  let n0 = g0.yzw;
  // How far a texel's point lies along the centre's normal, the projection's
  // inverse written out: linear in its place on the screen (`along` at the
  // centre, `per` a texel), times its depth under a perspective camera.
  let unproject = 1.0 / vec2<f32>(fxp.proj[0][0], fxp.proj[1][1]);
  let centre = select(vec2<f32>(fxp.proj[2][0], fxp.proj[2][1]), -vec2<f32>(fxp.proj[3][0], fxp.proj[3][1]), ortho);
  let uv0 = gi_uv(q * gi_divisor());
  let along = dot(n0.xy, (vec2<f32>(uv0.x * 2.0 - 1.0, 1.0 - uv0.y * 2.0) + centre) * unproject);
  let per = n0.xy * unproject * vec2<f32>(2.0, -2.0) * fxp.screen.zw * f32(gi_divisor());
  let plane0 = along * select(g0.x, 1.0, ortho) - n0.z * g0.x;
  let foot = gi_footprint(g0.x);
  let y0 = rgb_to_ycocg(c0.gba);
  let luma_scale = GI_SIGMA_LUMA * sqrt(var0.x) + 0.05 * abs(y0.x) + 1e-6;
  let ao_scale = GI_SIGMA_AO * sqrt(var0.y) + 0.02;
  // The centre with its own weights of 1.
  let h0 = gi_kernel(0) * gi_kernel(0);
  var sum_y = y0.x * h0;
  var w_y = h0;
  var var_y = var0.x * h0 * h0;
  var sum_c = y0.yz * h0;
  var w_c = h0;
  var sum_a = c0.r * h0;
  var w_a = h0;
  var var_a = var0.y * h0 * h0;
  for (var j = -2; j <= 2; j++) {
    for (var i = -2; i <= 2; i++) {
      if (i == 0 && j == 0) { continue; }
      let o = vec2<i32>(i, j) * gstep.step;
      let t = q + o;
      if (any(t < vec2<i32>(0)) || any(t >= size)) { continue; }
      let gt = gi_load_guide(t);
      if (is_sky_depth(gt.x)) { continue; }
      // On the centre's surface: within the footprint of the taps between
      // them from its plane, and turned its way.
      let off = (along + dot(per, vec2<f32>(o))) * select(gt.x, 1.0, ortho) - n0.z * gt.x - plane0;
      let plane = abs(off) / (foot * max(length(vec2<f32>(o)), 1.0) + 0.002 * g0.x);
      let wn = pow(max(dot(n0, gt.yzw), 0.0), GI_NORMAL_POWER);
      let geo = gi_kernel(i) * gi_kernel(j) * exp(-plane) * wn;
      if (geo < 1e-5) { continue; }
      let c = textureLoad(in_color, t, 0);
      var vt = vec2<f32>(0.0);
      if (first) {
        vt = select(var0, gi_moment_var(t), textureLoad(in_var, t, 0).z >= GI_MOMENTS_AFTER);
      } else {
        vt = textureLoad(in_var, t, 0).xy;
      }
      let yt = rgb_to_ycocg(c.gba);
      let wy = geo * exp(-abs(yt.x - y0.x) / luma_scale);
      let wa = geo * exp(-abs(c.r - c0.r) / ao_scale);
      sum_y += yt.x * wy;
      w_y += wy;
      var_y += vt.x * wy * wy;
      sum_c += yt.yz * geo;
      w_c += geo;
      sum_a += c.r * wa;
      w_a += wa;
      var_a += vt.y * wa * wa;
    }
  }
  let ycocg = vec3<f32>(sum_y / w_y, sum_c / w_c);
  let light = ycocg_to_rgb(ycocg);
  let ao = select(sum_a / w_a, min(sum_a / w_a, 1.0), gstep.last == 1u);
  textureStore(out_color, q, vec4<f32>(ao, light));
  textureStore(out_var, q, vec4<f32>(var_y / (w_y * w_y), var_a / (w_a * w_a), 0.0, 0.0));
}
