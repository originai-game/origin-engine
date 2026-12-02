import { file, ref } from "@origingame/engine/author";

// Rolling ground with a village laid on it: one site, roads to two given
// places, plots along them. The plots keep their slope (level false), the
// ground above each one's mean cut down to it, and each stands on a stone
// plinth over its cut (its foundation, drawn with the rock layer).
export default file.terrain({
  generate: {
    size: { x: 480, y: 480 }, columns: 241, rows: 241, seed: 7,
    noise: { maxHeight: 34, frequency: 1.4, octaves: 5 },
    stages: [
      { kind: "roads",
        points: [{ x: -170, y: -120 }, { x: 160, y: 140 }],
        sites: { count: 1, spacing: 200, least: 0.05, flatness: 50,
          slope: { min: 0, max: 14, fade: 6 }, height: { min: -100, max: 100, fade: 0 },
          water: { min: 0, max: 1e9, fade: 0 } },
        // A crowned carriageway, gravel verges falling to the ground the
        // section grades under it, then a shoulder of that ground.
        section: { clearance: 0, cutSlope: 1, fillSlope: 1.5, parts: [
          { name: "carriageway", width: 2.5, top: { x: 0.07, y: 0.05 }, layer: 2 },
          { name: "verge", width: 1.1, top: { x: 0.05, y: -0.05 }, layer: 2 },
          { name: "shoulder", width: 0.9, top: { x: -0.05, y: -0.05 } },
        ] },
      },
      { kind: "plots", seed: 3, radius: 110, minWidth: 11, maxWidth: 16, minDepth: 15,
        maxDepth: 22, setback: 6, gap: 3, slope: 16, level: false, layer: 2, foundation: 1 },
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "slope", max: 26, fade: 6, breakup: 4 }] },
        { layer: 1, bands: [{ input: "slope", min: 26, max: 90, fade: 6, breakup: 4 }] },
      ] },
    ],
  },
  tile: 120,
  layers: [
    { albedo: ref("base/terrain/textures/aerial_grass_rock_diff_1k"), normal: ref("base/terrain/textures/aerial_grass_rock_nor_gl_1k"),
      color: [0.62, 0.74, 0.5], roughness: 0.95, tile: 7, antiTiling: 0.7, macroTint: 0.6, macroRelief: 0.6 },
    { albedo: ref("base/terrain/textures/rock_face_03_grey_1k"), normal: ref("base/terrain/textures/rock_face_03_nor_gl_1k"),
      color: [0.78, 0.78, 0.8], roughness: 0.9, tile: 12, antiTiling: 0.5, normalStrength: 1.4, triplanar: true, macroTint: 0.5, macroRelief: 0.5 },
    { albedo: ref("base/terrain/textures/forest_ground_04_diff_1k"), normal: ref("base/terrain/textures/forest_ground_04_nor_gl_1k"),
      color: [0.9, 0.8, 0.66], roughness: 1, tile: 3, antiTiling: 0.6, macroTint: 0.3, macroRelief: 0.3 },
  ],
});
