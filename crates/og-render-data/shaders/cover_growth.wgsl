// A sparse field over the exact sites of one job. One vec4 per root or
// dart, overwritten in place. A field texel needs all rules, so it has
// a further plane for every two, two Q16 (chance, edge) pairs each, in
// job order.
@group(0) @binding(1) var<storage, read_write> sites: array<vec4<u32>>;

fn cover_texel_extra(raster: u32, c: u32, r: u32) -> u32 {
  return 0u;
}

// A field group owns eight neighbouring texels. The eight workers at a
// texel share the ground, then test their species independently. Only the
// canopy fold below depends on job order. Single-root jobs use one lane.
struct FieldRoot {
  steep: i32,
  depth: i32,
  road: u32,
  blocked: bool,
  weights: array<u32, 16>,
};
var<workgroup> roots: array<FieldRoot, 8>;
var<workgroup> chances: array<array<vec2u, COVER_RULES>, 8>;

fn field_presence(cell: u32, layers: u32) -> u32 {
  if (layers == 0u) { return COVER_ONE; }
  var mine = 0u;
  var other = 0u;
  var sum = 0u;
  for (var i = 0u; i < cover_job.counts.y; i++) {
    let w = roots[cell].weights[i];
    sum += w;
    if (((layers >> i) & 1u) != 0u) { mine += w; } else { other = max(other, w); }
  }
  return cover_lead(layers, mine, other, sum);
}

@compute @workgroup_size(64)
fn cover_growth(@builtin(global_invocation_id) id: vec3<u32>, @builtin(num_workgroups) n: vec3<u32>) {
  let cell = id.x % 8u;
  let worker = (id.x % 64u) / 8u;
  let field = n.z == 8u;
  let slot = select(id.x, id.x / 64u * 64u + id.z * 8u + cell, field) + id.y * n.x * 64u;
  if (field) {
    let r = sites[slot];
    cover_lod = r.w;
    let x = i32(r.x);
    let z = i32(r.y);
    if (worker == 0u && r.w != COVER_NONE) {
      let y = cover_sample(COVER_RASTER_HEIGHT, x, z);
      let steep = cover_steepness(cover_gradient(COVER_RASTER_HEIGHT, x, z));
      let hole = cover_job.ground.y;
      roots[cell].blocked = (hole != COVER_NONE && cover_nearest(hole, x, z) != 0u) || cover_cleared(x, y, z);
      roots[cell].depth = cover_depth(x, y, z);
      roots[cell].steep = steep;
      roots[cell].road = cover_laid(cover_job.damp.w, cover_job.road, x, z);
      for (var i = 0u; i < cover_job.counts.y; i++) {
        roots[cell].weights[i] = cover_weight(i, x, z, steep, y);
      }
    }
    storageBarrier();
    workgroupBarrier();
    if (r.w != COVER_NONE && !roots[cell].blocked) {
      for (var k = worker; k < cover_job.counts.x; k += 8u) {
        // A warped edge can only reduce the unwarped habitat. A zero
        // lead rules out every expensive triangle tap for this root.
        let lead = field_presence(cell, cover_job.rules[k].rules.z);
        if (lead == 0u) { continue; }
        chances[cell][k] = cover_at_root(k, x, z, COVER_RASTER_HEIGHT, roots[cell].depth, roots[cell].steep, roots[cell].road, lead);
      }
    }
    workgroupBarrier();
    if (worker != 0u) { return; }
  }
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
    if (!finish) {
      if (field) { g = chances[cell][j]; }
      else { g = cover_grows(j, x, z, COVER_RASTER_HEIGHT); }
    }
    // As in chance(), preserve the unsuited edge when density rounds
    // the chance to zero. Such a site cannot contribute to the canopy.
    let flags = select(0u, cover_job.rules[j].rules.w, g.x != 0u);
    var s = COVER_ONE;
    if (finish || (flags & 8u) != 0u) {
      var m = 0u;
      if (field) { m = cover_damp(x, z, over, roots[cell].steep, roots[cell].depth); }
      else { m = cover_moisture(x, z, over, COVER_RASTER_HEIGHT); }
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
