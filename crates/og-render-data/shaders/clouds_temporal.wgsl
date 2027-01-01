// The main camera's clouds at half or a quarter of the frame's size
// (RenderQuality::cloud_texel; render/pass_clouds.rs,
// clouds/temporal.rs): the march into the cloud target, one texel of each
// two by two a frame, the history reprojected round it by each layer's own
// wind and clamped to the march's neighbourhood, and the target drawn over
// opaque pixels. In the sky's module.

// The main camera's clouds, marched at half or a quarter of the frame's size each way (the cloud pass,
// pass_clouds.rs, RenderQuality::cloud_texel: a march is
// the sky's whole cost and a cloud has no edge a pixel wide) and drawn from there over the sky and opaque scene.
// A mirror marches its own the same way (pass_reflection.rs), every texel each frame. The live sky's faces, the probes
// and the views march at their own pixels (fs_sky_look).
@group(2) @binding(0) var clouds_low: texture_2d<f32>;
// The frame's view depth for the march and bilateral over-opaque compositing (front-depth, depth-mips or lindepth).
@group(2) @binding(1) var clouds_depth: texture_2d<f32>;
@group(2) @binding(8) var clouds_nearest: sampler;

// Maximum linear view depth across every pixel of the frame that reads the cloud
// target's texel at `pos` (`texel` in NDC). Returns FAR_DEPTH immediately when
// any pixel in the footprint is open sky.
fn clouds_scene_depth(pos: vec2<f32>, texel: vec2<f32>) -> f32 {
  let size = vec2<f32>(textureDimensions(clouds_depth));
  let scale = size * abs(texel) * 0.5;
  let lo = vec2<i32>(floor((pos - 1.0) * scale - 0.5));
  let hi = vec2<i32>(ceil((pos + 1.0) * scale - 0.5));
  let levels = i32(textureNumLevels(clouds_depth));
  if (levels > 1) {
    let mip = clamp(i32(ceil(log2(max(max(scale.x, scale.y), 1.0)))), 0, levels - 1);
    let mlast = vec2<i32>(textureDimensions(clouds_depth, mip)) - 1;
    let mlo = clamp(max(lo, vec2<i32>(0)) >> vec2<u32>(u32(mip)), vec2<i32>(0), mlast);
    let mhi = clamp(max(hi - 1, vec2<i32>(0)) >> vec2<u32>(u32(mip)), vec2<i32>(0), mlast);
    var max_z = 0.0;
    for (var y = mlo.y; y <= mhi.y; y++) {
      for (var x = mlo.x; x <= mhi.x; x++) {
        let z = textureLoad(clouds_depth, vec2<i32>(x, y), mip).r;
        if (is_sky_depth(z)) { return z; }
        max_z = max(max_z, z);
      }
    }
    return max_z;
  }
  let last = vec2<i32>(size) - 1;
  let center = textureLoad(clouds_depth, clamp(vec2<i32>(pos * scale), vec2<i32>(0), last), 0).r;
  if (is_sky_depth(center)) { return center; }
  // Four pixels a read: a covered texel reads its whole footprint, 16 pixels
  // each way at a texel of four.
  var max_z = center;
  for (var y = lo.y; y < hi.y; y += 2) {
    for (var x = lo.x; x < hi.x; x += 2) {
      let z = textureGather(0, clouds_depth, clouds_nearest, (vec2<f32>(vec2<i32>(x, y)) + 1.0) / size);
      let far = max(max(z.x, z.y), max(z.z, z.w));
      if (is_sky_depth(far)) { return far; }
      max_z = max(max_z, far);
    }
  }
  return max_z;
}

// Whether a ray along unit `d` meets the ground from under the cloud base: it sees no clouds (clouds_march).
fn cloud_grounded(d: vec3<f32>, ndc: vec2<f32>) -> bool {
  let viewer = cloud_viewer() + cloud_ortho_offset(ndc).y;
  return viewer <= cloud_low_base() && cloud_earth(viewer, d, cloud_radius()) > 0.0;
}

// Whether it meets a ground lit as the cover lets it be: the physical sky's own (sky.wgsl sky_ground_light).
fn cloud_lands(d: vec3<f32>, ndc: vec2<f32>) -> bool {
  return frame.sky_sun_dir.w > 0.5 && cloud_grounded(d, ndc);
}

