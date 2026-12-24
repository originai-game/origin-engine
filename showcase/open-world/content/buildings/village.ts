import { file } from "@origingame/engine/author";

// The village on the island's plots: every number here is the game's, the
// engine lays each plot's building out from them.
const trim = (height: number, projection: number, overhang: number) => ({ height, projection, overhang });
const window = {
  width: 1.0, height: 1.5, sill: 0.9, rise: 0, kind: 0, depth: 0.12,
  dressing: { frame: 0.07, frameDepth: 0.08, inset: 0.12, fill: "glass", mullions: 1, transoms: 2, bar: 0.035,
    sill: trim(0.08, 0.07, 0.06), lintel: trim(0.2, 0.03, 0.1), canopy: null },
} as const;
const door = {
  width: 1.1, height: 2.2, sill: 0, rise: 0, kind: 1, depth: 0.12,
  dressing: { frame: 0.08, frameDepth: 0.1, inset: 0.1, fill: "leaf", mullions: 0, transoms: 0, bar: 0,
    sill: null, lintel: trim(0.22, 0.03, 0.12), canopy: trim(0.1, 0.9, 0.35) },
} as const;
const inner = {
  width: 0.9, height: 2.1, sill: 0, rise: 0, kind: 2, depth: 0,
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
// Furniture: kinds 3 to 7 of `pieces`, placed in groups by the rooms'
// roles, every piece clear of doors, the ways between them, the stairs
// and the other groups. Each footprint is its model's widest (the
// cupboard's cornice, the chest's lid), so no piece stands in a wall.
type Role = "hall" | "living" | "kitchen" | "bedroom" | "store" | "stair";
const piece = (kind: number, width: number, depth: number, height: number) =>
  ({ pieces: [{ kind, weight: 1 }], width, depth, height, up: 0, front: 0 });
const table = piece(3, 1.2, 0.7, 0.8), bed = piece(4, 1.0, 2.0, 1.0), cupboard = piece(5, 1.06, 0.59, 1.95);
const chest = piece(6, 0.94, 0.49, 0.52), shelves = piece(7, 1.0, 0.35, 1.8);
const group = (roles: Role[], at: "wall" | "corner" | "middle", from: number, to: number, main: ReturnType<typeof piece>,
  satellites: { piece: ReturnType<typeof piece>; side: "front" | "back" | "left" | "right"; facing: "toward" | "along"; offset: number; gap: number }[],
  clear: number) => ({ roles, at, from, to, main, satellites, count: 1, clear });
const furnish = [
  // The living room's table with a chest for a bench either long side.
  group(["living"], "middle", 0, 0, table, [
    { piece: chest, side: "front", facing: "toward", offset: 0, gap: 0.15 },
    { piece: chest, side: "back", facing: "toward", offset: 0, gap: 0.15 },
  ], 0.6),
  // The kitchen's run of cupboard and shelves along one wall.
  group(["kitchen"], "wall", 0, 0, cupboard, [{ piece: shelves, side: "left", facing: "along", offset: -0.12, gap: 0.02 }], 0.4),
  group(["hall", "stair", "store"], "wall", 0, 9, shelves, [], 0.3),
  // A bed, its head to the wall, with a chest at its foot.
  group(["bedroom"], "wall", 0, 9, bed, [{ piece: chest, side: "front", facing: "along", offset: 0, gap: 0.05 }], 0.5),
  // A low sea chest fits below the hall windows where tall shelves cannot.
  { ...group(["hall", "stair", "living"], "wall", 0, 0, chest, [], 0.15), count: 2 },
  group(["hall", "stair"], "wall", 0, 0, cupboard, [], 0.2),
];
const interior = (rooms: number[], stairRoom: number) => ({
  rooms, partition: 0.12, door: 2, loops: 0.25,
  stairs: { room: stairRoom, width: 0.95, riser: 0.2, tread: 0.25, spiral: null },
  furnish,
});
// The openings' kinds (0 to 2) place nothing; the furniture stands and
// collides as boxes.
const model = (id: string, size: [number, number, number]) => ({
  target: { kind: "model", asset: { $ogRef: `base/models/${id}` } }, role: "collide",
  collider: { shape: "box", size, offset: [0, size[1] / 2, 0] },
}) as const;
const pieces = [null, null, null,
  model("table", [1.2, 0.76, 0.7]), model("bed", [1.0, 1.0, 2.0]), model("cupboard", [1.06, 1.95, 0.59]),
  model("chest", [0.94, 0.52, 0.49]), model("shelves", [1.0, 1.8, 0.35])];
const roof = (kind: "gable" | "hip", angle: number, overhang: number, thickness: number) =>
  ({ kind, angle, upper: 0, rise: 0, overhang, thickness, parapet: 0, coping: 0 });
const foundation = (plinth: number) => ({ level: "highest", height: 0, plinth, depth: 0.6 }) as const;
const steps = { riser: 0.17, tread: 0.3, margin: 0.3 };

export default file.buildings({
  terrain: { $ogRef: "base/terrain/island" },
  materials: { $ogRef: "base/materials/village" },
  pieces,
  seed: 11,
  rules: [
    { weight: 3, setback: [2, 1, 2], building: {
      foundation: foundation(0.35),
      storeys: [storey(3.1, 0), storey(2.9, 0.25)],
      wall: 0.32, openings: [window, door, inner], facades, uses,
      roof: roof("gable", 42, 0.45, 0.18),
      interior: interior([3, 2, 1.5], 0),
      steps,
      courses: [course("plinth", 0, 0, -1.2, 1.45, 0.05), course("string", 1, 9, -0.12, 0.18, 0.05)],
      quoins: { long: 0.55, short: 0.32, height: 0.28, gap: 0.03, projection: 0.03 },
    } },
    // A one-storey cottage for a plot too small or steep for the others' stairs and steps: no stair, a deep yard.
    { weight: 1, setback: [4.2, 1, 2], building: {
      foundation: foundation(0.35),
      storeys: [storey(3.1, 0)],
      wall: 0.32, openings: [window, door, inner], facades, uses,
      roof: roof("gable", 42, 0.45, 0.18),
      interior: { ...interior([3, 2, 1.5], 0), stairs: null },
      steps,
      courses: [course("plinth", 0, 0, -1.2, 1.45, 0.05)],
      quoins: { long: 0.55, short: 0.32, height: 0.28, gap: 0.03, projection: 0.03 },
    } },
    { weight: 2, area: [200, 1000], setback: [2, 1, 2.5], building: {
      foundation: foundation(0.45),
      storeys: [storey(3.3, 0), storey(3.0, 0.25), storey(2.8, 0.25)],
      wall: 0.35, openings: [window, door, inner], facades, uses,
      roof: roof("hip", 30, 0.6, 0.22),
      interior: interior([3, 3, 2, 1.5, 1], 1),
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
