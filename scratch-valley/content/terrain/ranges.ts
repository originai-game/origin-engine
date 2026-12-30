import { file, ref } from "@origingame/engine/author";
// The country round the hillside: low in its middle, ranges behind ranges.
export default file.terrain({
  generate: {
    size: { x: 24576, y: 24576 }, columns: 1025, rows: 1025, seed: 7,
    noise: { minHeight: -200, maxHeight: 1100, octaves: 8, frequency: 7, gain: 0.48, warp: 0.3, mask: { kind: "ridge", strength: 0.6 } },
    stages: [
      { kind: "erosion", steps: 40 },
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "slope", max: 24, fade: 8 }] },
        { layer: 1, bands: [{ input: "slope", min: 22, fade: 8 }] },
      ] },
    ],
  },
  layers: [
    { albedo: ref("base/textures/meadow"), tile: 24, roughness: 0.95, macroTint: 0.6 },
    { albedo: ref("base/textures/rock"), tile: 60, roughness: 0.9, triplanar: true },
  ],
});