// The cloud history's step (clouds.rs `CloudsTemporal::prepare`): the march and the resolve of a frame that reprojects.
struct CloudsTemporal {
  // The previous march's view-projection, including its raster jitter.
  prev_view_proj: mat4x4<f32>,
  // xy: the cloud target's size (0 in a mirror's march, which never has a history), zw: which texel of each two by
  // two the march takes this frame.
  size: vec4<f32>,
  // x: 1 when the march takes one texel of each two by two (into the quarter target), 0 every texel; y: the
  // march's dither's turn this frame (0 without a history, which would not average them); z: how many frames in a
  // row have reprojected the history before this one; w: minimum correction
  // for a moving light or a flash.
  mode: vec4<f32>,
  // Each layer's (low, middle, high) frame-space displacement to the previous frame (`origin_delta - wind_delta`);
  // w: 1 when valid.
  shift: array<vec4<f32>, 3>,
};
@group(2) @binding(2) var<uniform> clouds_temporal: CloudsTemporal;
// The resolve's reads: this frame's march at a quarter of the cloud target's texels, the history, and their depths.
@group(2) @binding(3) var clouds_quarter: texture_2d<f32>;
@group(2) @binding(4) var clouds_history: texture_2d<f32>;
@group(2) @binding(5) var clouds_quarter_depth: texture_2d<f32>;
@group(2) @binding(6) var clouds_history_depth: texture_2d<f32>;
// Half-resolution resolved cloud depth `(cloud_at, marched_limit)` for bilateral over-opaque compositing.
@group(2) @binding(7) var clouds_low_depth: texture_2d<f32>;

// The low-resolution cloud march's and temporal resolve's output: both
// targets at once where the device draws into more than one, else each in
// a draw of its own (`clouds_part`).
struct CloudsOut {
  @location(0) color: vec4<f32>,
  // x: transmittance-weighted cloud ray distance (m; 0 when clear)
  // y: scene truncation distance (m; -1 foreground-skipped, >= 1e8 untruncated)
  // (zw 0: the target is two or four channels, clouds.rs `cloud_depth_format`)
  @location(1) depth: vec4<f32>,
};

// The cloud target's texel along `ndc`, at `pos` of the target, truncated at `max_dist` metres.
fn clouds_low_texel(ndc: vec2<f32>, pos: vec2<f32>, texel: vec2<f32>, temporal_dither: bool, max_dist: f32) -> CloudsOut {
  var d = pixel_ray(ndc);
  // The horizon is an edge in the clouds (a ray that meets the ground sees none, one just over it the farthest)
  // and the sky's draw reads this target between its texels: a texel under the horizon beside one over it marches
  // that one's ray, so a pixel over the horizon reads only clouds over it.
  if (cloud_grounded(d, ndc)) {
    for (var k = 0u; k < 9u; k++) {
      let near = pixel_ray(ndc + (vec2<f32>(f32(k % 3u), f32(k / 3u)) - 1.0) * texel);
      if (near.y > d.y) { d = near; }
    }
  }
  // A cut has no history to integrate the dither. Use the centred, finer
  // march instead. A mirror has none either, but it is seen through the
  // water's ripples, and the finer march is several times the cost.
  let dithered = temporal_dither || clouds_temporal.size.x < 0.5;
  let res = clouds_over(d, select(vec2<f32>(-1.0), pos, dithered), ndc, temporal_dither, max_dist);
  // Kept exposed, as the HDR target is (frame.wgsl `exposed`): a night's clouds, a thousandth of a noon's, held raw
  // in a half float kept a few steps of it, and the resolve's history blended and clamped them into blocks.
  return CloudsOut(
    vec4<f32>(exposed(max(res.layer.rgb, vec3<f32>(0.0))), res.layer.a),
    vec4<f32>(res.depth, res.limit, 0.0, 0.0),
  );
}

// Where a fragment of the march falls in the cloud target: its texel's NDC, its position and a texel in NDC.
// Marching one texel of each two by two (`clouds_temporal.mode.x`), a fragment of the quarter target is the texel
// of its two by two the frame takes; otherwise it is its own.
struct MarchAt {
  ndc: vec2<f32>,
  pos: vec2<f32>,
  texel: vec2<f32>,
};

