// The linked-list mode's exact resolve (oit_resolve.wgsl `oit_exact`):
// a pixel's nodes (oit_arena.wgsl's layout, read-only here as
// `oit_nodes`) in front of the opaque depth at the sample, sorted front
// to back by depth with a stable key for equal depths, composited in
// order. Adapted from Bevy's OIT resolve (MIT/Apache-2.0) and WebGPU
// Samples' A-buffer (BSD-3-Clause); notices in third_party/oit/. Both
// drop fragments once a global pool is full; here a pixel past its own
// nodes is resolved whole from the weighted sums instead.

// The most nodes a pixel sorts; oit.rs specializes this to the arena's budget.
const OIT_SORT_LIMIT: u32 = 32u;
const OIT_HEADER_WORDS: u32 = 4u;
const OIT_NODE_WORDS: u32 = 5u;

struct OitNode {
  depth: f32,
  color: vec4<f32>,
  key: vec2<u32>,
};

// Front to back. Equal depths go by the fragments' keys (oit.wgsl
// `oit_key`: the draw's transform, then the primitive, with the sample
// mask in key.y's high bits), never by the order they arrived in nor by
// their colours. Only one primitive drawn twice under one transform keeps
// equal keys, and the insertion sort keeps those as they came.
fn oit_before(a: OitNode, b: OitNode) -> bool {
  if (a.depth != b.depth) { return a.depth > b.depth; }
  if (a.key.x != b.key.x) { return a.key.x < b.key.x; }
  return a.key.y < b.key.y;
}

fn oit_exact(p: vec2<i32>, sample: u32) -> vec4<f32> {
  let width = oit_nodes[0];
  let height = oit_nodes[1];
  let budget = oit_nodes[2];
  let pixel = u32(p.y) * width + u32(p.x);
  let count = oit_nodes[OIT_HEADER_WORDS + pixel];
  let limit = min(budget, OIT_SORT_LIMIT);
  if (count >= limit + 4u) { return vec4<f32>(-1.0); }
  let stored = min(count, limit);
  // Fragment stores need not wait for the depth test, so a node may lie
  // behind the opaque scene: tested here against each sample's depth
  // (the pass's depth test is Greater), and kept only where it covered it.
  let opaque = oit_depth_at(p, sample);
  let base = OIT_HEADER_WORDS + width * height + pixel * budget * OIT_NODE_WORDS;
  var sorted: array<OitNode, OIT_SORT_LIMIT>;
  var used = 0u;
  for (var i = 0u; i < stored; i++) {
    let at = base + i * OIT_NODE_WORDS;
    let depth = bitcast<f32>(oit_nodes[at]);
    let key = vec2<u32>(oit_nodes[at + 3u], oit_nodes[at + 4u]);
    if (!(depth > opaque) || ((key.y >> 28u) & (1u << sample)) == 0u) { continue; }
    let rg = unpack_f16x2(oit_nodes[at + 1u]);
    let ba = unpack_f16x2(oit_nodes[at + 2u]);
    let node = OitNode(depth, vec4<f32>(rg, ba), key);
    var j = used;
    while (j > 0u) {
      if (!oit_before(node, sorted[j - 1u])) { break; }
      sorted[j] = sorted[j - 1u];
      j -= 1u;
    }
    sorted[j] = node;
    used += 1u;
  }
  // Premultiplied, front to back: what each adds is dimmed by what lies
  // before it, an effect's light (alpha 0) included.
  var result = vec4<f32>(0.0);
  for (var i = 0u; i < used; i++) {
    let c = sorted[i].color;
    result += c * (1.0 - result.a);
  }
  // Smoothly cross-fade overflow pixels (`limit < count < limit + 4`) into the
  // hybrid weighted tail to prevent abrupt color pops at the budget boundary.
  if (count > limit) {
    let weighted = oit_hybrid_color(oit_accum_at(p, sample), oit_reveal_at(p, sample), oit_front_at(p, sample), oit_emit_at(p, sample));
    let blend = clamp(f32(count - limit) * 0.25, 0.0, 1.0);
    return mix(result, weighted, blend);
  }
  return result;
}
