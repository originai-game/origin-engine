import { file, ref } from "@origingame/engine/author";

// A valley 512 m across among wooded hills. The hills are gullied and worn by
// water, streams gather into a river in the bed they carved, a track fords it,
// and the steepest ground stands as bedded cliffs over their scree. Five
// surfaces lie on it, each where slope, water and rock put it, no edge
// following a contour. See src/main.ts for the water and meadow, and
// base/scatter/valley-wood for the trees and ferns on layer 1.
export default file.terrain({
  generate: {
    size: { x: 512, y: 512 }, columns: 513, rows: 513, seed: 23,
    noise: { minHeight: 0, maxHeight: 60, octaves: 4, frequency: 0.9, gain: 0.36, warp: 0.18 },
    stages: [
      { kind: "gullies", wavelength: 90, strength: 0.08, octaves: 3 },
      { kind: "erosion", steps: 30 },
      { kind: "thermal", talus: 38, iterations: 10 },
      { kind: "water", source: 4500, width: 1.2, maxWidth: 14, depth: 0.45, maxDepth: 2.2, bank: 2, rock: 3 },
      {
        kind: "roads",
        points: [{ x: -230, y: -60 }, { x: 225, y: 70 }],
        ford: 9000, cost: { grade: 0.22 },
        section: { parts: [{ width: 2.6, layer: 4 }] },
      },
      { kind: "cliffs", slope: 42, height: 6, step: 1.5, layer: 3, apron: 2, bed: 2.2, joint: 4, fracture: 0.12, disorder: 0.4, wear: 0.18, etch: 0.25 },
      {
        kind: "materials",
        breakup: { wavelength: 24, octaves: 5 },
        rules: [
          { layer: 0, bands: [{ input: "slope", max: 20, fade: 8, breakup: 9 }] },
          { layer: 1, bands: [{ input: "slope", min: 16, max: 40, fade: 8, breakup: 9 }] },
          { layer: 2, bands: [{ input: "water", max: 0.8, fade: 2, breakup: 4 }, { input: "slope", max: 25, fade: 14 }], weight: 2 },
          { layer: 2, bands: [{ input: "talus", min: 0.4, fade: 0.3, breakup: 0.3 }], weight: 2 },
          { layer: 3, bands: [{ input: "slope", min: 38, fade: 5, breakup: 7 }], weight: 2 },
        ],
      },
    ],
  },
  heightBlend: 0.25,
  layers: [
    // Meadow, drier in drifts.
    { albedo: ref("base/textures/meadow"), normal: ref("base/textures/meadow#normal"), tile: 2, roughness: 0.95, macroTint: 0.6, macroColor: [1.25, 1.05, 0.7] },
    // The wood's floor.
    { albedo: ref("base/textures/humus"), normal: ref("base/textures/humus#normal"), tile: 2, roughness: 0.95, macroTint: 0.5 },
    // River gravel and scree: its stones stand up near the camera.
    { albedo: ref("base/textures/gravel"), normal: ref("base/textures/gravel#normal"), tile: 3, roughness: 0.85, heightContrast: 0.6, displacement: 0.06, cellVariation: 0.6 },
    { albedo: ref("base/textures/rock"), normal: ref("base/textures/rock#normal"), tile: 5, roughness: 0.85, triplanar: true, bedding: 1.4, detail: 7, detailStrength: 0.6 },
    // The track.
    { albedo: ref("base/textures/humus"), normal: ref("base/textures/humus#normal"), color: [1.6, 1.5, 1.35], tile: 1.5, roughness: 0.9 },
  ],
});
