// The linked-list mode's exact resolve (oit_resolve.wgsl `oit_exact`):
// a pixel's nodes (oit_arena.wgsl's layout, read-only here as
// `oit_nodes`) in front of the opaque depth at the sample, sorted front
// to back by depth with a stable key for equal depths, composited in
// order. Adapted from Bevy's OIT resolve (MIT/Apache-2.0) and WebGPU
// Samples' A-buffer (BSD-3-Clause); notices in third_party/oit/. Both
// drop fragments once a global pool is full; here a pixel past its own
// nodes is resolved whole from the weighted sums instead.

// The most nodes a pixel sorts; oit.rs specializes this via ShaderComposer.
//#const OIT_SORT_LIMIT
const OIT_HEADER_WORDS: u32 = 4u;
const OIT_NODE_WORDS: u32 = 5u;

struct OitNode {
  depth: f32,
  color: vec4<f32>,
  key: vec2<u32>,
};

// Front to back. Equal depths go by the fragments' keys (oit.wgsl
// `oit_key`: the draw's transform, then the primitive), never by mask.
// Resolve collisions of compact keys deterministically as well.
fn oit_before(a: OitNode, b: OitNode) -> bool {
  if (a.depth != b.depth) { return a.depth > b.depth; }
  if (a.key.x != b.key.x) { return a.key.x < b.key.x; }
  if (a.key.y != b.key.y) { return a.key.y < b.key.y; }
  if (a.color.a != b.color.a) { return a.color.a > b.color.a; }
  if (a.color.r != b.color.r) { return a.color.r < b.color.r; }
  if (a.color.g != b.color.g) { return a.color.g < b.color.g; }
  return a.color.b < b.color.b;
}

fn oit_exact(p: vec2<i32>, sample: u32) -> vec4<f32> {
  let width = oit_nodes[0];
  let height = oit_nodes[1];
  let budget = oit_nodes[2] & 0xffffu;
  let capacity = oit_nodes[2] >> 16u;
  let pixel = u32(p.y) * width + u32(p.x);
  var count = oit_nodes[OIT_HEADER_WORDS + pixel];
  // Only a tagged MSAA count can exceed the sort budget: it guarantees
  // the pixel fits and each sample has at most `budget` covered nodes.
  if (OIT_MSAA && count >= 0x80000000u) {
    count &= 127u;
  } else if (count > min(budget, OIT_SORT_LIMIT)) {
    return vec4<f32>(-1.0);
  }
  // Fragment stores need not wait for the depth test, so a node may lie
  // behind the opaque scene: tested here against each sample's depth
  // (the pass's depth test is Greater), and kept only where it covered it.
  let opaque = oit_depth_at(p, sample);
  let stride = select(OIT_NODE_WORDS, 4u, OIT_MSAA);
  let base = OIT_HEADER_WORDS + width * height + pixel * capacity * stride;
  var sorted: array<OitNode, OIT_SORT_LIMIT>;
  var used = 0u;
  for (var i = 0u; i < count; i++) {
    let at = base + i * stride;
    let depth = bitcast<f32>(oit_nodes[at]);
    if (!(depth > opaque)) { continue; }
    let first = oit_nodes[at + 3u];
    var key: vec2<u32>;
    if (OIT_MSAA) {
      if (((first >> 28u) & (1u << sample)) == 0u) { continue; }
      key = vec2<u32>(first & 0x0fffffffu, 0u);
    } else {
      key = vec2<u32>(first, oit_nodes[at + 4u]);
    }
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
  return result;
}
