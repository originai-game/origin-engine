// The near plane over the tiles of a planar reflection no water reads (systems/water/mirror_tiles.rs), before anything
// is drawn into it: nothing there passes the depth test.

struct MirrorTiles {
  size: vec2<u32>,
  row: u32,
  pad: u32,
  marked: array<u32>,
};

@group(0) @binding(0) var<storage, read> tiles: MirrorTiles;

@vertex
fn vs(@builtin(vertex_index) i: u32) -> @builtin(position) vec4f {
  return vec4f(f32(i & 1u) * 4.0 - 1.0, f32(i >> 1u) * 4.0 - 1.0, 1.0, 1.0);
}

@fragment
fn fs(@builtin(position) at: vec4f) {
  let t = vec2<u32>(at.xy) / 8u;
  if (tiles.marked[t.y * tiles.row + t.x] != 0u) { discard; }
}
