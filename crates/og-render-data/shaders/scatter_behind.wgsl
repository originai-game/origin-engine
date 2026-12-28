// Second camera test, after the foreground wrote its cutouts. Binding 4
// now holds scatter_front's linear depths instead of the opaque Hi-Z.
fn behind_front(src: u32, card: bool) -> bool {
  let look = list[src + 3u];
  // Keep both sides of a transition together. Only a single-region copy
  // can be subtracted from the unique count independently here.
  if (look.z != 0.0 || look.w != select(2.0, 1.0, card)) { return false; }
  let a = list[src];
  let b = list[src + 1u];
  let d = list[src + 2u];
  let axes = mat3x3f(a.xyz, vec3f(a.w, b.xy), vec3f(b.zw, d.x));
  let at = d.yzw + item.offset.xyz;
  var size = 1.0;
  if (card || item.source.w == 1u) {
    size = scatter_size(length(at.xz - view.camera.xz), item.root.x, item.shape.z, at.xz - item.offset.xz);
    if (size < 0.001) { return false; }
  }
  let gram = transpose(axes) * axes;
  let sums = abs(gram[0]) + abs(gram[1]) + abs(gram[2]);
  let stretch = sqrt(max(sums.x, max(sums.y, sums.z))) * size;
  let centre = at + axes * select(item.rest[0].xyz, item.sphere.xyz, card) * size;
  var lean = length(look.xy);
  if (!card && item.source.w == 2u) { lean = list[src + 4u].w; }
  // Shell accepted by imp_owned, plus the rigid card corners' trunk sway.
  // Mesh levels use the part's full branch, leaf and trunk travel.
  let radius = item.sphere.w;
  let compliance = mix(1.0, 0.24, smoothstep(0.5, 5.0, item.root.y));
  let travel = 1.11 * compliance * (length(item.sphere.xyz) + 1.42 * radius);
  let r = stretch * select(length(item.rest[1].xyz) + item.rest[1].w * lean, 1.42 * radius + travel * lean, card) + 0.01;
  let clip = view.view_proj * vec4f(centre, 1.0);
  let near = clip.w - r;
  if (near <= 0.0) { return false; }
  let box = hiz_sphere(view.view_proj, centre, r, vec2f(view.sizes.xy));
  if (!box.ok || box.near >= 1.0) { return false; }
  let last = vec2f(view.sizes.xy - 1u);
  let lo = vec2u(clamp(floor(box.lo) - 1.0, vec2f(0.0), last)) / 4u;
  let hi = vec2u(clamp(floor(box.hi) + 1.0, vec2f(0.0), last)) / 4u;
  if (any(hi - lo > vec2u(48u))) { return false; }
  // Overlap the last blocks rather than testing outside the rectangle.
  // A full block always has a second pixel, even at a partial screen edge.
  let step = select(1u, 4u, all(hi - lo >= vec2u(3u)));
  let end = hi - (step - 1u);
  for (var y = lo.y; y <= hi.y; y += step) {
    for (var x = lo.x; x <= hi.x; x += step) {
      let tile = min(vec2u(x,y), end);
      if (hiz_front_far(tile, step == 4u) >= near) { return false; }
    }
  }
  return true;
}

var<workgroup> survivors: array<u32, CULL_LANES>;
// One group per chunk. Its last level and its cards are compacted in
// place. Stage every record before overwriting any earlier one.
@compute @workgroup_size(CULL_LANES)
fn behind(@builtin(local_invocation_index) lane: u32, @builtin(workgroup_id) chunk: vec3u) {
  item = items[chunk.x].item;
  let card_row = draw_word(0u, CULL_LEVELS);
  // Only copies all in the coarsest of several levels wait for the front
  // (scatter/draw.rs).
  let coarsest = item.bins.y - 1u;
  let band = cull_band(0u);
  let deferred = coarsest > 1u && band.x == coarsest && band.y == 1u;
  let tree = item.offset.w == 0.0 && item.sphere.w > 0.0 && item.rest[0].w > 0.0;
  for (var i = 0u; i < 2u; i++) {
    let card = i == 1u;
    let count_at = select(draw_word(0u, coarsest), card_row, card) + 1u;
    let n = draws[count_at];
    let active_list = tree && select(deferred, band.z != 0u, card) && n <= CULL_LANES;
    let stride = select(item.source.w, 1u, card) * 4u;
    let first = 4u * (item.item.x + (band.y - select(1u, 0u, card)) * item.bins.x * item.source.w);
    let src = first + lane * stride;
    var record: array<vec4f, 8>;
    var keep = false;
    if (active_list && lane < n && !behind_front(src, card)) {
      keep = true;
      for (var j = 0u; j < stride; j++) { record[j] = list[src+j]; }
    }
    survivors[lane] = u32(keep);
    storageBarrier();
    workgroupBarrier();
    if (lane == 0u && active_list && n > 0u) {
      var total = 0u;
      for (var j = 0u; j < n; j++) {
        let add = survivors[j];
        survivors[j] = total;
        total += add;
      }
      draws[count_at] = total;
      draws[card_row + 4u] -= (n-total) << 16u;
    }
    workgroupBarrier();
    if (keep && survivors[lane] != lane) {
      let dst = first + survivors[lane] * stride;
      for (var j = 0u; j < stride; j++) { list[dst+j] = record[j]; }
    }
    workgroupBarrier();
  }
}
