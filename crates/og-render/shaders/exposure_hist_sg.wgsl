// A whole window has no percentile boundaries: sum all its bins in
// parallel. Don't infer subgroup membership from local_invocation_index.
const TILE_Y = 16u;
var<workgroup> partials: array<vec2<f32>, 256>;

@compute @workgroup_size(256)
fn cs_average_sg(@builtin(local_invocation_index) li: u32, @builtin(subgroup_invocation_id) lane: u32,
    @builtin(subgroup_size) width: u32) {
  if (!meter_window_whole(params.window.xy)) { average_window(li); return; }
  if (li < TELEM_OFFSET) { atomicStore(&histogram[li], 0u); }
  let w = f32(atomicExchange(&histogram[TELEM_OFFSET + li], 0u));
  let sum = subgroupAdd(w * vec2<f32>(meter_light(li), 1.0));
  partials[li] = select(vec2<f32>(0.0), sum, lane == 0u);
  workgroupBarrier();
  var partial = vec2<f32>(0.0);
  for (var i = lane; i < 256u; i += width) { partial += partials[i]; }
  let result = subgroupAdd(partial);
  if (li == 0u) { textureStore(metered_out, vec2<i32>(0), meter_result(result)); }
}