fn clouds_march_at(in: SkyOut) -> MarchAt {
  let texel = vec2<f32>(dpdx(in.ndc.x), dpdy(in.ndc.y));
  if (clouds_temporal.mode.x < 0.5) { return MarchAt(in.ndc, in.pos.xy, texel); }
  let size = clouds_temporal.size.xy;
  let at = min(floor(in.pos.xy) * 2.0 + clouds_temporal.size.zw, size - 1.0) + 0.5;
  let ndc = vec2<f32>(at.x / size.x * 2.0 - 1.0, 1.0 - at.y / size.y * 2.0);
  return MarchAt(ndc, in.pos.xy + clouds_temporal.mode.y, vec2<f32>(2.0, -2.0) / size);
}

@fragment
fn fs_clouds_low(in: SkyOut) -> CloudsOut {
  return clouds_low_draw(in);
}

fn clouds_low_draw(in: SkyOut) -> CloudsOut {
  // A derivative: before any branch.
  let m = clouds_march_at(in);
  return clouds_low_texel(m.ndc, m.pos, m.texel, clouds_temporal.mode.x > 0.5, 1e9);
}

// In a frame with a prepass: skip texels whose opaque foreground stands closer
// than the cloud shell entry; otherwise march clouds truncated cleanly at the
// farthest scene surface in the texel footprint so clouds occlude terrain/ocean
// below them and wrap around mountains/aircraft piercing the layer.
@fragment
fn fs_clouds_low_depth(in: SkyOut) -> CloudsOut {
  return clouds_low_depth_draw(in);
}

fn clouds_low_depth_draw(in: SkyOut) -> CloudsOut {
  let m = clouds_march_at(in);
  let temporal = clouds_temporal.mode.x > 0.5;
  let block = select(1.0, 2.0, temporal);
  let max_z = clouds_scene_depth(in.pos.xy, m.texel * block);
  var max_dist = 1e9;
  if (!is_sky_depth(max_z)) {
    let dir = pixel_ray(m.ndc);
    let ortho = cloud_ortho_offset(m.ndc);
    let cos_v = max(dot(dir, frame.view_forward.xyz), 1e-3);
    let scene_t = max_z / cos_v;
    let shell = cloud_shell_bounds(cloud_viewer() + ortho.y, dir, cloud_radius());
    if (scene_t <= shell.x) {
      let skipped = select(vec4<f32>(0.0, 0.0, 0.0, 1.0), vec4<f32>(-1.0, 0.0, 0.0, 1.0), temporal);
      return CloudsOut(skipped, vec4<f32>(0.0, -1.0, 0.0, 0.0));
    }
    max_dist = scene_t;
  }
  return clouds_low_texel(m.ndc, m.pos, m.texel, temporal, max_dist);
}

// Temporal upsampling resolve (Schneider 2015) using true marched cloud ray depth
// for parallax-accurate reprojection across all altitudes, scene-truncation
// disocclusion rejection, valid-masked 2x2 bilinear reconstruction, and
// variance-tightened history clamping.
@fragment
fn fs_clouds_resolve(in: SkyOut) -> CloudsOut {
  return clouds_resolve_draw(in);
}

