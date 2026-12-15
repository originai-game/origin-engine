// The meshlet path's foliage sway (meshlet.rs `MeshFoliage`), after
// foliage_sway.wgsl, foliage_season.wgsl and foliage_canopy.wgsl (the vegetation's
// deformation). Each pull (meshlet.wgsl, meshlet_depth.wgsl,
// meshlet_shadow.wgsl, meshlet_raster.wgsl) reads the vertex pool's
// foliage region itself and passes the rows here, so every pass moves a
// vertex by the same numbers.
//
// A foliage mesh's cluster rows carry its region in their first row's w
// (meshlet_gpu.rs `pool_foliage`: the region's first vec4 of the vertex
// pool plus one, 0 for none). The region is (canopy centre, top), (flags:
// 1 leaves, its season, its season shift, 0), (autumn colour, 0), (the
// second autumn colour, 0), (the crown's half-extents, its extinction),
// the leaf scales of levels 0 to 3 and of 4 to 7, then per vertex of the mesh (its own index) the branch pivot and
// stiffness, the leaf anchor and flutter. So the region's second row is
// at the cluster row's w itself.

// The draw uniform (meshlet_gpu.rs `DrawParams`): x of flags 1 colours
// each instance by its level; this frame's wind and the last drawn's;
// the leaves' year (foliage_season.wgsl `LeafYear`).
struct MeshletDraw {
  flags: vec4<u32>,
  wind: array<FoliageWind, 2>,
  leaf_year: LeafYear,
};

// The raster pass's RasterParams shares these fields with MeshletDraw.
fn meshlet_wind(slot: u32) -> FoliageWind {
  let w = &meshlet_draw.wind[slot];
  let f = &(*w).field;
  return FoliageWind((*w).dir_strength, (*w).gust_top, (*w).origin,
    WindField((*f).dir, (*f).travel, (*f).time, (*f).grid, (*f).grid_outer));
}

fn meshlet_year() -> LeafYear {
  return LeafYear(meshlet_draw.leaf_year.year, meshlet_draw.leaf_year.fall);
}

// meshlet.rs FOLIAGE_HEADER_ROWS.
const SWAY_HEADER_ROWS: u32 = 7u;

// The header row of the region `region` (the cluster row's w) that holds
// level `level`'s leaf scale (meshlet.rs `MeshFoliage::level_scales`).
fn meshlet_scale_row(region: u32, level: u32) -> u32 {
  return region - 1u + 5u + min(level, 7u) / 4u;
}

// Level `level`'s leaf scale from its header row (`meshlet_scale_row`):
// how much larger a thinned level of leaf cards draws each leaf.
fn meshlet_level_scale(row: vec4<f32>, level: u32) -> f32 {
  return row[min(level, 7u) % 4u];
}

// The first vec4 of vertex `index`'s two rows in the region `region`
// (the cluster row's w, which is the region plus one).
fn meshlet_sway_row(region: u32, index: u32) -> u32 {
  return region - 1u + SWAY_HEADER_ROWS + index * 2u;
}

// How far `wind` moves the vertex at `p` (the mesh's own space) of an
// instance at `model` swaying by `sway`, in the mesh's own space:
// the pull applies the pose before the shared vertex code runs.
// `header` is the region's first row (its w the model's top). The trunk
// leans by the wind field at the instance's root (`meshlet_wind_tex`, the
// including module's binding; wind_common.wgsl wind_lean), now or as last
// drawn (`previous`).
fn meshlet_sway(p: vec3<f32>, header: vec4<f32>, f0: vec4<f32>, f1: vec4<f32>,
                model: mat4x4<f32>, wind: FoliageWind, sway: f32, previous: bool) -> FoliagePose {
  if (sway <= 0.0) { return FOLIAGE_REST; }
  var w = wind;
  w.gust_top.y = header.w;
  let lean = wind_lean(meshlet_wind_tex, wind.field, model[3].xz, previous, true) * sway;
  return foliage_offset(p, f0, f1, model, w, lean);
}
