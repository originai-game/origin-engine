import { file } from "@origingame/engine/author";

// A generated island: noise under an island mask, eroded by water and
// slope, a sea level and shore band, lakes and rivers where the drainage
// gathers (channels carved with banks), and three layers placed by slope
// and the distance to water (grass on the flats, rock on the cliffs, wet
// earth along the banks).
export default file.terrain({
  generate: {
    size: { x: 256, y: 256 }, columns: 129, rows: 129, seed: 11, sea: 0,
    noise: {
      minHeight: -12, maxHeight: 40, octaves: 5, frequency: 2, gain: 0.5, warp: 0.1,
      mask: { kind: "island", falloff: 0.6 },
    },
    stages: [
      { kind: "erosion", steps: 60 },
      { kind: "thermal", talus: 35, iterations: 8 },
      { kind: "shore", width: 6 },
      { kind: "clamp", minHeight: -12, maxHeight: 40 },
      { kind: "flow" },
      { kind: "water", source: 4000, width: 2, bank: 2 },
      {
        kind: "biomes",
        rules: [
          { layer: 0, slopeMax: 28 },
          { layer: 1, slopeMin: 28 },
          { layer: 2, waterMax: 2, waterFade: 2, slopeMax: 35 },
        ],
      },
    ],
  },
  layers: [
    { color: [0.32, 0.45, 0.2], roughness: 0.95 },
    { color: [0.45, 0.43, 0.4], roughness: 0.9, triplanar: true },
    { color: [0.24, 0.2, 0.15], roughness: 0.55 },
  ],
});
