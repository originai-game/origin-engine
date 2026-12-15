@group(0) @binding(0) var<uniform> params: HistParams;
@group(0) @binding(1) var source: texture_2d<f32>;
// Layout (1,044 B = 261 x u32):
//   [0..5]: GpuTelemetryHeader { total_pixels, nan_count, inf_count, clipped_white, crushed_black }
//   [5..261]: 256-bin log2 luminance exposure histogram
@group(0) @binding(2) var<storage, read_write> histogram: array<atomic<u32>, 261>;
@group(0) @binding(3) var metered_out: texture_storage_2d<rgba16float, write>;

const TELEM_OFFSET: u32 = 5u;

var<workgroup> local_hdr: array<atomic<u32>, 5>;
var<workgroup> local_hist: array<atomic<u32>, 256>;

fn is_f32_nan(x: f32) -> bool {
  let b = bitcast<u32>(x);
  return (b & 0x7f800000u) == 0x7f800000u && (b & 0x007fffffu) != 0u;
}

fn is_f32_inf_or_huge(x: f32) -> bool {
  let b = bitcast<u32>(x) & 0x7fffffffu;
  // Exceeds f16::MAX (65504.0 = 0x477fe000) or +/-Inf (NaN already filtered).
  return b > 0x477fe000u;
}

fn telemetry_tonemap(rgb: vec3<f32>) -> vec3<f32> {
  let x = max(rgb, vec3<f32>(0.0));
  return clamp((x * (2.51 * x + 0.03)) / (x * (2.43 * x + 0.59) + 0.14), vec3<f32>(0.0), vec3<f32>(1.0));
}

@compute @workgroup_size(16, TILE_Y, 1)
fn cs_histogram(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32) {
  if (li < TELEM_OFFSET) { atomicStore(&local_hdr[li], 0u); }
  for (var i = li; i < 256u; i += 16u * TILE_Y) { atomicStore(&local_hist[i], 0u); }
  workgroupBarrier();
  let size = textureDimensions(source);
  for (var y = 0u; y < 2u; y++) {
    for (var x = 0u; x < 2u; x++) {
      let px = id.xy * 2u + vec2<u32>(x, y);
      if (all(px < size)) {
        let c = textureLoad(source, px, 0);
        atomicAdd(&local_hdr[0], 1u);
        if (is_f32_nan(c.x) || is_f32_nan(c.y) || is_f32_nan(c.z)) {
          atomicAdd(&local_hdr[1], 1u);
        } else if (is_f32_inf_or_huge(c.x) || is_f32_inf_or_huge(c.y) || is_f32_inf_or_huge(c.z)) {
          atomicAdd(&local_hdr[2], 1u);
        } else {
          let tm = telemetry_tonemap(c.rgb);
          if (max(tm.r, max(tm.g, tm.b)) >= 0.995) { atomicAdd(&local_hdr[3], 1u); }
          if (dot(tm, LUMA) <= 0.002) { atomicAdd(&local_hdr[4], 1u); }
        }
        let vote = meter_vote(c, px, size, HistParams(params.flags, params.window));
        if (vote.y != 0u) { atomicAdd(&local_hist[vote.x], vote.y); }
      }
    }
  }
  workgroupBarrier();
  if (li < TELEM_OFFSET) {
    let h = atomicLoad(&local_hdr[li]);
    if (h != 0u) { atomicAdd(&histogram[li], h); }
  }
  for (var i = li; i < 256u; i += 16u * TILE_Y) {
    let w = atomicLoad(&local_hist[i]);
    if (w != 0u) { atomicAdd(&histogram[TELEM_OFFSET + i], w); }
  }
}

// Empty the global bins in parallel. A percentile window then needs
// the counts in luminance order, the same reduction as the raster path.
var<workgroup> window_bins: array<f32, 256>;
fn meter_bin(i: u32) -> f32 { return window_bins[i]; }

fn average_window(li: u32) {
  if (li < TELEM_OFFSET) { atomicStore(&histogram[li], 0u); }
  for (var i = li; i < 256u; i += 16u * TILE_Y) {
    window_bins[i] = f32(atomicExchange(&histogram[TELEM_OFFSET + i], 0u));
  }
  workgroupBarrier();
  if (li != 0u) { return; }
  textureStore(metered_out, vec2<i32>(0), meter_reduce(params.window.xy));
}

@compute @workgroup_size(16 * TILE_Y)
fn cs_average(@builtin(local_invocation_index) li: u32) { average_window(li); }
