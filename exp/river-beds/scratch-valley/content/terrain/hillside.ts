import { file, ref } from "@origingame/engine/author";
// A grassy shoulder over a wooded dale, a bedded cliff across it.
export default file.terrain({
  generate: {
    size: { x: 768, y: 768 }, columns: 769, rows: 769, seed: 41,
    noise: { minHeight: 0, maxHeight: 110, octaves: 5, frequency: 1.6, gain: 0.42, warp: 0.25 },
    stages: [
      { kind: "gullies", wavelength: 110, strength: 0.07, octaves: 3 },
      { kind: "erosion", steps: 30 },
      { kind: "thermal", talus: 40, iterations: 8 },
      { kind: "edge", height: -70, width: 170, wander: 60, wavelength: 260 },
      { kind: "cliffs", slope: 36, height: 20, step: 2, layer: 3, apron: 2, bed: 2.8, joint: 5, fracture: 0.12, disorder: 0.4, wear: 0.18, etch: 0.25 },
      { kind: "materials", breakup: { wavelength: 24, octaves: 5 }, rules: [
        { layer: 0, bands: [{ input: "slope", max: 36, fade: 6, breakup: 5 }] },
        { layer: 1, bands: [{ input: "slope", min: 35, max: 44, fade: 6, breakup: 6 }] },
        { layer: 2, bands: [{ input: "talus", min: 0.4, fade: 0.3, breakup: 0.3 }], weight: 2 },
        { layer: 3, bands: [{ input: "slope", min: 40, fade: 5, breakup: 7 }], weight: 2 },
      ] },
    ],
  },
  heightBlend: 0.25,
  layers: [
    { albedo: ref("base/textures/meadow"), normal: ref("base/textures/meadow#normal"), tile: 2, roughness: 0.95, macroTint: 0.6, macroColor: [1.25, 1.05, 0.7] },
    { albedo: ref("base/textures/humus"), normal: ref("base/textures/humus#normal"), tile: 2, roughness: 0.95, macroTint: 0.5 },
    { albedo: ref("base/textures/gravel"), normal: ref("base/textures/gravel#normal"), tile: 3, roughness: 0.85, heightContrast: 0.6, displacement: 0.06, cellVariation: 0.6 },
    { albedo: ref("base/textures/rock"), normal: ref("base/textures/rock#normal"), tile: 5, roughness: 0.85, triplanar: true, bedding: 1.4, detail: 7, detailStrength: 0.6 },
  ],
});