fn clouds_resolve_draw(in: SkyOut) -> CloudsOut {
  let at = vec2<i32>(in.pos.xy);
  let quarter = vec2<i32>(textureDimensions(clouds_quarter)) - 1;
  let q = min(at / 2, quarter);
  let fresh = textureLoad(clouds_quarter, q, 0);
  let fresh_d = textureLoad(clouds_quarter_depth, q, 0).rg;
  if (fresh.r < 0.0) {
    return CloudsOut(vec4<f32>(0.0, 0.0, 0.0, 1.0), vec4<f32>(0.0, -1.0, 0.0, 0.0));
  }

  // 3x3 valid-neighbour min/max, variance moments, and nearest valid cloud depth.
  var lo = fresh;
  var hi = fresh;
  var light_lo = vec3<f32>(1e9);
  var light_hi = vec3<f32>(0.0);
  var m1 = vec4<f32>(0.0);
  var m2 = vec4<f32>(0.0);
  var count = 0.0;
  var d_lo = select(1e9, fresh_d.x, fresh_d.x > 0.0);
  var d_hi = fresh_d.x;
  var near_cloud_d = fresh_d.x;
  for (var k = 0; k < 9; k++) {
    let idx = clamp(q + vec2<i32>(k % 3 - 1, k / 3 - 1), vec2<i32>(0), quarter);
    let n = textureLoad(clouds_quarter, idx, 0);
    if (n.r >= 0.0) {
      lo = min(lo, n);
      hi = max(hi, n);
      // A clear neighbour admits black in premultiplied RGB, even for
      // opaque history. Bound the cloud's own light too, or its outline
      // holds the previous night's light through sunrise.
      if (n.a < 0.99) {
        let light = n.rgb / (1.0 - n.a);
        light_lo = min(light_lo, light);
        light_hi = max(light_hi, light);
      }
      m1 += n;
      m2 += n * n;
      count += 1.0;
      let nd = textureLoad(clouds_quarter_depth, idx, 0).r;
      if (nd > 0.0) {
        d_lo = min(d_lo, nd);
        d_hi = max(d_hi, nd);
        if (near_cloud_d <= 0.0 || nd < near_cloud_d) { near_cloud_d = nd; }
      }
    }
  }
  if (d_lo > d_hi) { d_lo = 0.0; }
  let mean = m1 / max(count, 1.0);
  let sigma = sqrt(max(m2 / max(count, 1.0) - mean * mean, vec4<f32>(0.0)));
  let clamp_lo = max(lo, mean - 1.5 * sigma);
  let clamp_hi = min(hi, mean + 1.5 * sigma);

  // Valid-masked 2x2 bilinear spatial reconstruction for disoccluded/panning texels.
  let q_pos = (in.pos.xy - 0.5 - clouds_temporal.size.zw) * 0.5;
  let q0 = vec2<i32>(floor(q_pos));
  let f = clamp(q_pos - vec2<f32>(q0), vec2<f32>(0.0), vec2<f32>(1.0));
  var spatial = vec4<f32>(0.0);
  var spatial_d = 0.0;
  var sw = 0.0;
  var sdw = 0.0;
  for (var dy = 0; dy <= 1; dy++) {
    for (var dx = 0; dx <= 1; dx++) {
      let idx = clamp(q0 + vec2<i32>(dx, dy), vec2<i32>(0), quarter);
      let s = textureLoad(clouds_quarter, idx, 0);
      if (s.r >= 0.0) {
        let w = select(1.0 - f.x, f.x, dx == 1) * select(1.0 - f.y, f.y, dy == 1);
        spatial += s * w;
        sw += w;
        let sd = textureLoad(clouds_quarter_depth, idx, 0).r;
        if (sd > 0.0) {
          spatial_d += sd * w;
          sdw += w;
        }
      }
    }
  }
  let fallback = select(fresh, spatial / max(sw, 1e-4), sw > 1e-4);
  let fallback_d = select(fresh_d.x, spatial_d / max(sdw, 1e-4), sdw > 1e-4);

  // Reproject using the actual marched cloud depth (falling back to the shell
  // mid-altitude sphere only on clear pixels with no nearby cloud depth).
  let dir = pixel_ray(in.ndc);
  var cloud_dist = select(near_cloud_d, fresh_d.x, fresh_d.x > 0.0);
  let ortho = cloud_ortho_offset(in.ndc);
  let viewer = cloud_viewer() + ortho.y;
  if (cloud_dist <= 0.0 && cloud_layer_active()) {
    let base = cloud_low_base();
    let mid_h = base + 0.35 * (cloud_active_top() - base);
    let hit = cloud_sphere_h(viewer, dir, mid_h, cloud_radius());
    cloud_dist = select(hit.y, hit.x, viewer > mid_h && hit.x > 0.0);
  }
  var prev = clouds_temporal.prev_view_proj * vec4<f32>(dir, 0.0);
  let shift = clouds_temporal.shift[cloud_layer_of(viewer, dir, cloud_dist)];
  if (shift.w > 0.5 && cloud_dist > 0.0 && cloud_dist < 1e8) {
    let p_prev = frame.view_pos.xyz + ortho + dir * cloud_dist + shift.xyz;
    prev = clouds_temporal.prev_view_proj * vec4<f32>(p_prev, 1.0);
  }
  let uv = vec2<f32>(0.5, -0.5) * prev.xy / max(prev.w, 1e-6) + 0.5;
  var out = fallback;
  var out_d = fallback_d;
  if (prev.w > 0.0 && all(uv >= vec2<f32>(0.0)) && all(uv <= vec2<f32>(1.0))) {
    let h_size = vec2<i32>(textureDimensions(clouds_history_depth));
    let h_px = clamp(vec2<i32>(uv * vec2<f32>(h_size)), vec2<i32>(0), h_size - 1);
    let hist_d = textureLoad(clouds_history_depth, h_px, 0).rg;
    // Reject history when scene truncation depth jumped (moving wing/mountain edge).
    let both_sky = hist_d.y >= 1e8 && fresh_d.y >= 1e8;
    let both_trunc = hist_d.y > 0.0 && hist_d.y < 1e8 && fresh_d.y > 0.0 && fresh_d.y < 1e8
      && abs(hist_d.y - fresh_d.y) <= max(fresh_d.y, 80.0) * 0.25;
    if (both_sky || both_trunc) {
      // The first frame to reproject reads a history of one march at every
      // texel, as noisy as each new march: it reads it through a tent of
      // its neighbours (a ninth of the variance), which later marches
      // sharpen. (Read as it is, that one march's grain was a third of
      // every texel eight frames on, a game's first picture.)
      var history = clouds_history_at(uv);
      if (clouds_temporal.mode.z < 0.5) { history = clouds_history_tent(uv); }
      // The history holds the frame before's exposure; the march this frame's.
      history = vec4<f32>(exposed(unexposed_before(history.rgb)), history.a);
      var seen = clamp(history, clamp_lo, clamp_hi);
      if (light_lo.x <= light_hi.x) {
        let opacity = 1.0 - seen.a;
        seen = vec4<f32>(clamp(seen.rgb, light_lo * opacity, light_hi * opacity), seen.a);
      }
      let seen_d = clamp(hist_d.x, d_lo, d_hi);
      let marched = all((at & vec2<i32>(1)) == vec2<i32>(clouds_temporal.size.zw));
      let marches = 1.0 + floor(clouds_temporal.mode.z / 4.0);
      let w = max(1.0 / (marches + 1.0), CLOUDS_FRESH);
      // The bounds come from a single jittered quarter march. At a thin
      // edge it can miss the cloud entirely. Give its correction the same
      // weight as a new sample, not four hard clips between samples. Keep
      // the hard clip where a surface can uncover a different ray segment.
      if (both_sky) { seen = mix(history, seen, max(w, clouds_temporal.mode.w)); }
      // While the history holds few marches, the new one is taken with its
      // neighbours' mean, less as the history grows: one dithered march is
      // noisy, and taken alone over a young history its grain stood on
      // every cloud for the first second.
      let settled = mix(fresh, mean, min(1.2 / marches, 0.9));
      out = select(seen, mix(seen, settled, w), marched);
      out_d = select(seen_d, mix(seen_d, fresh_d.x, w), marched);
    }
  }
  return CloudsOut(out, vec4<f32>(out_d, fresh_d.y, 0.0, 0.0));
}

