import { file } from "@origingame/engine/author";

// Every number here is the game's: the engine lays the plots' buildings
// out from them.
const trim = (height: number, projection: number, overhang: number) => ({ height, projection, overhang });
const window = {
  width: 1.0, height: 1.5, sill: 0.9, kind: 0, depth: 0.12,
  dressing: { frame: 0.07, frameDepth: 0.08, inset: 0.12, fill: "glass", mullions: 1, transoms: 2, bar: 0.035,
    sill: trim(0.08, 0.07, 0.06), lintel: trim(0.2, 0.03, 0.1), canopy: null },
} as const;
const door = {
  width: 1.1, height: 2.2, sill: 0, kind: 1, depth: 0.12,
  dressing: { frame: 0.08, frameDepth: 0.1, inset: 0.1, fill: "leaf", mullions: 0, transoms: 0, bar: 0,
    sill: null, lintel: trim(0.22, 0.03, 0.12), canopy: trim(0.1, 0.9, 0.35) },
} as const;
const inner = {
  width: 0.9, height: 2.1, sill: 0, kind: 2, depth: 0,
  dressing: { frame: 0.06, frameDepth: 0.14, inset: 0, fill: "leaf", mullions: 0, transoms: 0, bar: 0,
    sill: null, lintel: null, canopy: null },
} as const;
const part = (size: "abs" | "fill" | "repeat", length: number, opening: number | null) => ({ size, length, opening });
const facades = [
  { parts: [part("repeat", 2.6, 0)] },
  { parts: [part("fill", 1, null), part("abs", 2.4, 1), part("fill", 1, null)] },
];
const uses = [
  { facade: 0, from: 0, to: 9, sides: "all" },
  { facade: 1, from: 0, to: 0, sides: "front" },
] as const;
const storey = (height: number, slab: number) => ({ height, inset: 0, slab });
const course = (label: string, from: number, to: number, bottom: number, height: number, projection: number) =>
  ({ label, from, to, bottom, height, projection });
// Furniture: kinds 3 to 7 of `pieces`, each a footprint the rooms keep
// clear of doors, the stairs and each other.
const fit = (at: "wall" | "corner" | "middle", kind: number, rooms: number[], from: number, to: number,
  width: number, depth: number, height: number, clear: number) =>
  ({ at, pieces: [{ kind, weight: 1 }], rooms, from, to, width, depth, height, count: 1, clear });
// Each footprint is its model's widest (the cupboard's cornice, the
// chest's lid), so no piece stands in a wall.
const furnish = (n: number) => [
  fit("middle", 3, [0], 0, 0, 1.2, 0.7, 0.8, 0.85),
  fit("wall", 5, [0], 0, 0, 1.06, 0.59, 1.95, 0.4),
  fit("wall", 7, [1, 2, 3, 4], 0, 0, 1.0, 0.35, 1.8, 0.3),
  fit("corner", 4, [0, 2, 3, 4], 1, 9, 1.0, 2.0, 1.0, 0.5),
  fit("wall", 6, [0, 2, 3, 4], 1, 9, 0.94, 0.49, 0.52, 0.3),
].map((f) => ({ ...f, rooms: f.rooms.filter((r) => r < n) }));
const interior = (rooms: number[]) => ({
  rooms, partition: 0.12, door: 2, loops: 0.25,
  stairs: { room: 1, width: 0.95, riser: 0.18, tread: 0.27 },
  furnish: furnish(rooms.length),
});
// The openings' kinds (0 to 2) place nothing; the furniture stands and
// collides as boxes.
const model = (id: string, size: [number, number, number]) => ({
  target: { kind: "model", asset: { $ogRef: `base/models/${id}` } }, role: "collide",
  collider: { shape: "box", size, offset: [0, size[1] / 2, 0] }, distance: 60,
}) as const;
const pieces = [null, null, null,
  model("table", [1.2, 0.76, 0.7]), model("bed", [1.0, 1.0, 2.0]), model("cupboard", [1.06, 1.95, 0.59]),
  model("chest", [0.94, 0.52, 0.49]), model("shelves", [1.0, 1.8, 0.35])];
const roof = (kind: "gable" | "hip", angle: number, overhang: number, thickness: number) =>
  ({ kind, angle, upper: 0, rise: 0, overhang, thickness, parapet: 0, coping: 0 });
const foundation = (plinth: number) => ({ level: "highest", height: 0, plinth, depth: 0.6 }) as const;
const steps = { riser: 0.17, tread: 0.3, margin: 0.3 };

export default file.buildings({
  terrain: { $ogRef: "base/terrain/land" },
  materials: { $ogRef: "base/materials/village" },
  pieces,
  seed: 11,
  rules: [
    { weight: 3, setback: [1.5, 1.2, 3], building: {
      foundation: foundation(0.35),
      storeys: [storey(3.1, 0), storey(2.9, 0.25)],
      wall: 0.32, openings: [window, door, inner], facades, uses,
      roof: roof("gable", 42, 0.45, 0.18),
      interior: interior([3, 2, 2, 1.5]),
      steps,
      courses: [course("plinth", 0, 0, -1.2, 1.45, 0.05), course("string", 1, 9, -0.12, 0.18, 0.05)],
      quoins: { long: 0.55, short: 0.32, height: 0.28, gap: 0.03, projection: 0.03 },
    } },
    { weight: 2, area: [200, 1000], setback: [1, 1, 2.5], building: {
      foundation: foundation(0.45),
      storeys: [storey(3.3, 0), storey(3.0, 0.25), storey(2.8, 0.25)],
      wall: 0.35, openings: [window, door, inner], facades, uses,
      roof: roof("hip", 30, 0.6, 0.22),
      interior: interior([3, 2, 2, 1.5, 1]),
      steps,
      courses: [
        course("plinth", 0, 0, -1.2, 1.55, 0.06),
        course("string", 1, 9, -0.12, 0.2, 0.06),
        course("cornice", 2, 2, 2.52, 0.28, 0.16),
      ],
      quoins: { long: 0.6, short: 0.35, height: 0.3, gap: 0.04, projection: 0.035 },
    } },
  ],
});
