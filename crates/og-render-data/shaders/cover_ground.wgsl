// The placement kernel's host on a terrain (cover/ground.rs): texel
// (c, r) of the whole field's raster `raster`, read from the finest
// resident tile at or above pyramid level `cover_lod` (0: the field's own
// samples; a coarser level answers the prefiltered texel that covers it).
// A terrain with a halo has its rasters `terrain.ring.y` texels wider on
// every side, those read from the ring after the tiles' slots
// (terrain_tiles/ring.rs), so that a decision near an edge reads the
// ground its neighbour's reads. Needs terrain.wgsl's group; the reader
// defines `cover_texel_extra(raster, c, r)` for its own rasters.

// The pyramid level the kernel reads at (the cover field sets it per level).
var<private> cover_lod: u32 = 0u;

const COVER_RASTER_HEIGHT: u32 = 0u;
const COVER_RASTER_HOLE: u32 = 1u;

fn cover_ground_layers() -> u32 {
  return min(u32(terrain.origin.w), 16u);
}

// The place of halo point `p` (from the halo's corner) of an `n` grid with
// `terrain.ring.y` around it among the points that lie past the grid, or
// COVER_NONE for one of the grid's own.
fn ring_at(p: vec2<u32>, n: vec2<u32>) -> u32 {
  let h = terrain.ring.y;
  let w = n.x + 2u * h;
  if (p.y < h) { return p.y * w + p.x; }
  let ends = 2u * h;
  if (p.y >= h + n.y) { return h * w + n.y * ends + (p.y - h - n.y) * w + p.x; }
  let row = h * w + (p.y - h) * ends;
  if (p.x < h) { return row + p.x; }
  if (p.x >= h + n.x) { return row + p.x - n.x; }
  return COVER_NONE;
}

// Byte `k` of the ring's cell `at`: its control channels, then its hole.
fn ring_byte(at: u32, k: u32) -> u32 {
  let h = terrain.ring.y;
  let n = vec2<u32>(terrain.extent.zw);
  let heights_in = (n.x + 2u * h) * (n.y + 2u * h) - n.x * n.y;
  let i = at * (terrain.ring.z + select(0u, 1u, terrain.params.z > 0.5)) + k;
  return (u32(heights[terrain.ring.x + heights_in + i / 3u]) >> (8u * (i % 3u))) & 255u;
}

// A control channel: layer `layer`'s byte at level-0 control texel `g`.
fn cover_ground_control(layer: u32, g: vec2<u32>) -> u32 {
  let per = u32(terrain.tiles.y);
  if (per == 0u) { return 255u; }
  let top = u32(terrain.tiles.z) - 1u;
  let pages = u32(terrain.tiles.w);
  var lvl = min(cover_lod, top);
  loop {
    let at = g >> vec2<u32>(lvl);
    let tiles = vec2<u32>(terrain.pyramid[lvl].yz);
    let tile = min(at / per, tiles - 1u);
    let r = tile_ref(lvl, (vec2<f32>(tile) + 0.5) * terrain.tiles.x);
    if (r.slot >= 0.0 || lvl >= top) {
      if (r.slot < 0.0) { return 0u; }
      let local = min(at - tile * per, vec2<u32>(per - 1u)) + 1u;
      let v = textureLoad(control_map, vec2<i32>(local), i32(r.slot) * i32(pages) + i32(layer / 4u), 0);
      return u32(round(v[layer % 4u] * 255.0));
    }
    lvl += 1u;
  }
  return 0u;
}

// The drawn ground's height at field coordinates `s`, on the triangles its
// samples span where they are resident, or on what is laid over it. A copy keeps its place while tiles
// fade in, so it takes no part of a parent's.
fn cover_ground_height(s: vec2<f32>) -> f32 {
  let o = resident_from(cover_lod, s);
  if (o.r.slot < 0.0) { return 0.0; }
  if (o.lvl > 0u) { return laid_height(s, slot_height(o.r, o.u)); }
  return laid_height(s, slot_height_zigzag(o.r, o.u));
}

// How far field coordinates `s` lie in a hollow, 0 (a crest) to 1, by the
// land 16 m about: the damp a drawn meadow's hue follows (noise.wgsl
// sward_hue), the blades' and the far ground's alike.
fn cover_hollow(s: vec2<f32>) -> f32 {
  let reach = vec2<f32>(16.0) / terrain_cell();
  let round = cover_ground_height(s + vec2<f32>(reach.x, 0.0)) + cover_ground_height(s - vec2<f32>(reach.x, 0.0))
    + cover_ground_height(s + vec2<f32>(0.0, reach.y)) + cover_ground_height(s - vec2<f32>(0.0, reach.y));
  return smoothstep(-2.5, 2.5, 0.25 * round - cover_ground_height(s));
}

fn cover_texel(raster: u32, c: u32, r: u32) -> u32 {
  let layers = cover_ground_layers();
  // The texel's place on the field, past its halo's.
  let h = terrain.ring.y;
  let p = vec2<u32>(c, r);
  if (raster == COVER_RASTER_HEIGHT) {
    var y = 0.0;
    var ring = COVER_NONE;
    if (h > 0u) { ring = ring_at(p, vec2<u32>(terrain.extent.zw)); }
    if (ring != COVER_NONE) {
      y = heights[terrain.ring.x + ring];
    } else {
      let o = resident_from(cover_lod, vec2<f32>(p - h));
      if (o.r.slot < 0.0) { return 0u; }
      y = slot_height(o.r, o.u);
      // What is laid over it is the ground that is steep or level there.
      if (terrain.ring.w != 0u) { y = max(y, laid_sample(p - h).x); }
    }
    return bitcast<u32>(i32(floor(y * 1024.0)));
  }
  if (raster < 2u + layers) {
    // A map without the halo's texels ends at the field's edges.
    let hole = raster == COVER_RASTER_HOLE;
    if (h > 0u && (hole || terrain.ring.z > 0u)) {
      let ring = ring_at(p, vec2<u32>(terrain.extent.zw) - 1u);
      if (ring != COVER_NONE) {
        let k = select(raster - 2u, terrain.ring.z, hole);
        if (!hole && k >= terrain.ring.z) { return 255u; }
        return ring_byte(ring, k);
      }
    }
    if (hole) {
      let s = vec2<f32>(p - h) + 0.5;
      let cut = terrain_hole_from(resident_from(cover_lod, s));
      return select(0u, 255u, cut && !laid_over_cut(laid_at(s)));
    }
    return cover_ground_control(raster - 2u, p - select(0u, h, terrain.ring.z > 0u));
  }
  return cover_texel_extra(raster - 2u - layers, c, r);
}

// How far from its clump's middle a field's blades stand where the clump
// grows with chance `edge` (1: over all of its cell), in half clump sizes:
// `own` is the clump's, where it stands alone.
fn grass_tuft(edge: f32, own: f32) -> f32 {
  let closing = max(edge - 0.4, 0.0) / 0.6;
  return own + 5.0 * closing * closing * closing;
}

// The share of a clump's blades that stand, `radial` half clump sizes from
// its middle, where it did not grow: its draw `draw` was past the chance
// `edge` for one there.
fn grass_strays(edge: f32, draw: f32, radial: f32) -> f32 {
  let near = clamp(1.0 - (draw - edge) / 0.3, 0.0, 1.0);
  return 0.16 * near * near * clamp(1.3 - radial, 0.0, 1.0) * min(4.0 * edge, 1.0);
}
