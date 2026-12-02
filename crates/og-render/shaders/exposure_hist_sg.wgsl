// Tier::Full subgroup + WG=256 luminance histogram auto-exposure
// (`post/exposure_hist.rs`, `Caps::SUBGROUP`): exposure_hist.wgsl's meter
// with a doubled histogram tile (32x32 pixels per 16x16 workgroup = 2x
// fewer global atomics, 1 thread per bin) and `cs_average`'s 256-iteration
// serial loops as parallel 256-wide subgroup reductions where the window is
// whole. Prepended by `enable subgroups;`, `common.wgsl` and
// exposure_meter.wgsl.

struct HistParams {
  flags: vec4<f32>,
  window: vec4<f32>,
};

@group(0) @binding(0) var<uniform> params: HistParams;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> histogram: array<atomic<u32>, 256>;
@group(0) @binding(3) var metered_out: texture_storage_2d<rgba16float, write>;

const INV_LOG_RANGE: f32 = 1.0 / LOG_RANGE;

var<workgroup> local_hist: array<atomic<u32>, 256>;
var<workgroup> sg_u32: array<u32, 64>;
var<workgroup> sg_f32: array<f32, 64>;
// The bins, for a window that is not whole (taken in order by one thread).
var<workgroup> window_bins: array<u32, 256>;

fn accumulate_pixel(px: vec2<i32>, dims: vec2<i32>, untonemapped: bool) {
  if (px.x >= dims.x || px.y >= dims.y) { return; }
  let c = textureLoad(source, px, 0);
  // exposure_hist.wgsl's weight.
  let a = select(4.0, round(clamp(c.a, 0.0, 1.0) * 4.0), untonemapped);
  let uv = (vec2<f32>(px) + 0.5) / vec2<f32>(dims);
  let w = u32(round(a * 4.0 * meter_centre_weight(uv, params.window.z)));
  if (w == 0u) { return; }
  let lum = dot(max(c.rgb, vec3<f32>(0.0)), LUMA);
  let t = clamp((log2(max(lum, 1e-5)) - MIN_LOG_LUM) * INV_LOG_RANGE, 0.0, 1.0);
  let bin = min(u32(t * 255.0 + 0.5), 255u);
  atomicAdd(&local_hist[bin], w);
}

@compute @workgroup_size(16, 16, 1)
fn cs_histogram(
  @builtin(workgroup_id) wg: vec3<u32>,
  @builtin(local_invocation_id) lid: vec3<u32>,
  @builtin(local_invocation_index) li: u32,
) {
  atomicStore(&local_hist[li], 0u);
  workgroupBarrier();

  let dims = vec2<i32>(textureDimensions(source));
  let base = vec2<i32>(wg.xy * vec2<u32>(32u, 32u) + lid.xy * 2u);
  let untonemapped = params.flags.x > 0.5;
  accumulate_pixel(base, dims, untonemapped);
  accumulate_pixel(base + vec2<i32>(1, 0), dims, untonemapped);
  accumulate_pixel(base + vec2<i32>(0, 1), dims, untonemapped);
  accumulate_pixel(base + vec2<i32>(1, 1), dims, untonemapped);
  workgroupBarrier();

  let c = atomicLoad(&local_hist[li]);
  if (c > 0u) { atomicAdd(&histogram[li], c); }
}

// Single-workgroup reduction: the log2 of the weighted mean luminance over
// the window's share of each bin, as exposure_hist.wgsl's `cs_average`,
// written as (it, 1, 0, 1) for `metered_log` in fullscreen.wgsl; zeros
// `histogram` in place for the next frame. With the whole window each
// subgroup sums its bins' weights and weighted luminances, then the first
// sums the subgroups'; otherwise one thread takes the bins in order.
@compute @workgroup_size(256, 1, 1)
fn cs_average(
  @builtin(local_invocation_index) li: u32,
  @builtin(subgroup_size) sg_size: u32,
  @builtin(subgroup_invocation_id) sg_lane: u32,
) {
  let count = atomicExchange(&histogram[li], 0u);
  window_bins[li] = count;
  let sg_id = li / sg_size;
  let num_sgs = (256u + sg_size - 1u) / sg_size;

  let local_total = subgroupAdd(count);
  let local_weighted = subgroupAdd(f32(count) * exp2(MIN_LOG_LUM + (f32(li) / 255.0) * LOG_RANGE));
  if (sg_lane == 0u) {
    sg_u32[sg_id] = local_total;
    sg_f32[sg_id] = local_weighted;
  }
  workgroupBarrier();
  // Do not guard subgroup operations with local_invocation_index: Tint
  // correctly treats that condition as non-uniform within a subgroup.
  var total = 0u;
  var weighted = 0.0;
  for (var base = 0u; base < num_sgs; base += sg_size) {
    let idx = base + sg_lane;
    total += subgroupAdd(select(0u, sg_u32[idx], idx < num_sgs));
    weighted += subgroupAdd(select(0.0, sg_f32[idx], idx < num_sgs));
  }
  if (li == 0u) {
    var avg_log = select(MIN_LOG_LUM, log2(weighted / f32(max(total, 1u))), total > 0u);
    let window = params.window.xy;
    if (!meter_window_whole(window)) {
      var taken = 0.0;
      var weight = 0.0;
      var below = 0.0;
      for (var i = 0u; i < 256u; i++) {
        let w = f32(window_bins[i]);
        let share = meter_window_share(below, w, f32(total), window);
        taken += share * exp2(MIN_LOG_LUM + (f32(i) / 255.0) * LOG_RANGE);
        weight += share;
        below += w;
      }
      avg_log = select(MIN_LOG_LUM, log2(taken / max(weight, 1e-6)), weight > 0.0);
    }
    textureStore(metered_out, vec2<i32>(0, 0), vec4<f32>(avg_log, 1.0, 0.0, 1.0));
  }
}