// Which layer (0 low, 1 middle, 2 high) the cloud `t` metres along unit `d` from altitude `viewer` is of: the
// one whose heights it stands in, halfway between one layer's tops and the next's base.
fn cloud_layer_of(viewer: f32, d: vec3<f32>, t: f32) -> u32 {
  let radius = cloud_radius();
  let h = cloud_height_at(viewer, d, t, vec3<f32>(0.0, radius + viewer, 0.0) + d * t, radius);
  var layer = 0u;
  if (cloud_layer_on(0u) && cloud_layer_on(1u) && h > 0.5 * (cloud_row(0u, 3u).x + cloud_row(1u, 0u).z)) { layer = 1u; }
  if (!cloud_layer_on(0u) && cloud_layer_on(1u)) { layer = 1u; }
  if (cloud_layer_on(2u)) {
    var top = frame.clouds[CLOUD_HIGH].z;
    if (cloud_layer_active()) {
      top = cloud_row(select(0u, 1u, cloud_layer_on(1u)), 3u).x;
    }
    if (h > 0.5 * (top + frame.clouds[CLOUD_HIGH].z) || !cloud_layer_active()) { layer = 2u; }
  }
  return layer;
}

// The share of a texel's new march in its history (fs_clouds_resolve).
const CLOUDS_FRESH: f32 = 0.125;

// Which of the cloud pass's two targets a pipeline of a device that draws
// into one target at a time writes (clouds.rs `CloudsDraw`): 0 the colour,
// 1 the depth of what fs_clouds_low, fs_clouds_low_depth and
// fs_clouds_resolve write into both. Each part runs the whole draw; the
// device's compiler leaves out what the other part's output alone needs.
override CLOUDS_PART: u32 = 0u;

