import { file, ref } from "@origingame/engine/author";

// A generated village block: a street grid over a 60 × 40 m area, lots
// along the streets and a house grown on most lots by the house grammar.
export default file.district({
  seed: 2,
  region: { kind: "area", points: [[0, 0], [60, 0], [60, 40], [0, 40]] },
  streets: { grid: { size: [30, 40], width: 8, sidewalk: 2 }, kerb: 0.15 },
  lots: { width: [8, 12], depth: [10, 14] },
  buildings: { density: 0.8, height: [6, 9], rules: [{ grammar: ref("base/grammars/house") }] },
  materials: ref("base/materials/town"),
});
