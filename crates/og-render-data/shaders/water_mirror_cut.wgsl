// The near plane over the tiles of a planar reflection no water reads (systems/water/mirror_tiles.rs), before anything
// is drawn into it: nothing there passes the depth test.

struct MirrorTiles {
  size: vec2<u32>,
  row: u32,
  pad: u32,
  marked: array<u32>,
};

@group(0) @binding(0) var<storage, read> tiles: MirrorTiles;

struct Cut {
  @builtin(position) pos: vec4f,
  @location(0) uv: vec2f,
};

@vertex
fn vs(@builtin(vertex_index) i: u32) -> Cut {
  let at = vec2f(f32(i & 1u), f32(i >> 1u)) * 4.0 - 1.0;
  return Cut(vec4f(at, 1.0, 1.0), vec2f(0.5 + 0.5 * at.x, 0.5 - 0.5 * at.y));
}

@fragment
fn fs(@builtin(position) at: vec4f) {
  let t = vec2<u32>(at.xy) / 8u;
  if (tiles.marked[t.y * tiles.row + t.x] != 0u) { discard; }
}

// The mirror's depth once its unread tiles and its ground are in it (0 where it is open): what the march of its clouds,
// whose target has a texel for several of the mirror's, skips by. At the eye where every pixel that reads a texel,
// itself or in a blend with the texels beside it, is covered. (A compatibility adapter loads no texture_depth_2d.)
@group(0) @binding(1) var mirror_depth: texture_2d<f32>;

@fragment
fn fs_clouds(in: Cut) -> @location(0) vec4f {
  let size = vec2f(textureDimensions(mirror_depth));
  let reach = 1.5 * abs(vec2f(dpdx(in.uv.x), dpdy(in.uv.y)));
  let lo = vec2<i32>(clamp((in.uv - reach) * size, vec2f(0.0), size - 1.0));
  let hi = vec2<i32>(clamp((in.uv + reach) * size, vec2f(0.0), size - 1.0));
  for (var y = lo.y; y <= hi.y; y++) {
    for (var x = lo.x; x <= hi.x; x++) {
      if (textureLoad(mirror_depth, vec2<i32>(x, y), 0).r <= 0.0) { discard; }
    }
  }
  return vec4f(0.0);
}