fn clouds_part(o: CloudsOut) -> vec4<f32> {
  if (CLOUDS_PART == 1u) { return o.depth; }
  return o.color;
}

@fragment
fn fs_clouds_low_part(in: SkyOut) -> @location(0) vec4<f32> {
  return clouds_part(clouds_low_draw(in));
}

@fragment
fn fs_clouds_low_depth_part(in: SkyOut) -> @location(0) vec4<f32> {
  return clouds_part(clouds_low_depth_draw(in));
}

@fragment
fn fs_clouds_resolve_part(in: SkyOut) -> @location(0) vec4<f32> {
  return clouds_part(clouds_resolve_draw(in));
}

// The cloud history at `uv` through a 5-tap Catmull-Rom of its texels (Jimenez, "Filmic SMAA", SIGGRAPH 2016, as
// taa.wgsl's history_catmull_rom): read every frame where the clouds move, a bilinear read blurs them a little more
// each time, and a texel marched one frame in four kept almost none of its detail.
fn clouds_history_at(uv: vec2<f32>) -> vec4<f32> {
  let size = vec2<f32>(textureDimensions(clouds_history));
  let p = uv * size;
  let t1 = floor(p - 0.5) + 0.5;
  let f = p - t1;
  let f2 = f * f;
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
  var c = textureSampleLevel(clouds_history, ibl_sampler, vec2<f32>(t12.x, t0.y), 0.0) * wt;
  c += textureSampleLevel(clouds_history, ibl_sampler, vec2<f32>(t0.x, t12.y), 0.0) * wl;
  c += textureSampleLevel(clouds_history, ibl_sampler, t12, 0.0) * wc;
  c += textureSampleLevel(clouds_history, ibl_sampler, vec2<f32>(t3.x, t12.y), 0.0) * wr;
  c += textureSampleLevel(clouds_history, ibl_sampler, vec2<f32>(t12.x, t3.y), 0.0) * wb;
  c /= wt + wl + wc + wr + wb;
  return vec4<f32>(max(c.rgb, vec3<f32>(0.0)), clamp(c.a, 0.0, 1.0));
}

// The cloud history at `uv` through a tent over its three by three texels
// (four reads between texels).
fn clouds_history_tent(uv: vec2<f32>) -> vec4<f32> {
  let t = 0.5 / vec2<f32>(textureDimensions(clouds_history));
  let c = 0.25 * (textureSampleLevel(clouds_history, ibl_sampler, uv + vec2<f32>(t.x, t.y), 0.0)
    + textureSampleLevel(clouds_history, ibl_sampler, uv + vec2<f32>(-t.x, t.y), 0.0)
    + textureSampleLevel(clouds_history, ibl_sampler, uv + vec2<f32>(t.x, -t.y), 0.0)
    + textureSampleLevel(clouds_history, ibl_sampler, uv - t, 0.0));
  return vec4<f32>(max(c.rgb, vec3<f32>(0.0)), clamp(c.a, 0.0, 1.0));
}

// The cloud layer the cloud pass left in `clouds_low` along view ray `dir`
// through the pixel at `ndc`, as radiance (the target holds it exposed). Under the horizon there are no clouds but
// the deck an overcast draws on over a map's lower half (clouds_over), which has no edge there.
fn clouds_low_layer(dir: vec3<f32>, ndc: vec2<f32>) -> vec4<f32> {
  if (cloud_lands(dir, ndc) || (cloud_grounded(dir, ndc) && cloud_deck(dir).a <= 0.0)) { return vec4<f32>(0.0, 0.0, 0.0, 1.0); }
  let uv = vec2<f32>(0.5 + 0.5 * ndc.x, 0.5 - 0.5 * ndc.y);
  let c = textureSampleLevel(clouds_low, ibl_sampler, uv, 0.0);
  return vec4<f32>(unexposed(c.rgb), c.a);
}

