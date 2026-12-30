import { file, ref } from "@origingame/engine/author";

// Two streets of a town, meeting: a roadway between kerbs and pavements, and
// along them lots a house wide, each built up to the pavement and to its
// neighbours. A street may bend or end inside a block: the lots follow it round
// the bend. Four kinds of house share the lots by `weight`; the walls, roof and
// paint of each are its own draw from base/materials/street. A lot too narrow
// for a rule takes one of the others, and the cook warns of a rule no lot has
// room for.
const frame = {
  frame: 0.07, frameDepth: 0.1, inset: 0.12, bar: 0.035,
  lintel: { height: 0.2, projection: 0.05, overhang: 0.12 }, canopy: null,
};
const window = (width: number, height: number, sill = 0.8) => ({
  width, height, sill, rise: 0, kind: 0, depth: 0.1,
  dressing: { ...frame, fill: "glass" as const, mullions: 1, transoms: 2, sill: { height: 0.1, projection: 0.12, overhang: 0.08 } },
});
const door = {
  width: 1.05, height: 2.4, sill: 0, rise: 0, kind: 1, depth: 0.1,
  dressing: { ...frame, fill: "leaf" as const, mullions: 0, transoms: 0, sill: null },
};
// A shop's window, the width of three, under a stone canopy.
const shop = {
  width: 2.6, height: 2.2, sill: 0.45, rise: 0, kind: 0, depth: 0.1,
  dressing: { ...frame, fill: "glass" as const, mullions: 2, transoms: 0, sill: { height: 0.12, projection: 0.1, overhang: 0.1 }, canopy: { height: 0.12, projection: 0.7, overhang: 0.2 } },
};
// Openings 0, 1 and 2 are a window, a door and a wide one. `bay` metres of
// wall go to a window; the ground floor has the door and, between it and the
// next house, `low` openings; walls shared with a neighbour are blank.
const fronts = (bay: number, storeys: number, low: { length: number; opening: number }) => ({
  facades: [
    { parts: [{ size: "repeat" as const, length: bay, opening: 0 }] },
    { parts: [{ size: "abs" as const, length: 3, opening: 1 }, { size: "repeat" as const, ...low }] },
    { parts: [{ size: "fill" as const, length: 1, opening: null }] },
  ],
  uses: [
    { facade: 0, from: 0, to: storeys - 1, sides: "all" as const }, { facade: 2, from: 0, to: storeys - 1, sides: "sides" as const },
    { facade: 1, from: 0, to: 0, sides: "front" as const },
  ],
});
const storeys = (ground: number, upper: number, count: number) => Array.from({ length: count }, (_, i) => ({ height: i ? upper : ground, inset: 0, slab: i ? 0.25 : 0 }));
const band = (label: string, storey: number, bottom: number, height: number, projection: number) => ({ label, from: storey, to: storey, bottom, height, projection });
const roof = (kind: "gable" | "hip" | "mansard", angle: number) => ({ kind, angle, upper: 20, rise: 2.4, overhang: 0.3, thickness: 0.18, parapet: 0, coping: 0 });
// No room for steps before a door on the pavement: the floors are level with it.
const common = { foundation: { level: "highest" as const, height: 0, plinth: 0.02, depth: 0.5 } };
const plinth = band("plinth", 0, 0, 0.45, 0.05);

export default file.district({
  seed: 5,
  region: { kind: "area", points: [[-130, -92], [130, -92], [130, 92], [-130, 92]] },
  streets: {
    kerb: 0.14,
    streets: [
      ...[-62, 0, 62].map((z, i) => ({ name: `east-${i}`, points: [[-130, z], [130, z]] as [number, number][], width: 7, sidewalk: 2.6 })),
      ...[-100, -35, 35, 100].map((x, i) => ({ name: `north-${i}`, points: [[x, -92], [x, 92]] as [number, number][], width: 7, sidewalk: 2.6 })),
    ],
  },
  lots: { width: [7, 11], depth: [11, 14] },
  buildings: {
    density: 1,
    rules: [
      // A shop with rooms over it.
      { weight: 3, setback: [0, 0, 2], building: { ...common, ...fronts(2.3, 3, { length: 3.2, opening: 2 }), storeys: storeys(3.5, 2.9, 3), openings: [window(1.05, 1.6), door, shop], roof: roof("gable", 42),
        courses: [plinth, band("band", 1, -0.12, 0.24, 0.08)] } },
      // Lodgings: four storeys under a low hipped roof, with a cornice.
      { weight: 2, setback: [0, 0, 1], building: { ...common, ...fronts(1.9, 4, { length: 2, opening: 0 }), storeys: storeys(3.3, 3, 4), openings: [window(0.95, 1.75, 0.7), door, shop], roof: roof("hip", 27),
        courses: [plinth, band("band", 1, -0.12, 0.24, 0.08), band("cornice", 3, 2.65, 0.35, 0.28)] } },
      // A better house under a mansard, blocks up its corners.
      { weight: 2, setback: [0, 0, 2], building: { ...common, ...fronts(2.6, 2, { length: 2.4, opening: 0 }), storeys: storeys(3.7, 3.3, 2), openings: [window(1.2, 2, 0.7), door, shop], roof: roof("mansard", 68),
        quoins: { long: 0.6, short: 0.35, height: 0.32, gap: 0.02, projection: 0.04 }, courses: [plinth] } },
      // A low stone house, older than the rest.
      { weight: 1, setback: [0, 0, 3], building: { ...common, ...fronts(2.8, 2, { length: 2.6, opening: 0 }), wall: 0.45, stonework: { masonry: { course: 0.3, length: 0.5, relief: 0 } }, storeys: storeys(3, 2.6, 2), openings: [window(0.95, 1.3), door, shop], roof: roof("gable", 48) } },
    ],
  },
  props: [{ name: "street-tree", model: ref("base/models/birch"), street: "east-1", every: 14, kerb: 0.7, jitter: 1.5 }],
  materials: ref("base/materials/street"),
});
