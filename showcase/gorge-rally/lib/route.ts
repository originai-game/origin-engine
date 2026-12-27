// The stage's lines as the terrain takes them: x east, y south, in metres
// about the valley's middle.
import { SHORE } from "./shore.ts";
import { STAGE } from "./stage.ts";

type Flat = { x: number; y: number };
const flat = (points: readonly (readonly number[])[]): Flat[] => points.map((p) => ({ x: p[0]!, y: p[1]! }));

export const SIZE = { x: 1040, y: 1440 };
export const ROAD = flat(STAGE.road);
/** The road's line through its points, as the terrain lays it, a point every few metres. */
export const ROAD_LINE = ROAD.flatMap((b, i) => {
  const a = ROAD[i - 1] ?? b, c = ROAD[i + 1], d = ROAD[i + 2] ?? c;
  if (c === undefined) return [b];
  const at = (k: "x" | "y", t: number) => 0.5 * (2 * b[k] + (c[k] - a[k]) * t + (2 * a[k] - 5 * b[k] + 4 * c[k] - d![k]) * t * t + (3 * b[k] - a[k] - 3 * c[k] + d![k]) * t ** 3);
  return Array.from({ length: 12 }, (_, n) => ({ x: at("x", n / 12), y: at("y", n / 12) }));
});
/** The mountains' map: its extent, and where its middle stands in the valley's metres. */
export const MOUNTAINS = { size: { x: 16000, y: 20000 }, at: { x: -1500, z: -5500 } };

export const STREAM = flat(STAGE.stream);
export const LAKE = flat(SHORE);
export const WOODS = STAGE.wood.map(([x, y, radius]) => ({ centre: { x: x!, y: y! }, radius: radius! }));
