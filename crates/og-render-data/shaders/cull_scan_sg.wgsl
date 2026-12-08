// Subgroup-accelerated inclusive scan (`Tier::Full`, `Caps::SUBGROUP`, WG = 256):
// replaces 16 Blelloch barriers with 2 workgroup barriers using hardware
// `subgroupInclusiveAdd` / `subgroupExclusiveAdd` across any power-of-2
// subgroup size >= 4. The host prepends `enable subgroups;` and passes
// subgroup size and lane from the entry point builtins through the callers.
var<workgroup> scan_sg_totals: array<Sum, 64>;
var<workgroup> scan_sg_offsets: array<Sum, 64>;

fn sg_scan_shared(li: u32, sg_size: u32, sg_lane: u32) {
  let val = shared_sum[li];
  let local_inc = subgroupInclusiveAdd(val);
  let sg_id = li / sg_size;
  let num_sgs = (WG + sg_size - 1u) / sg_size;
  if (sg_lane == sg_size - 1u) {
    scan_sg_totals[sg_id] = local_inc;
  }
  workgroupBarrier();
  // local_invocation_index does not prove subgroup-uniform control flow.
  // Every subgroup scans the totals; only the first stores the offsets.
  // Keep the input separate so other subgroups cannot race those stores.
  var carry: Sum;
  for (var base = 0u; base < num_sgs; base += sg_size) {
    let idx = base + sg_lane;
    var x: Sum;
    if (idx < num_sgs) { x = scan_sg_totals[idx]; }
    let excl = subgroupExclusiveAdd(x);
    let tot = subgroupAdd(x);
    if (sg_id == 0u && idx < num_sgs) {
      scan_sg_offsets[idx] = carry + excl;
    }
    carry += tot;
  }
  workgroupBarrier();
  shared_sum[li] = local_inc + scan_sg_offsets[sg_id];
  workgroupBarrier();
}
