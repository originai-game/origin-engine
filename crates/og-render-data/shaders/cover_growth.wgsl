// A sparse field over the exact sites of one job. One vec4 per root or
// dart, overwritten in place. A field texel needs all rules, so it has
// a further plane for every two, two Q16 (chance, edge) pairs each, in
// job order.
@group(0) @binding(1) var<storage, read_write> sites: array<vec4<u32>>;

fn cover_texel_extra(raster: u32, c: u32, r: u32) -> u32 {
  return 0u;
}

@compute @workgroup_size(64)
fn cover_growth(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) n: vec3<u32>) {
  let slot = id.x + id.y * n.x * 64u;
  if (slot >= arrayLength(&sites)) { return; }
  let request = sites[slot];
  if (request.w == COVER_NONE) { sites[slot] = vec4<u32>(0u); return; }
  cover_lod = request.w;
  let x = i32(request.x);
  let z = i32(request.y);
  let all_rules = request.z == COVER_NONE;
  let end = select(request.z, cover_job.counts.x, all_rules);
  var over = 0u;
  if (all_rules || (cover_job.rules[min(end, COVER_RULES - 1u)].rules.w & 12u) != 0u) { over = cover_standing(x, z); }
  var pair = vec2<u32>(0u);
  // A single site needs only its canopy predecessors. For the clipmap
  // accumulate that canopy once instead of replaying it for each rule.
  let stride = n.x * n.y * 64u;
  for (var k = 0u; k <= end; k++) {
    let finish = all_rules && k == end;
    let j = min(k, COVER_RULES - 1u);
    let share = cover_job.rules[j].place.y;
    if (!all_rules && k < end && (share == 0u || (cover_job.rules[end].rules.w & 12u) == 0u)) { continue; }
    var g = vec2<u32>(0u);
    // The terrain's height raster is fixed. Keep hole and layer reads
    // out of the height and slope taps when the driver inlines them.
    if (!finish) { g = cover_grows(j, x, z, COVER_RASTER_HEIGHT); }
    // As in chance(), preserve the unsuited edge when density rounds
    // the chance to zero. Such a site cannot contribute to the canopy.
    let flags = select(0u, cover_job.rules[j].rules.w, g.x != 0u);
    var s = COVER_ONE;
    if (finish || (flags & 8u) != 0u) {
      let m = cover_moisture(x, z, over, COVER_RASTER_HEIGHT);
      if (finish) { sites[slot] = vec4<u32>(m, 0u, 0u, 0u); break; }
      s = cover_band(i32(m), cover_job.rules[j].moisture);
    }
    if ((flags & 4u) != 0u) { s = cover_qmul(s, cover_band(i32(over), cover_job.rules[j].shade)); }
    let ch = vec2<u32>(cover_qmul(g.x, s), cover_qmul(g.y, s));
    if (k == end) { sites[slot] = vec4<u32>(request.xy, ch); break; }
    if (all_rules) {
      if ((k & 1u) == 0u) { pair = ch; }
      if ((k & 1u) != 0u || k + 1u == end) { sites[slot + (1u + k / 2u) * stride] = vec4<u32>(pair, ch); }
    }
    over += cover_qmul(cover_qmul(ch.x, share), COVER_ONE - over);
  }
}
