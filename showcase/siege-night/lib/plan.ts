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
