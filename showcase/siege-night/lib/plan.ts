// The castle's plan: the curtain wall along x at z 0, its outer face to the
// north (-z). The game, the cooked bay and the crowd's grid all read it here.
import { merlons, type Box } from "./masonry.ts";

export const WALL = { thick: 2.4, walk: 7.2, bay: 8 } as const;
export const GATE = { width: 5.2, height: 5.6, half: 5.6 } as const;
/** The bays' centres; `weak` ones break. The last on either side run into the rock. */
export const BAYS = [
  { id: "west-far", x: -34.8, weak: false },
  { id: "west-out", x: -21.6, weak: true },
  { id: "west-in", x: -13.6, weak: true },
  { id: "east-in", x: 13.6, weak: true },
  { id: "east-out", x: 21.6, weak: true },
  { id: "east-far", x: 34.8, weak: false },
] as const;
/** The towers standing between the bays, by x. */
export const TOWERS = [{ x: -28.2, half: 2.6 }, { x: 28.2, half: 2.6 }] as const;
/** The bell the horde is after, and how near it must come to ring it down. */
export const BELL = { x: 0, z: 25, radius: 2.6 } as const;

/** The keep's trebuchets, in the yard on both sides of the bell, and the ground one stands on. */
export const KEEP = [{ x: -13, z: 17 }, { x: 13, z: 17 }] as const;
export const TRESTLE = { x: 3, y: 5.8, z: 7 } as const;

/** One bay about its own centre: the wall, a string course, the parapet and its merlons. */
export function bayBoxes(): Box[] {
  const h = WALL.bay / 2, t = WALL.thick / 2, y = WALL.walk;
  return [
    [-h, 0, -t, h, y, t],
    [-h, y - 0.4, -t - 0.2, h, y, -t],
    [-h, y, -t - 0.2, h, y + 0.8, -t + 0.4],
    ...merlons(-h, h, y + 0.8, y + 1.6, -t - 0.2, -t + 0.4, 4),
  ];
}

/** Barricades before the gate, staggered so that a crowd runs between them. */
export const BARRICADES = [
  { x: -9.5, z: -13, heading: -2.3 }, { x: -3.5, z: -19, heading: -2.1 }, { x: 5, z: -23, heading: -2 }, { x: -16.5, z: -8.5, heading: -2.5 },
  { x: -15, z: -23, heading: -2.2 }, { x: -7.5, z: -30, heading: -2 }, { x: -24, z: -17, heading: -2.3 }, { x: 13, z: -27, heading: -1.8 },
  { x: -27, z: -31, heading: -2.1 }, { x: -18, z: -37, heading: -2.2 }, { x: 25, z: -21, heading: -1.6 }, { x: 31, z: -10, heading: -1.5 },
] as const;
