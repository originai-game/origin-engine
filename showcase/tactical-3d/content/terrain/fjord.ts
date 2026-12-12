import { file } from "@origingame/engine/author";

// Leave the perimeter and the river clear of the surrounding snow line.
export default file.terrain({
  collision: false,
  castShadows: false,
  generate: {
    size: { x: 192, y: 192 }, columns: 129, rows: 129, seed: 13,
    noise: {
      minHeight: 1, maxHeight: 26, frequency: 4, octaves: 5, gain: 0.48,
      warp: 0.25, mask: { kind: "ridge", strength: 0.85 },
    },
    stages: [
      { kind: "thermal", talus: 43, iterations: 2 },
      { kind: "edit", edits: [
        { kind: "flatten", area: { kind: "polygon", points: [{ x: -25, y: -25 }, { x: 25, y: -25 }, { x: 25, y: 25 }, { x: -25, y: 25 }] }, height: -1, falloff: 26 },
      ] },
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "slope", min: 35, fade: 12 }] },
        { layer: 1, bands: [{ input: "slope", max: 35, fade: 12 }] },
      ] },
    ],
  },
  layers: [
    { color: [0.18, 0.24, 0.32], roughness: 0.96 },
    { color: [0.72, 0.82, 0.94], roughness: 0.85 },
  ],
});
