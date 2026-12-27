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
/** The valley's head, where last winter's snow still lies: all north of a wandering line. */
const snowline = (by: number): Flat[] => [
  ...Array.from({ length: 53 }, (_, i) => ({ x: -520 + 20 * i, y: STAGE.snow + by + 13 * Math.sin(i * 0.83) + 8 * Math.sin(i * 1.97 + 1) + 5 * Math.sin(i * 3.7) })),
  { x: 520, y: -720 }, { x: -520, y: -720 },
];
export const SNOW = snowline(0), CRUST = snowline(24);
/** Drifts it left behind in the hollows short of there. */
export const DRIFTS = Array.from({ length: 26 }, (_, i) => ({
  centre: { x: -205 + 75 * Math.sin(i * 2.4) + 40 * Math.sin(i * 5.1), y: STAGE.snow + 26 + 62 * ((i * 0.618) % 1) }, radius: 1.5 + 4.5 * ((i * 0.381) % 1),
}));

/** The woods: each a round of trees with others run into its edge, so that none is a round from outside. */
export const WOODS = STAGE.wood.flatMap(([x, y, radius], i) => [
  { centre: { x: x!, y: y! }, radius: radius! * 0.62, falloff: 24 },
  ...Array.from({ length: 11 }, (_, k) => {
    const turn = (k + 0.35 * Math.sin(5 * k + i)) * 0.571, out = 0.55 + 0.17 * Math.sin(9.1 * k + 2.3 * i), wide = 0.2 + 0.1 * Math.sin(4.7 * k + 1.7 * i);
    return { centre: { x: x! + Math.cos(turn) * out * radius!, y: y! + Math.sin(turn) * out * radius! }, radius: radius! * wide, falloff: 16 };
  }),
]);
