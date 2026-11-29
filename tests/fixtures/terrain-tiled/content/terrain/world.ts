import { file, ref } from "@origingame/engine/author";

// A 4 x 4 tiled world, 2048 m square (tile lines at -512, 0 and 512 m).
// Macro: 257² over the world (8 m a sample): erosion over the whole of it,
// flow, rivers and lakes, roads, sites and levelled plots. Detail: tiles
// of 257 samples (2 m) with ridged world-space noise faded in by height,
// local erosion and thermal, the materials per tile, then rock breakup.
export default file.terrain({
  generate: {
    size: { x: 2048, y: 2048 }, columns: 257, rows: 257, seed: 11, sea: 4,
    noise: { minHeight: -30, maxHeight: 260, octaves: 6, frequency: 2.5, gain: 0.5, warp: 0.4, mask: { kind: "island", falloff: 0.5 } },
    stages: [
      { kind: "erosion", steps: 80, erosion: 0.003, tile: 128, overlap: 32, uplift: 0.2 },
      { kind: "flow" },
      { kind: "water", source: 60000, width: 3, maxWidth: 24, depth: 0.6, maxDepth: 3, bank: 4 },
      { kind: "roads", points: [{ x: -620, y: -420 }, { x: 380, y: -150 }, { x: -150, y: 520 }, { x: 560, y: 480 }],
        sites: { count: 3, spacing: 400, least: 0.1, slope: { min: 0, max: 14, fade: 10 }, height: { min: 6, max: 200, fade: 10 }, water: { min: 0, max: 400, fade: 200 } }, ford: 300, deep: 2000, layer: 3 },
      { kind: "plots", radius: 140, level: true, bank: 4, layer: 3 },
    ],
    detail: {
      tilesX: 4, tilesZ: 4, samples: 257,
      noise: { kind: "ridged", octaves: 9, wavelength: 380, gain: 0.55, amplitude: 14, warp: 30, fadeBottom: 10, fadeTop: 150, floor: 0.55 },
      stages: [
        { kind: "erosion", steps: 40, erosion: 0.004, tile: 128, overlap: 32 },
        { kind: "thermal", talus: 38, iterations: 6 },
        { kind: "shore", width: 2 },
        { kind: "materials", moisture: { noise: 0.3, gain: 0.45, scale: 40 }, convexity: 24, breakup: { wavelength: 30 }, rules: [
          // Grass and turf up to the angle soil holds, rock past it.
          { layer: 0, bands: [{ input: "height", min: 6, max: 1000, fade: 2 }, { input: "slope", max: 38, fade: 5, breakup: 4 }] },
          { layer: 1, bands: [{ input: "slope", min: 38, max: 90, fade: 5, breakup: 4 }] },
          { layer: 1, weight: 0.6, bands: [{ input: "convexity", min: 1.5, max: 100, fade: 1, breakup: 0.5 }, { input: "slope", min: 28, max: 90, fade: 4 }] },
          { layer: 2, bands: [{ input: "height", min: -1000, max: 6, fade: 2, breakup: 1.5 }] },
          { layer: 2, bands: [{ input: "water", max: 2, fade: 2, breakup: 1 }, { input: "slope", max: 35, fade: 4 }] },
          { layer: 3, bands: [{ input: "convexity", min: -100, max: -0.5, fade: 0.5 }, { input: "wetness", min: 9, max: 100, fade: 1 }, { input: "slope", max: 30, fade: 4 }] },
        ] },
      ],
      breakup: { kind: "ridged", octaves: 4, wavelength: 20, amplitude: 1.6, soil: 0.35, slopeMin: 12, slopeMax: 38, scour: 0.4 },
    },
  },
  // The-last-light's Poly Haven textures (og-assets.json pins the same
  // blobs). Grass and soil switch to biplanar past 30° (projectSlope), so a
  // slope's texture is not stretched down its fall line; rock is triplanar.
  layers: [
    // Grass and turf.
    { albedo: ref("base/terrain/textures/aerial_grass_rock_diff_1k"), normal: ref("base/terrain/textures/aerial_grass_rock_nor_gl_1k"),
      color: [0.62, 0.74, 0.5], roughness: 0.95, tile: 7, projectSlope: 30, antiTiling: 0.7, macroVariation: 0.6, far: 4 },
    // Rock: steep faces and convex crests.
    { albedo: ref("base/terrain/textures/rock_face_03_grey_1k"), normal: ref("base/terrain/textures/rock_face_03_nor_gl_1k"),
      color: [0.78, 0.78, 0.8], roughness: 0.9, tile: 14, triplanar: true, antiTiling: 0.5, normalStrength: 1.6, macroVariation: 0.5, far: 4 },
    // Sand: the shore and river banks.
    { albedo: ref("base/terrain/textures/forest_ground_04_diff_1k"), normal: ref("base/terrain/textures/forest_ground_04_nor_gl_1k"),
      color: [1.0, 0.92, 0.75], roughness: 1, tile: 2.5, projectSlope: 30, antiTiling: 0.6, macroVariation: 0.3, far: 4 },
    // Soil: wet hollows, road beds and plots.
    { albedo: ref("base/terrain/textures/forest_ground_04_diff_1k"), normal: ref("base/terrain/textures/forest_ground_04_nor_gl_1k"),
      color: [0.75, 0.62, 0.5], roughness: 1, tile: 2.5, projectSlope: 30, antiTiling: 0.6, macroVariation: 0.3, far: 4 },
  ],
});
