import { file, ref } from "@origingame/engine/author";

// A generated village block: a street grid over a 60 × 40 m area, lots
// along the streets and a two-storey house with windows, a door and a
// hipped roof on most lots, laid out by the building mechanism.
const frame = {
  frame: 0.08, frameDepth: 0.12, inset: 0.08, bar: 0.045,
  lintel: { height: 0.15, projection: 0.05, overhang: 0.14 }, canopy: null,
};
const window = {
  width: 1.1, height: 1.4, sill: 0.9, rise: 0, kind: 0, depth: 0.1,
  dressing: { ...frame, fill: "glass" as const, mullions: 1, transoms: 2, sill: { height: 0.1, projection: 0.14, overhang: 0.1 } },
};
const door = {
  width: 1.0, height: 2.2, sill: 0, rise: 0, kind: 1, depth: 0.1,
  dressing: { ...frame, fill: "leaf" as const, mullions: 0, transoms: 0, sill: null },
};
export default file.district({
  seed: 2,
  region: { kind: "area", points: [[0, 0], [60, 0], [60, 40], [0, 40]] },
  streets: { grid: { size: [30, 40], width: 8, sidewalk: 2 }, kerb: 0.15 },
  lots: { width: [8, 12], depth: [10, 14] },
  buildings: {
    density: 0.8,
    rules: [{
      setback: [1, 0.5, 2],
      building: {
        foundation: { level: "highest", height: 0, plinth: 0.2, depth: 0.5 },
        storeys: [{ height: 3, inset: 0, slab: 0 }, { height: 3, inset: 0, slab: 0.25 }],
        openings: [window, door],
        facades: [
          { parts: [{ size: "repeat", length: 2.5, opening: 0 }] },
          { parts: [{ size: "fill", length: 1, opening: null }, { size: "abs", length: 2, opening: 1 },
            { size: "fill", length: 1, opening: null }] },
        ],
        uses: [{ facade: 0, from: 0, to: 1, sides: "all" }, { facade: 1, from: 0, to: 0, sides: "front" }],
        roof: { kind: "hip", angle: 30, upper: 0, rise: 0, overhang: 0.45, thickness: 0.16, parapet: 0, coping: 0 },
        steps: { riser: 0.17, tread: 0.3, margin: 0.2 },
        courses: [{ label: "plinth", from: 0, to: 0, bottom: -0.2, height: 0.52, projection: 0.08 }],
      },
    }],
  },
  materials: ref("base/materials/town"),
});
