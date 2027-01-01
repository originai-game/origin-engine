// The linked-list mode's per-pixel fragment nodes (oit.rs `Arena`), in
// the participants' modules after oit.wgsl. Only their `*_oit_list`
// entry points read it, so the opaque and weighted pipelines keep the
// frame group without binding 14. The pixel-local storage follows Bevy's
// OIT (MIT/Apache-2.0) and WebGPU Samples' A-buffer (BSD-3-Clause), with
// the engine's bounded allocation; notices in third_party/oit/.
//
// One arena of words: a header (width, height, packed sample limit and
// pixel capacity, where the glass depths start (0: none), then the overflow
// count and the pass's part, OIT_GLASS or OIT_BEHIND), one fragment count
// per pixel, then each pixel's own nodes, five words each (20 bytes): window
// depth, packed RGBA16F premultiplied colour and alpha (2 words), and the
// fragment's key. With MSAA a compact key and mask share a word for
// four words per fragment, up to two fragments per layer. If either the
// storage or a sample's sort budget overflows, count the pixel once and
// resolve it whole from the weighted targets, never a subset of nodes.
@group(0) @binding(14) var<storage, read_write> oit_arena: array<atomic<u32>>;

const OIT_HEADER_WORDS: u32 = 6u;
const OIT_NODE_WORDS: u32 = 5u;
override OIT_MSAA: bool = false;

// What stands behind glass is composited before it: the transmissive
// surfaces refract a copy of the scene and write their depth, so a blended
// fragment behind one must be in the copy and one in front must not. The
// glass marks its nearest depth in each pixel (OIT_GLASS, by the `*_oit_mark`
// entries), the pass before the copy keeps what lies behind that depth
// (OIT_BEHIND), and the pass after the glass has the rest by the depth test.
const OIT_GLASS: u32 = 1u;
const OIT_BEHIND: u32 = 2u;
// The pass after the glass, in a frame that drew what is behind it: a puff
// is tested against the depth from its front, so its middle is told here.
const OIT_BEFORE: u32 = 3u;

// The word of a pixel's glass depth; only read in the glass's two parts.
fn oit_glass_word(position: vec4<f32>) -> u32 {
  let px = min(vec2<u32>(position.xy), vec2<u32>(atomicLoad(&oit_arena[0]), atomicLoad(&oit_arena[1])) - 1u);
  return atomicLoad(&oit_arena[3]) + px.y * atomicLoad(&oit_arena[0]) + px.x;
}

// Whether the pass's part takes a fragment.
fn oit_shown(position: vec4<f32>) -> bool {
  let part = atomicLoad(&oit_arena[5]);
  if (part != OIT_BEHIND && part != OIT_BEFORE) { return true; }
  let behind = bitcast<u32>(max(position.z, 0.0)) < atomicLoad(&oit_arena[oit_glass_word(position)]);
  return behind == (part == OIT_BEHIND);
}

// Before a fragment's light: whether the pass leaves it out, which an
// effect's fragment then ends at (its own discard) instead of being lit.
fn oit_leave_out(position: vec4<f32>) {
  oit_left_out = !oit_shown(position);
}

// Before a surface's fragment is shaded: whether the pass leaves out its whole
// quad, which the fragment's own discard then ends ahead of its light. With
// glass in view every blended surface is drawn twice, and in each of its
// pixels one of the two passes shows nothing of it. Not a lone pixel: a
// discard may stop the invocation, and a neighbour still shading takes its
// derivatives from it. Mixed quads are left out where they are stored.
fn oit_leave_quad_out(position: vec4<f32>) {
  let shown = select(0.0, 1.0, oit_shown(position));
  let along = dpdxFine(shown);
  oit_quad_out = shown + abs(along) + abs(dpdyFine(shown)) + abs(dpdyFine(along)) == 0.0;
}

