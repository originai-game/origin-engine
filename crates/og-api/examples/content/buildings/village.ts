import { file, ref } from "@origingame/engine/author";

// A village: every plot along the lanes of base/terrain/village takes one of
// four kinds of house, as deep in its yard as it likes. Plots differ in width
// and turn with the lane, and each house draws its own plaster, tiles and
// woodwork from base/materials/town, so no two neighbours are alike.
const frame = {
  frame: 0.08, frameDepth: 0.12, inset: 0.08, bar: 0.04,
  lintel: { height: 0.16, projection: 0.04, overhang: 0.16 }, canopy: null,
};
const window = (width: number, height: number, sill: number) => ({
  width, height, sill, rise: 0, kind: 0, depth: 0.1,
  dressing: { ...frame, fill: "glass" as const, mullions: 1, transoms: 1, sill: { height: 0.08, projection: 0.1, overhang: 0.08 } },
});
const door = (width: number, height: number) => ({
  width, height, sill: 0, rise: 0, kind: 1, depth: 0.1,
  dressing: { ...frame, fill: "leaf" as const, mullions: 0, transoms: 0, sill: null },
});
// `wide` metres of wall to a window, a door in the front, a blank back.
const walls = (wide: number, storeys: number) => ({
  facades: [
    { parts: [{ size: "repeat" as const, length: wide, opening: 0 }] },
    { parts: [{ size: "repeat" as const, length: wide, opening: 0 }, { size: "abs" as const, length: 2.2, opening: 1 }, { size: "repeat" as const, length: wide * 1.3, opening: 0 }] },
  ],
  uses: [{ facade: 0, from: 0, to: storeys - 1, sides: "all" as const }, { facade: 1, from: 0, to: 0, sides: "front" as const }],
});
const roof = (kind: "gable" | "hip" | "gambrel", angle: number) => ({ kind, angle, upper: 28, rise: 2.2, overhang: 0.4, thickness: 0.18, parapet: 0, coping: 0 });
const common = {
  foundation: { level: "mean" as const, height: 0, plinth: 0.35, depth: 0.8 },
  steps: { riser: 0.17, tread: 0.3, margin: 0.25 },
  courses: [{ label: "plinth", from: 0, to: 0, bottom: -0.35, height: 0.6, projection: 0.06 }],
};
export default file.buildings({
  terrain: ref("base/terrain/village"), materials: ref("base/materials/town"), seed: 4,
  rules: [
    // A cottage, low under a steep roof, near the lane.
    { weight: 3, setback: [3, 3.5, 7.5], building: { ...common, ...walls(3.2, 1), storeys: [{ height: 2.6, inset: 0, slab: 0 }], openings: [window(0.9, 1.1, 0.9), door(1, 2.05)], roof: roof("gable", 47) } },
    // A farmhouse of two storeys.
    { weight: 2, setback: [5, 3.5, 6], building: { ...common, ...walls(2.7, 2), storeys: [{ height: 2.9, inset: 0, slab: 0 }, { height: 2.6, inset: 0, slab: 0.25 }], openings: [window(1, 1.35, 0.85), door(1.1, 2.15)], roof: roof("gable", 40) } },
    // The better sort, square under a hipped roof.
    { weight: 1, setback: [4, 3.5, 4.5], building: { ...common, ...walls(2.4, 2), storeys: [{ height: 3.1, inset: 0, slab: 0 }, { height: 2.8, inset: 0, slab: 0.25 }], openings: [window(1.05, 1.6, 0.8), door(1.2, 2.3)], roof: roof("hip", 35) } },
    // A barn of field stones, few windows and a wide door, back in its yard.
    { weight: 1, setback: [8, 3, 2], building: { foundation: common.foundation, steps: common.steps, stonework: {}, wall: 0.5, ...walls(5, 1), storeys: [{ height: 3.4, inset: 0, slab: 0 }], openings: [window(0.6, 0.7, 1.7), door(2, 2.6)], roof: roof("gambrel", 58) } },
  ],
});
