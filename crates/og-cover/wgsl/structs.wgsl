// og-cover gpu.rs: the job a placement uploads (JobGpu and its parts).

struct CoverRaster {
  first: vec2<i32>,
  size: vec2<u32>,
  inv: vec2<u32>,
  bias: vec2<i32>,
  shift: u32,
  format: u32,
  step: vec2<u32>,
};

struct CoverRule {
  ident: vec4<u32>,    // kind, tags, the cells' seed, rounds
  radius: vec4<u32>,   // radius[0], radius[1], radius raster, cell
  rules: vec4<u32>,    // footprint, density raster, presence layer, flags (1 cluster, 2 water)
  edge: vec4<u32>,     // prepared seed, edge width, wander inv, wander shift
  cluster: vec4<u32>,  // threshold, band, inv, shift
  masks: vec4<u32>,    // raster, threshold, raster, threshold
  grid: vec4<i32>,     // first cell x, z, cells along x, z
  place: vec4<u32>,    // first cell in the cell buffer, above water (i32 bits)
  shape: vec4<f32>,    // scale range, align, tilt
  look: vec4<u32>,     // skew (i32 bits), grade raster, jitter, sink (f32 bits)
};

struct CoverLayer {
  control: vec4<u32>,
  slope: vec4<i32>,
  altitude: vec4<i32>,
};

struct CoverBox {
  centre: vec4<i32>,
  turn: vec4<i32>,
  half: vec4<i32>,
};

struct CoverJob {
  counts: vec4<u32>,   // rules, layers, clearings, waters
  area: vec4<i32>,     // the candidates' area, half-open (units)
  own: vec4<i32>,      // the owned area; its lo is cover_shape's origin
  ground: vec4<u32>,   // height raster, hole raster
  rules: array<CoverRule, 8>,
  layers: array<CoverLayer, 16>,
  rasters: array<CoverRaster, 32>,
  clearings: array<CoverBox, 16>,
  waters: array<CoverBox, 16>,
};