// A shared triangle edge can contribute two disjoint masks for just
// one layer. Count the fragments (low seven bits, at most 64 nodes) and
// each sample's layers (four six-bit fields, budget <= 32) together.
// The high bit tags this packed count. On overflow revert to a plain
// fragment count so dense pixels cannot wrap the individual fields.
fn oit_msaa_slot(counter: u32, budget: u32, capacity: u32, mask: u32) -> u32 {
  let lanes = vec4<u32>(7u, 13u, 19u, 25u);
  let inc = (vec4<u32>(mask) >> vec4<u32>(0u, 1u, 2u, 3u)) & vec4<u32>(1u);
  let add = inc << lanes;
  var old = atomicLoad(&oit_arena[counter]);
  loop {
    if (old != 0u && old < 0x80000000u) {
      atomicAdd(&oit_arena[counter], 1u);
      break;
    }
    let slot = old & 127u;
    let next = old + 1u + add.x + add.y + add.z + add.w;
    let layers = (vec4<u32>(next) >> lanes) & vec4<u32>(63u);
    let overflow = slot >= capacity || any(layers > vec4<u32>(budget));
    let value = select(next | 0x80000000u, slot + 1u, overflow);
    let result = atomicCompareExchangeWeak(&oit_arena[counter], old, value);
    if (result.exchanged) {
      if (overflow) {
        atomicAdd(&oit_arena[4], 1u);
        break;
      }
      return slot;
    }
    old = result.old_value;
  }
  return capacity;
}

// A straight-coloured fragment into its pixel's nodes.
fn oit_store(position: vec4<f32>, color: vec4<f32>, mask: u32, key: vec2<u32>) {
  let alpha = clamp(color.a, 0.0, 1.0);
  oit_store_premultiplied(position, vec4<f32>(color.rgb * alpha, alpha), mask, key);
}

// An effect's fragment (`oit_weighted_fx`'s) into its pixel's nodes.
fn oit_store_fx(position: vec4<f32>, over: vec4<f32>, emit: vec3<f32>, mask: u32, key: vec2<u32>) {
  let alpha = clamp(over.a, 0.0, 1.0);
  oit_store_premultiplied(position, vec4<f32>(over.rgb * alpha + emit, alpha), mask, key);
}

// A premultiplied fragment `p` into its pixel's nodes.
fn oit_store_premultiplied(position: vec4<f32>, light: vec4<f32>, mask: u32, key: vec2<u32>) {
  oit_leave_out(position);
  if (oit_left_out) { return; }
  let alpha = clamp(light.a, 0.0, 1.0);
  // What the weighted targets add nothing for is no fragment here either.
  if (!(alpha > 0.0 || any(light.rgb > vec3<f32>(0.0))) || mask == 0u) { return; }
  let width = atomicLoad(&oit_arena[0]);
  let height = atomicLoad(&oit_arena[1]);
  let limits = atomicLoad(&oit_arena[2]);
  let budget = limits & 0xffffu;
  let capacity = limits >> 16u;
  let px = vec2<u32>(position.xy);
  if (px.x >= width || px.y >= height) { return; }
  let p = px.y * width + px.x;
  let base = OIT_HEADER_WORDS + width * height + p * capacity * select(OIT_NODE_WORDS, 4u, OIT_MSAA);
  var node: u32;
  if (OIT_MSAA) {
    let slot = oit_msaa_slot(OIT_HEADER_WORDS + p, budget, capacity, mask);
    if (slot >= capacity) { return; }
    node = base + slot * 4u;
    // Keep the most significant draw and primitive bits in sort order.
    let compact = ((key.x >> 8u) << 4u) | ((key.y >> 24u) & 15u);
    atomicStore(&oit_arena[node + 3u], compact | ((mask & 15u) << 28u));
  } else {
    let slot = atomicAdd(&oit_arena[OIT_HEADER_WORDS + p], 1u);
    if (slot >= budget) {
      if (slot == budget) { atomicAdd(&oit_arena[4], 1u); }
      return;
    }
    node = base + slot * OIT_NODE_WORDS;
    atomicStore(&oit_arena[node + 3u], key.x);
    atomicStore(&oit_arena[node + 4u], key.y & 0x0fffffffu);
  }
  // Half floats end at 65504; past it scaled whole, as the weighted targets.
  let rgb = oit_limit(light.rgb, FP16_MAX);
  atomicStore(&oit_arena[node], bitcast<u32>(position.z));
  atomicStore(&oit_arena[node + 1u], pack_f16x2(rgb.rg));
  atomicStore(&oit_arena[node + 2u], pack_f16x2(vec2<f32>(rgb.b, alpha)));
}

