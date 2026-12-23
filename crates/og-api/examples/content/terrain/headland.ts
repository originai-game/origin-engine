import { file } from "@origingame/engine/author";

// A headland cut into cliffs. What rock they are of is the cliffs stage's
// numbers: these three stand on the same ground, and any between them do too.
const ROCK = {
  // Hard and shattered: fresh breaks at every slant, no round edge.
  angular: { bed: 1.5, joint: 1.6, fracture: 0.6, disorder: 0.8, wear: 0, lamina: 0.6, etch: 0.15, swell: 0 },
  // Soft and bedded: long level ledges, their edges worn round.
  rounded: { bed: 0.95, joint: 4.5, fracture: 0.12, disorder: 0.25, wear: 0.35, lamina: 0.5, etch: 0.6, swell: 0.12 },
  // Massive: tall whole blocks with few cracks.
  massive: { bed: 3.2, joint: 4.5, fracture: 0.05, disorder: 0.35, wear: 0.15, lamina: 2.5, etch: 0.2, swell: 0.12 },
};

export default file.terrain({
  generate: {
    size: { x: 96, y: 96 }, columns: 193, rows: 193, seed: 7,
    noise: {
      minHeight: -6, maxHeight: 26, octaves: 2, frequency: 1.5, gain: 0.3,
      mask: { kind: "island", falloff: 0.35 },
    },
    stages: [
      { kind: "cliffs", slope: 45, height: 4, step: 0.5, layer: 1, ...ROCK.rounded },
      { kind: "materials", rules: [{ layer: 0, bands: [{ input: "slope", max: 90 }] }] },
    ],
  },
  layers: [
    { color: [0.09, 0.12, 0.05], roughness: 0.95 },
    { color: [0.2, 0.18, 0.15], roughness: 0.85, triplanar: true },
  ],
});
