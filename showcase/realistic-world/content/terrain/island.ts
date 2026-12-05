import { file, ref } from "@origingame/engine/author";

const tex = (name: string) => ref(`base/terrain/textures/${name}`);

// Skerra, a highland island 2048 m across: a macro level over the whole
// island (8 m a sample) carved by rivers into valleys that run down from a
// snow-capped massif to the sea, then 4 x 4 detail tiles of 2 m samples,
// cooked joined and streamed as one terrain. The materials stage paints
// the ground the vegetation reads: meadow on the gentle low ground, a wood
// floor where the forests stand, alpine turf and scree high up, rock on the
// steep, snow on the summits, sand and wet sand along the shore.
export default file.terrain({
  generate: {
    size: { x: 2048, y: 2048 }, columns: 257, rows: 257, seed: 23, sea: 0,
    noise: { minHeight: -40, maxHeight: 330, octaves: 7, frequency: 2.0, gain: 0.5, warp: 0.9, mask: { kind: "island", falloff: 0.75 } },
    stages: [
      { kind: "erosion", steps: 90, erosion: 0.0035, uplift: 0.05 },
      { kind: "thermal", talus: 30, iterations: 12 },
      { kind: "shore", width: 10 },
      { kind: "water", source: 200000, width: 3, maxWidth: 18, depth: 0.6, maxDepth: 2.5, bank: 6, minLength: 300, lakeArea: 2500, lakeDepth: 1.5, rock: 2 },
    ],
    detail: {
      tilesX: 4, tilesZ: 4, samples: 257,
      noise: { kind: "ridged", octaves: 8, wavelength: 320, gain: 0.52, amplitude: 14, warp: 28, fadeBottom: 20, fadeTop: 260, floor: 0.35 },
      stages: [
        { kind: "erosion", steps: 40, erosion: 0.004 },
        { kind: "thermal", talus: 38, iterations: 6 },
        { kind: "shore", width: 3 },
        { kind: "materials", moisture: { noise: 0.35, gain: 0.45, scale: 60 }, convexity: 24, breakup: { wavelength: 150, octaves: 5 }, rules: [
          // 0 meadow: the gentle low ground.
          { layer: 0, bands: [{ input: "height", min: 3, max: 230, fade: 3, breakup: 2 }, { input: "slope", max: 31, fade: 5, breakup: 4 }] },
          // 1 the wood's floor: the forests, in stands some hundreds of metres across.
          { layer: 1, weight: 1.1, bands: [{ input: "height", min: 8, max: 300, fade: 12, breakup: 10 }, { input: "slope", max: 37, fade: 5, breakup: 4 }, { input: "noise", min: 0.12, max: 1, fade: 0.12 }] },
          // 7 alpine turf above the trees.
          { layer: 7, bands: [{ input: "height", min: 190, max: 1000, fade: 20, breakup: 15 }, { input: "slope", max: 36, fade: 5, breakup: 4 }] },
          // 2 rock: the steep, and the convex crests.
          { layer: 2, bands: [{ input: "slope", min: 41, max: 90, fade: 5, breakup: 4 }] },
          { layer: 2, weight: 0.6, bands: [{ input: "convexity", min: 1.5, max: 100, fade: 1, breakup: 0.5 }, { input: "slope", min: 34, max: 90, fade: 4 }] },
          // 3 scree: the talus under the cliffs.
          { layer: 3, bands: [{ input: "talus", min: 0.2, max: 1000, fade: 0.3 }, { input: "slope", min: 18, max: 40, fade: 4 }] },
          // 6 snow on the summits, lower on the shaded side.
          { layer: 6, weight: 1.5, bands: [{ input: "height", min: 285, max: 2000, fade: 15, breakup: 14 }, { input: "slope", max: 48, fade: 6, breakup: 4 }] },
          // 4 sand along the shore; 5 wet sand and the sea's bed.
          { layer: 4, bands: [{ input: "height", min: 0.4, max: 3.5, fade: 0.8, breakup: 0.8 }, { input: "slope", max: 24, fade: 4 }] },
          { layer: 5, bands: [{ input: "height", min: -1000, max: 0.6, fade: 0.4, breakup: 0.3 }] },
          // 8 gravel and mud by the rivers and in wet hollows.
          { layer: 8, bands: [{ input: "water", max: 3, fade: 2, breakup: 1 }, { input: "slope", max: 32, fade: 4 }] },
          { layer: 8, weight: 0.5, bands: [{ input: "convexity", min: -100, max: -0.6, fade: 0.5 }, { input: "wetness", min: 9, max: 100, fade: 1 }, { input: "slope", max: 25, fade: 4 }] },
        ] },
      ],
      breakup: { kind: "ridged", octaves: 4, wavelength: 18, amplitude: 1.4, soil: 0.4, slopeMin: 14, slopeMax: 38, scour: 0.4 },
    },
  },
  heightBlend: 0.2,
  layers: [
    // 0 meadow.
    { albedo: tex("rocky_terrain_02_diff"), normal: tex("rocky_terrain_02_nor_gl"),
      color: [0.8, 0.86, 0.66], roughness: 0.95, tile: 6, antiTiling: 0.7, macroTint: 0.6, macroColor: [1.15, 1.05, 0.7], macroRelief: 0.5 },
    // 1 the wood's floor: needles and leaf litter.
    { albedo: tex("forest_leaves_04_diff"), normal: tex("forest_leaves_04_nor_gl"),
      color: [0.62, 0.55, 0.45], roughness: 0.95, tile: 4, antiTiling: 0.6, macroTint: 0.5, macroRelief: 0.4 },
    // 2 rock: weathered sandstone, triplanar on the faces.
    { albedo: tex("rock_face_03_diff"), normal: tex("rock_face_03_nor_gl"),
      color: [0.78, 0.74, 0.7], roughness: 0.88, tile: 14, triplanar: true, antiTiling: 0.5, normalStrength: 1.5, macroTint: 0.5, macroRelief: 0.7 },
    // 3 scree.
    { albedo: tex("rocks_ground_06_diff"), normal: tex("rocks_ground_06_nor_gl"),
      color: [0.82, 0.8, 0.78], roughness: 0.92, tile: 5, antiTiling: 0.6, normalStrength: 1.2, macroTint: 0.3, macroRelief: 0.4 },
    // 4 beach sand.
    { albedo: tex("coast_sand_01_diff"), normal: tex("coast_sand_01_nor_gl"),
      color: [1.0, 0.95, 0.86], roughness: 0.9, tile: 4, antiTiling: 0.6, macroTint: 0.3, macroRelief: 0.2 },
    // 5 wet sand and the sea's bed: the beach's sand, darker and glossier.
    { albedo: tex("coast_sand_01_diff"), normal: tex("coast_sand_01_nor_gl"),
      color: [0.66, 0.62, 0.54], roughness: 0.4, tile: 5, antiTiling: 0.6, macroTint: 0.3, macroRelief: 0.2 },
    // 6 snow, its relief the beach sand's ripples, as wind leaves it.
    { albedo: tex("snow_02_diff"), normal: tex("coast_sand_01_nor_gl"),
      color: [0.95, 0.97, 1.0], roughness: 0.6, tile: 6, antiTiling: 0.6, cover: 0.7, heightContrast: 0.3, macroTint: 0.2, macroRelief: 0.6 },
    // 7 alpine turf: the meadow's ground, at another scale and paler.
    { albedo: tex("rocky_terrain_02_diff"), normal: tex("rocky_terrain_02_nor_gl"),
      color: [0.8, 0.78, 0.62], roughness: 0.95, tile: 9, antiTiling: 0.7, macroTint: 0.5, macroColor: [1.1, 1.0, 0.8], macroRelief: 0.6 },
    // 8 river gravel and mud: the scree's stones, small, dark and wet.
    { albedo: tex("rocks_ground_06_diff"), normal: tex("rocks_ground_06_nor_gl"),
      color: [0.6, 0.55, 0.48], roughness: 0.6, tile: 2.5, antiTiling: 0.6, macroTint: 0.3, macroRelief: 0.3 },
  ],
});