// Hybrid transparency (Maule, Comba, Torchelsen and Bastos, I3D 2013),
// with one exact layer: the weighted mode's front layer. Where the device
// writes storage from fragment shaders, the arena of the weighted mode is
// the header and one word a pixel (oit.rs `ArenaSize::front`). The front
// pass (`*_oit_mark`, no colour targets) leaves in each pixel's word the
// nearest depth of a fragment at least OIT_FRONT_ALPHA opaque, inverted so
// a cleared word (0) is none and atomicMax keeps the nearest: positive
// floats order as their bits, and the maximum does not depend on the
// order the fragments came in. The OIT pass (`*_oit_front`) sends the
// fragment at that depth to the front target and every other one to the
// weighted tail; the resolve composites the front over the tail, so the
// nearest surface (a billboard before glass) keeps its own colour rather
// than the weighted mean of everything in the pixel.

// The least alpha that makes a fragment the front layer: a faint haze in
// front (smoke) does not take the place of a surface behind it, and is
// composited in the tail at an error of at most its own alpha.
const OIT_FRONT_ALPHA: f32 = 0.125;
// How far (in units of the depth's last place) a fragment may lie behind
// the marked depth and still be the front: the two passes compute one
// fragment's depth in two pipelines. Fragments that close are coplanar
// and share the front, averaged (`oit_front_of` in both, order-free).
const OIT_FRONT_ULPS: u32 = 4u;

fn oit_front_word(position: vec4<f32>) -> u32 {
  let width = atomicLoad(&oit_arena[0]);
  let height = atomicLoad(&oit_arena[1]);
  let px = vec2<u32>(position.xy);
  if (px.x >= width || px.y >= height) { return 0xffffffffu; }
  return OIT_HEADER_WORDS + px.y * width + px.x;
}

fn oit_front_mark(position: vec4<f32>, alpha: f32) {
  if (atomicLoad(&oit_arena[5]) == OIT_GLASS) {
    atomicMax(&oit_arena[oit_glass_word(position)], bitcast<u32>(max(position.z, 0.0)));
    return;
  }
  if (!(clamp(alpha, 0.0, 1.0) >= OIT_FRONT_ALPHA) || !oit_shown(position)) { return; }
  let w = oit_front_word(position);
  if (w == 0xffffffffu) { return; }
  atomicMax(&oit_arena[w], bitcast<u32>(max(position.z, 0.0)));
}

// The pixel's marked front depth (inverted bits, 0 none).
fn oit_front_marked(position: vec4<f32>) -> u32 {
  let w = oit_front_word(position);
  if (w == 0xffffffffu) { return 0u; }
  return atomicLoad(&oit_arena[w]);
}

fn oit_front_of(position: vec4<f32>, alpha: f32) -> bool {
  if (!(clamp(alpha, 0.0, 1.0) >= OIT_FRONT_ALPHA)) { return false; }
  let marked = oit_front_marked(position);
  if (marked == 0u) { return false; }
  return bitcast<u32>(max(position.z, 0.0)) + OIT_FRONT_ULPS >= marked;
}

// A fragment of the weighted mode with the front layer.
fn oit_hybrid(color: vec4<f32>, position: vec4<f32>) -> OitOutput {
  if (!oit_shown(position)) { return oit_nothing(); }
  if (oit_front_of(position, color.a)) {
    return oit_front(color);
  }
  return oit_weighted(color, position.z);
}

// An effect's fragment (`oit_weighted_fx`'s) of the weighted mode with the
// front layer: the front itself exactly, its light with it; else its
// cover in the tail and its light in front of the front layer (added to
// the front target uncovered) or behind it (`emit`).
fn oit_hybrid_fx(over: vec4<f32>, emit: vec3<f32>, position: vec4<f32>) -> OitOutput {
  if (!oit_shown(position)) { return oit_nothing(); }
  if (oit_front_of(position, over.a)) {
    let alpha = clamp(over.a, 0.0, 1.0);
    return oit_front_premultiplied(vec4<f32>(over.rgb * alpha + emit, alpha));
  }
  var o = oit_weighted(over, position.z);
  let light = oit_limit(emit, OIT_MOST_LIGHT);
  let marked = oit_front_marked(position);
  if (marked != 0u && bitcast<u32>(max(position.z, 0.0)) > marked + OIT_FRONT_ULPS) {
    o.front = vec4<f32>(light, 0.0);
  } else {
    o.emit = vec4<f32>(light, 0.0);
  }
  return o;
}
