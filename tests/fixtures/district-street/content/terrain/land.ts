import { file, ref } from "@origingame/engine/author";

// Rolling noise 0 to 36 m the district is laid on: turf on the flats, rock
// on the steep faces, and a fourth layer of earth and stones the
// district's carve paints on the banks round it (districts/town.ts).
export default file.terrain({
  generate: {
    size: { x: 512, y: 512 }, columns: 257, rows: 257, seed: 3,
    noise: { minHeight: 0, maxHeight: 36, octaves: 4, frequency: 1.2 },
    stages: [
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "slope", max: 24, fade: 6, breakup: 4 }] },
        { layer: 1, bands: [{ input: "slope", min: 24, max: 90, fade: 6, breakup: 4 }] },
        { layer: 2, weight: 0.5, bands: [{ input: "slope", max: 16, fade: 6 }, { input: "convexity", min: 0.4, max: 100, fade: 0.4, breakup: 6 }] },
      ] },
    ],
  },
  tile: 128,
  layers: [
    {
      albedo: ref("base/terrain/textures/aerial_grass_rock_diff_1k"),
      normal: ref("base/terrain/textures/aerial_grass_rock_nor_gl_1k"),
      color: [0.62, 0.74, 0.5], roughness: 0.95, tile: 7, antiTiling: 0.7, macroVariation: 0.6, far: 4,
    },
    {
      albedo: ref("base/terrain/textures/rock_face_03_grey_1k"),
      normal: ref("base/terrain/textures/rock_face_03_nor_gl_1k"),
      color: [0.78, 0.78, 0.8], roughness: 0.9, tile: 10, antiTiling: 0.5, normalStrength: 1.4, triplanar: true, macroVariation: 0.5, far: 4,
    },
    {
      albedo: ref("base/terrain/textures/forest_ground_04_diff_1k"),
      normal: ref("base/terrain/textures/forest_ground_04_nor_gl_1k"),
      color: [0.9, 0.8, 0.66], roughness: 1, tile: 3, antiTiling: 0.6, macroVariation: 0.3, far: 4,
    },
    // The district's banks: dressed stone over the cut and fill.
    {
      albedo: ref("base/terrain/textures/rock_face_03_grey_1k"),
      normal: ref("base/terrain/textures/rock_face_03_nor_gl_1k"),
      color: [0.66, 0.62, 0.56], roughness: 0.85, tile: 3, normalStrength: 1.8, triplanar: true, surfaceOnly: true,
    },
  ],
});
