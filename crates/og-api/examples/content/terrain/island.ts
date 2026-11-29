import { file } from "@origingame/engine/author";

// A generated island: noise under an island mask, eroded by water and
// slope, a sea level and shore band, rivers carved where drainage gathers,
// and two layers placed by slope (grass on the flats, rock on the cliffs).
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
      { kind: "flow" },
      { kind: "rivers", threshold: 400, depth: 1.5, width: 3 },
      { kind: "clamp", minHeight: -12, maxHeight: 40 },
      { kind: "biomes", rules: [{ layer: 0, slopeMax: 28 }, { layer: 1, slopeMin: 28 }] },
    ],
  },
  layers: [
    { color: [0.32, 0.45, 0.2], roughness: 0.95 },
    { color: [0.45, 0.43, 0.4], roughness: 0.9, triplanar: true },
  ],
});
