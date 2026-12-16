import { file, ref } from "@origingame/engine/author";

// Leave the perimeter and the river clear of the surrounding snow line.
export default file.terrain({
  collision: true,
  castShadows: false,
  generate: {
    size: { x: 192, y: 192 }, columns: 257, rows: 257, seed: 13,
    noise: {
      minHeight: 1, maxHeight: 26, frequency: 4, octaves: 5, gain: 0.48,
      warp: 0.25, mask: { kind: "ridge", strength: 0.85 },
    },
    stages: [
      { kind: "thermal", talus: 43, iterations: 2 },
      { kind: "edit", edits: [
        { kind: "flatten", area: { kind: "polygon", points: [{ x: -25, y: -25 }, { x: 25, y: -25 }, { x: 25, y: 25 }, { x: -25, y: 25 }] }, height: 0, falloff: 26 },
        { kind: "flatten", area: { kind: "path", width: 1.4, points: [{ x: -26, y: 12 }, { x: -12, y: 10.5 }, { x: 4, y: 11.8 }, { x: 22, y: 10.2 }] }, height: -1.2, falloff: 1.6 },
      ] },
      { kind: "materials", rules: [
        { layer: 0, bands: [{ input: "slope", min: 35, fade: 12 }] },
        { layer: 1, bands: [{ input: "slope", max: 35, fade: 12 }] },
      ] },
    ],
  },
  layers: [
    {
      albedo: ref("base/textures/permafrost-diff"),
      color: [0.42, 0.50, 0.60],
      roughness: 0.94,
      tile: 6,
      antiTiling: 0.45,
      macroTint: 0.35,
      macroRelief: 0.4,
    },
    {
      albedo: ref("base/textures/snow-diff"),
      color: [0.86, 0.92, 1.0],
      roughness: 0.82,
      tile: 7,
      antiTiling: 0.5,
      macroTint: 0.3,
      macroRelief: 0.3,
    },
  ],
});
