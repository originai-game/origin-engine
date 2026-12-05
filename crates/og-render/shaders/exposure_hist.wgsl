@group(0) @binding(0) var<uniform> params: HistParams;
@group(0) @binding(1) var source: texture_2d<f32>;
@group(0) @binding(2) var<storage, read_write> histogram: array<atomic<u32>, 256>;
@group(0) @binding(3) var metered_out: texture_storage_2d<rgba16float, write>;

var<workgroup> local_hist: array<atomic<u32>, 256>;

@compute @workgroup_size(16, TILE_Y, 1)
fn cs_histogram(@builtin(global_invocation_id) id: vec3<u32>, @builtin(local_invocation_index) li: u32) {
  for (var i = li; i < 256u; i += 16u * TILE_Y) { atomicStore(&local_hist[i], 0u); }
  workgroupBarrier();
  let size = textureDimensions(source);
  for (var y = 0u; y < 2u; y++) {
    for (var x = 0u; x < 2u; x++) {
      let px = id.xy * 2u + vec2<u32>(x, y);
      if (all(px < size)) {
        let vote = meter_vote(textureLoad(source, px, 0), px, size, params);
        if (vote.y != 0u) { atomicAdd(&local_hist[vote.x], vote.y); }
      }
    }
  }
  workgroupBarrier();
  for (var i = li; i < 256u; i += 16u * TILE_Y) {
    let w = atomicLoad(&local_hist[i]);
    if (w != 0u) { atomicAdd(&histogram[i], w); }
  }
}

// Empty the global bins in parallel. A percentile window then needs
// the counts in luminance order, the same reduction as the raster path.
var<workgroup> window_bins: array<f32, 256>;
fn average_window(li: u32) {
  for (var i = li; i < 256u; i += 16u * TILE_Y) {
    window_bins[i] = f32(atomicExchange(&histogram[i], 0u));
  }
  workgroupBarrier();
  if (li != 0u) { return; }
  var bins = window_bins;
  textureStore(metered_out, vec2<i32>(0), meter_reduce(&bins, params.window.xy));
}

@compute @workgroup_size(16 * TILE_Y)
fn cs_average(@builtin(local_invocation_index) li: u32) { average_window(li); }
