// Morph targets: the one way a shader adds a vertex's deltas at their weights
// (skin.rs `posed_position` is the CPU's). A module that includes it says
// where they lie: `palette_row(i)`, one vec4 of the palette, which holds the
// weights, and `morph_delta(i)`, one of the mesh's headers and deltas.

struct Morphed {
  position: vec3<f32>,
  normal: vec3<f32>,
};

// Undo skin.rs morph_address without rounding the low bits.
fn morph_index(address: f32) -> u32 {
  return bitcast<u32>(address) - bitcast<u32>(1.0f);
}

// Blendshape weight `t` of the weights from palette slot `slot` (16 a
// slot, column-major: skin.rs, the palette buffer's layout).
fn morph_weight(slot: u32, t: u32) -> f32 {
  return palette_row(slot * 4u + t / 4u)[t % 4u];
}

// Adds the deltas of 72 targets from `target_first`, whose entries start at
// `first`: only those that move the vertex (`has`, 24 to a word) and have a
// weight (`on`) are read. Returns where the next 72's entries start.
fn add_targets(m: ptr<function, Morphed>, has: vec3<u32>, on: vec3<u32>, target_first: u32, first: u32, slot: u32) -> u32 {
  var at = first;
  for (var i = 0u; i < 3u; i++) {
    var live = has[i] & on[i];
    while (live != 0u) {
      let bit = firstTrailingBit(live);
      live &= live - 1u;
      let entry = at + 2u * countOneBits(has[i] & ((1u << bit) - 1u));
      let w = morph_weight(slot, target_first + i * 24u + bit);
      (*m).position += morph_delta(entry).xyz * w;
      (*m).normal += morph_delta(entry + 1u).xyz * w;
    }
    at += 2u * countOneBits(has[i]);
  }
  return at;
}

// Adds vertex `vi`'s deltas: `first` is the mesh's first header, `targets`
// how many it has, `slot` the instance's first weight slot, which says which
// of them have a weight. Each vertex walks only the targets that move it now.
fn add_morphs(m: ptr<function, Morphed>, vi: u32, first: u32, targets: u32, slot: u32) {
  let wide = targets > 72u;
  let at = first + vi * select(1u, 2u, wide);
  let h = morph_delta(at);
  let on = palette_row(slot * 4u);
  let next = add_targets(m, vec3<u32>(h.yzw), vec3<u32>(on.xyz), 0u, morph_index(h.x), slot + 1u);
  if (wide) {
    let h2 = morph_delta(at + 1u);
    let on2 = palette_row(slot * 4u + 1u);
    _ = add_targets(m, vec3<u32>(h2.xyz), vec3<u32>(on2.xyz), 72u, next, slot + 1u);
  }
}
