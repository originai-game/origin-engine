// The placement kernel's host on a terrain (cover/ground.rs): texel
// (c, r) of the whole field's raster `raster`, read from the finest
// resident tile at or above pyramid level `cover_lod` (0: the field's own
// samples; a coarser level answers the prefiltered texel that covers it).
// Needs terrain.wgsl's group; the reader defines
// `cover_texel_extra(raster, c, r)` for its own rasters.

// The pyramid level the kernel reads at (the cover field sets it per level).
var<private> cover_lod: u32 = 0u;

const COVER_RASTER_HEIGHT: u32 = 0u;
const COVER_RASTER_HOLE: u32 = 1u;

fn cover_ground_layers() -> u32 {
  return min(u32(terrain.origin.w), 16u);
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
// samples span where they are resident. A copy keeps its place while tiles
// fade in, so it takes no part of a parent's.
fn cover_ground_height(s: vec2<f32>) -> f32 {
  let o = resident_from(cover_lod, s);
  if (o.r.slot < 0.0) { return 0.0; }
  if (o.lvl > 0u) { return slot_height(o.r, o.u); }
  return slot_height_zigzag(o.r, o.u);
}

fn cover_texel(raster: u32, c: u32, r: u32) -> u32 {
  let layers = cover_ground_layers();
  if (raster == COVER_RASTER_HEIGHT) {
    let o = resident_from(cover_lod, vec2<f32>(f32(c), f32(r)));
    if (o.r.slot < 0.0) { return 0u; }
    return bitcast<u32>(i32(floor(slot_height(o.r, o.u) * 1024.0)));
  }
  if (raster == COVER_RASTER_HOLE) {
    return select(0u, 255u, terrain_hole_from(resident_from(cover_lod, vec2<f32>(f32(c), f32(r)) + 0.5)));
  }
  if (raster < 2u + layers) {
    return cover_ground_control(raster - 2u, vec2<u32>(c, r));
  }
  return cover_texel_extra(raster - 2u - layers, c, r);
}