// Depth-aware bilateral upsample compositing the cloud target's layer
// OVER opaque and water pixels (`depth_compare: Less` at z = 0.0, premultiplied
// blend One + SrcAlpha). Foreground geometry closer than the cloud shell entry
// exits immediately with identity `(0, 0, 0, 1)` for razor-sharp silhouettes;
// terrain/ocean behind the cloud sea receives smooth bilinear coverage; mountains
// and aircraft piercing the layer separate cleanly by scene truncation depth.
// The cloud target holds its layer exposed, as the HDR target does.
@fragment
fn fs_clouds_over_opaque(in: SkyOut) -> @location(0) vec4<f32> {
  let identity = vec4<f32>(0.0, 0.0, 0.0, 1.0);
  if (frame.light_color.w > 0.5 || !clouds_on()) { return identity; }
  let full_size = vec2<i32>(textureDimensions(clouds_depth));
  let fp = clamp(vec2<i32>(in.pos.xy), vec2<i32>(0), full_size - 1);
  let z_full = textureLoad(clouds_depth, fp, 0).r;
  if (is_sky_depth(z_full)) { return identity; }

  let dir = pixel_ray(in.ndc);
  let ortho = cloud_ortho_offset(in.ndc);
  let cos_v = max(dot(dir, frame.view_forward.xyz), 1e-3);
  let t_full = z_full / cos_v;
  let shell = cloud_shell_bounds(cloud_viewer() + ortho.y, dir, cloud_radius());
  if (t_full <= shell.x || shell.y <= shell.x) { return identity; }

  let low_size = vec2<i32>(textureDimensions(clouds_low));
  let uv = vec2<f32>(0.5 + 0.5 * in.ndc.x, 0.5 - 0.5 * in.ndc.y);
  let low_pos = uv * vec2<f32>(low_size) - 0.5;
  let p0 = vec2<i32>(floor(low_pos));
  let f = clamp(low_pos - vec2<f32>(p0), vec2<f32>(0.0), vec2<f32>(1.0));
  let behind_all = t_full >= shell.y;

  var sum_c = vec4<f32>(0.0);
  var sum_at = 0.0;
  var sum_w = 0.0;
  var matched_trunc = false;
  for (var dy = 0; dy <= 1; dy++) {
    for (var dx = 0; dx <= 1; dx++) {
      let idx = clamp(p0 + vec2<i32>(dx, dy), vec2<i32>(0), low_size - 1);
      let c_n = textureLoad(clouds_low, idx, 0);
      let d_n = textureLoad(clouds_low_depth, idx, 0).rg;
      let wb = select(1.0 - f.x, f.x, dx == 1) * select(1.0 - f.y, f.y, dy == 1);
      var wd = 0.0;
      if (d_n.y < 0.0) {
        // Skipped foreground texel: valid empty weight only right at cloud entry.
        wd = select(0.02, 0.35, t_full < shell.x + 80.0);
      } else if (behind_all && d_n.y >= 1e8) {
        // Both pixel and texel lie behind the full cloud shell: seamless bilinear.
        wd = 1.0;
      } else if (d_n.y >= 1e8) {
        // Untruncated sky-straddling texel for a pixel inside the cloud layer.
        wd = 0.04;
      } else if (behind_all) {
        wd = 0.04;
      } else {
        let rel = abs(d_n.y - t_full) / max(t_full * 0.12, 30.0);
        wd = 1.0 / (1.0 + rel * rel * 4.0);
        if (rel < 0.6) { matched_trunc = true; }
      }
      let w = wb * wd;
      sum_c += c_n * w;
      sum_at += d_n.x * w;
      sum_w += w;
    }
  }
  if (sum_w <= 1e-6) { return identity; }
  var out_c = sum_c / sum_w;
  let out_at = sum_at / sum_w;
  // Thin-occluder guard: if a narrow ridge/mast inside the cloud had only
  // untruncated sky-straddling half-res neighbors, scale cloud optical depth
  // proportionally to the share of cloud actually in front of `t_full`.
  if (!behind_all && !matched_trunc && out_at > 0.0 && t_full < out_at) {
    let frac = clamp((t_full - shell.x) / max(out_at - shell.x, 1.0), 0.0, 1.0);
    let new_t = pow(clamp(out_c.a, 1e-4, 1.0), frac);
    let scale = (1.0 - new_t) / max(1.0 - out_c.a, 1e-4);
    out_c = vec4<f32>(out_c.rgb * scale, new_t);
  }
  return vec4<f32>(max(finite_half3(out_c.rgb), vec3<f32>(0.0)), clamp(finite_or(out_c.a, 1.0), 0.0, 1.0));
}
