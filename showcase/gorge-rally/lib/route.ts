// The stage, in metres about the terrain's centre: x east, y south.
// Shared by the terrain (which grades the road and carves the river) and the
// game (which times the drive along it).
interface Flat { x: number; y: number }

export const SIZE = { x: 1440, y: 1040 };

/** A Catmull-Rom curve through `points`, `steps` samples a span. */
function smooth(points: readonly (readonly number[])[], steps: number): number[][] {
  const out: number[][] = [];
  for (let i = 0; i + 1 < points.length; i++) {
    const a = points[Math.max(0, i - 1)]!, b = points[i]!, c = points[i + 1]!, d = points[Math.min(points.length - 1, i + 2)]!;
    for (let s = 0; s < steps; s++) {
      const t = s / steps;
      out.push(b.map((_, k) => 0.5 * (2 * b[k]! + (c[k]! - a[k]!) * t + (2 * a[k]! - 5 * b[k]! + 4 * c[k]! - d[k]!) * t * t + (3 * b[k]! - a[k]! - 3 * c[k]! + d[k]!) * t * t * t)));
    }
  }
  out.push([...points.at(-1)!]);
  return out;
}

// x, z, the river bed's height, the valley floor's height over it, the valley's width.
const RIVER = smooth([
  [-760, -190, 62, 1, 300], [-640, -105, 59, 1, 330], [-520, -135, 56, 1, 380], [-400, -40, 53, 1, 420],
  [-290, -55, 50, 1, 400], [-190, 25, 47, 1, 430], [-85, 5, 45, 1, 460], [30, 60, 42, 2, 380],
  [120, 20, 39, 4, 300], [215, 85, 36, 7, 240], [310, 60, 32, 11, 190], [430, 82, 28, 12, 170],
  [520, 60, 24, 9, 210], [600, 120, 20, 4, 320], [760, 100, 14, 1, 420],
], 6);

const line = (height: (p: number[]) => number) => RIVER.map((p) => ({ x: p[0]!, y: height(p), z: p[1]! }));

/** The valley's floor, in stretches as wide as the rock let the river cut it. */
export const VALLEY: { points: { x: number; y: number; z: number }[]; width: number; depth: number }[] = [];
for (let i = 0; i + 6 < RIVER.length + 5; i += 6) {
  const stretch = RIVER.slice(i, i + 7);
  if (stretch.length > 1) VALLEY.push({ points: stretch.map((p) => ({ x: p[0]!, y: p[2]! + p[3]!, z: p[1]! })), width: stretch[0]![4]!, depth: 0 });
}
/** The channel the river runs in: a flood plain upstream, a slot through the gorge. */
export const CHANNEL = line((p) => p[2]!);

/** The rally road, start to finish. */
export const ROAD: Flat[] = [
  { x: -610, y: 330 }, { x: -520, y: 300 }, { x: -450, y: 235 }, { x: -385, y: 200 }, { x: -330, y: 135 },
  { x: -262, y: 100 }, { x: -190, y: 98 }, { x: -140, y: 66 }, { x: -118, y: 18 }, { x: -92, y: -32 },
  { x: -40, y: -66 }, { x: 20, y: -82 }, { x: 62, y: -132 }, { x: 40, y: -194 }, { x: -20, y: -239 },
  { x: -10, y: -304 }, { x: 62, y: -334 }, { x: 140, y: -304 }, { x: 196, y: -240 }, { x: 262, y: -196 },
  { x: 330, y: -146 }, { x: 392, y: -76 }, { x: 424, y: 0 }, { x: 430, y: 82 }, { x: 436, y: 164 },
  { x: 410, y: 246 }, { x: 340, y: 300 }, { x: 300, y: 370 }, { x: 350, y: 430 }, { x: 440, y: 440 }, { x: 560, y: 400 },
];

/** The pass the road takes: the ground cut down to these heights, one a point of ROAD, so nowhere is steeper than a loaded truck climbs. */
const GRADE = [
  58, 62, 66, 68, 66, 60, 55, 50, 46, 46, 49, 54, 62, 71, 81, 89,
  97, 99, 93, 84, 75, 64, 56, 50, 56, 66, 77, 86, 94, 100, 104,
];
const pass = smooth(ROAD.map((p, i) => [p.x, p.y, GRADE[i]!]), 4);
/** The road's line as it is laid, curved between ROAD's points. */
export const LINE = pass.map((p) => ({ x: p[0]!, y: p[1]! }));
export const PASS = pass.map((p) => ({ x: p[0]!, y: p[2]!, z: p[1]! }));
/** The ditches either side of it that take the streams the pass gathers down to the river. They stop short of each crossing. */
export const DITCHES = [[1, 7], [10, 17], [18, 22.5], [23.5, 30]].flatMap(([from, to]) => [-20, 20].map((off) => pass.slice(from! * 4, to! * 4 + 1).map((p, i, line) => {
  const a = line[Math.max(0, i - 1)]!, b = line[Math.min(line.length - 1, i + 1)]!, x = b[0]! - a[0]!, z = b[1]! - a[1]!, l = Math.hypot(x, z);
  return { x: p[0]! - z / l * off, y: p[2]! - 2.5, z: p[1]! + x / l * off };
})));
