// og-cover gpu.rs: the job a placement uploads (JobGpu and its parts).
// COVER_RULES is its MAX_RULES.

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
  rules: vec4<u32>,    // footprint, density raster, presence layer, flags (1 cluster, 2 depths, 4 shade, 8 moisture, 16 road, 32 slope, 64 litter)
  edge: vec4<u32>,     // prepared seed, edge width, wander inv, wander shift
  cluster: vec4<u32>,  // threshold, band, inv, shift
  masks: vec4<u32>,    // raster, threshold, raster, threshold
  grid: vec4<i32>,     // first cell x, z, cells along x, z
  place: vec4<u32>,    // first cell in the cell buffer, canopy (Q16), edge scale, girth (f32 bits)
  depth: vec4<i32>,    // the band of the depths of water it grows in
  shade: vec4<i32>,    // the band of the canopy it grows under; of litter, x: its share's first carried word (NONE: none)
  moisture: vec4<i32>, // the band of the moisture it grows on
  road: vec4<i32>,     // the band of how near a road it grows
  slope: vec4<i32>,    // the band of the steepness it grows on
  shape: vec4<f32>,    // scale range, align, tilt
  look: vec4<u32>,     // skew (i32 bits), grade raster, jitter, sink (f32 bits)
};

struct CoverLayer {
  control: vec4<u32>,
  slope: vec4<i32>,
  altitude: vec4<i32>,
};

struct CoverJob {
  counts: vec4<u32>,   // rules, layers, the clearings' first carried word, the water levels' (NONE: none)
  area: vec4<i32>,     // the candidates' area, half-open (units)
  own: vec4<i32>,      // the owned area; its lo is cover_shape's origin
  ground: vec4<u32>,   // height raster, hole raster, the sea's level (i32 bits, COVER_DRY: none), the standing trees' first carried word (NONE: none)
  moisture: vec4<u32>, // the ground's moisture: open, slope, canopy, the patches' swing (Q16)
  damp: vec4<u32>,     // its patches' reciprocal (inv, shift), the wet bank's height, the roads' first carried word (NONE: none)
  water: CoverRaster,  // the water levels' raster
  standing: CoverRaster, // the standing trees' and their litter's
  road: CoverRaster,     // the roads'
  rules: array<CoverRule, COVER_RULES>,
  layers: array<CoverLayer, 16>,
  rasters: array<CoverRaster, 32>,
  data: array<u32>,    // the carried words (gpu.rs Job::data)
};
