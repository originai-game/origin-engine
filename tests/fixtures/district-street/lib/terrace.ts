// The terrace's building rules: every number is the fixture's own, laid
// out by the engine's building mechanism on each lot. A shop or a house
// front on the street, windowed rear and party walls, rooms with a stair,
// and a plain shell for lots too small for rooms.
const trim = (height: number, projection: number, overhang: number) => ({ height, projection, overhang });
const window = {
  width: 1.2, height: 1.6, sill: 0.9, kind: 0, depth: 0.12,
  dressing: { frame: 0.06, frameDepth: 0.08, inset: 0.12, fill: "glass", mullions: 1, transoms: 1, bar: 0.03,
    sill: trim(0.08, 0.06, 0.05), lintel: trim(0.18, 0.02, 0.08), canopy: null },
} as const;
const shop = {
  width: 2.2, height: 2.6, sill: 0.45, kind: 1, depth: 0.16,
  dressing: { frame: 0.1, frameDepth: 0.1, inset: 0.16, fill: "glass", mullions: 1, transoms: 1, bar: 0.05,
    sill: trim(0.1, 0.06, 0.05), lintel: trim(0.45, 0.04, 0.1), canopy: null },
} as const;
const door = {
  width: 1.1, height: 2.6, sill: 0, kind: 2, depth: 0.2,
  dressing: { frame: 0.1, frameDepth: 0.1, inset: 0.2, fill: "leaf", mullions: 0, transoms: 0, bar: 0,
    sill: null, lintel: trim(0.25, 0.03, 0.1), canopy: null },
} as const;
const inner = {
  width: 0.9, height: 2.1, sill: 0, kind: 3, depth: 0,
  dressing: { frame: 0.05, frameDepth: 0.14, inset: 0, fill: "leaf", mullions: 0, transoms: 0, bar: 0,
    sill: null, lintel: null, canopy: null },
} as const;
const part = (size: "abs" | "fill" | "repeat", length: number, opening: number | null) => ({ size, length, opening });
const facades = [
  // Upper floors and rear: window bays.
  { parts: [part("abs", 0.5, null), part("repeat", 2.8, 0), part("abs", 0.5, null)] },
  // A shopfront: shop windows and the entrance.
  { parts: [part("abs", 0.4, null), part("repeat", 2.6, 1), part("abs", 1.5, 2), part("abs", 0.4, null)] },
  // A house front: the entrance and a window.
  { parts: [part("abs", 0.4, null), part("abs", 1.5, 2), part("repeat", 2.8, 0), part("abs", 0.4, null)] },
];
const use = (facade: number, from: number, to: number, sides: "all" | "front" | "back" | "sides") =>
  ({ facade, from, to, sides });
const storey = (height: number, slab: number) => ({ height, inset: 0, slab });
const course = (label: string, from: number, to: number, bottom: number, height: number, projection: number) =>
  ({ label, from, to, bottom, height, projection });
const roof = { kind: "hip", angle: 35, upper: 0, rise: 0, overhang: 0.3, thickness: 0.15, parapet: 0, coping: 0 } as const;
const building = (front: number, storeys: number, rooms: boolean) => ({
  foundation: { level: "highest", height: 0, plinth: 0.15, depth: 0.6 },
  storeys: [storey(4, 0), ...Array.from({ length: storeys - 1 }, () => storey(3.2, 0.25))],
  wall: 0.3,
  openings: [window, shop, door, inner],
  facades,
  uses: [use(0, 0, 9, "all"), use(front, 0, 0, "front")],
  roof,
  interior: rooms
    ? { rooms: [3, 2, 2, 1.5], partition: 0.12, door: 3, loops: 0.2,
      stairs: { room: 1, width: 0.95, riser: 0.18, tread: 0.27 }, furnish: [] }
    : null,
  steps: { riser: 0.17, tread: 0.3, margin: 0.3 },
  courses: [course("plinth", 0, 0, -0.6, 1.05, 0.06), course("trim", storeys - 1, storeys - 1, 2.8, 0.4, 0.12)],
}) as const;

// Set back from the pavement far enough for a door's steps, which stay
// inside the lot; party walls on the lot's sides.
const setback: [number, number, number] = [1.5, 0, 1];

/** The district's rules: shops and houses of three to six storeys, then a
 * shell for lots their rooms do not fit. */
export const rules = [
  { weight: 3, setback, building: building(1, 4, true) },
  { weight: 2, setback, building: building(2, 3, true) },
  { weight: 1, setback, area: [160, 400] as [number, number], building: building(1, 6, true) },
  { weight: 0.01, setback, building: building(2, 3, false) },
];
