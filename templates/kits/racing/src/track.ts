// Shared closed-loop circuit geometry and telemetry helpers for 3D, 2.5D and 2D racing views.
// Coordinate mapping: 3D (x, z) <-> 2D (x, -z) so the West Start/Finish straight runs "up"
// (-Z in 3D, +Y in 2D) and right-hand turns sweep clockwise in all views.

export const TOTAL_LAPS = 2;
export const RACER_COUNT = 3;

export const STRAIGHT_HALF = 10;
export const CENTER_RADIUS = 14;
export const TRACK_HALF_WIDTH = 4.6;
export const INNER_RADIUS = CENTER_RADIUS - TRACK_HALF_WIDTH; // 9.4 m
export const OUTER_RADIUS = CENTER_RADIUS + TRACK_HALF_WIDTH; // 18.6 m

export interface TrackPoint {
  readonly x: number;
  readonly z: number;
}

/** Ordered checkpoint centers in 3D XZ (in 2D: y = -z). */
export const CHECKPOINTS: readonly TrackPoint[] = [
  { x: -CENTER_RADIUS, z: 0 }, // cp-0: Start / Finish line
  { x: 0, z: -(STRAIGHT_HALF + CENTER_RADIUS) }, // cp-1: Sector 1 (North Apex)
  { x: CENTER_RADIUS, z: 0 }, // cp-2: Sector 2 (East Backstretch)
  { x: 0, z: STRAIGHT_HALF + CENTER_RADIUS }, // cp-3: Sector 3 (South Apex)
];

/** Track turbo boost pad centers in 3D XZ (in 2D: y = -z). */
export const BOOST_PADS: readonly TrackPoint[] = [
  { x: -CENTER_RADIUS - 1.2, z: -5.5 }, // boost-0: West straight launch pad
  { x: CENTER_RADIUS, z: 0 }, // boost-1: East backstretch surge pad
];

/** Minimap projection from 3D (x, z) into RacingTrackMap's 260 x 220 SVG box. */
export function toMapPoint(x: number, z: number): { x: number; y: number } {
  // Track spans x in [-18.6, 18.6], z in [-28.6, 28.6].
  // Scale uniformly (3.2 px/m) centered at (130, 110).
  return {
    x: 130 + x * 3.2,
    y: 110 + z * 3.2,
  };
}

/** Precomputed closed stadium centerline SVG path in RacingTrackMap's 260 x 220 box. */
export const TRACK_MAP_PATH = (() => {
  const r = CENTER_RADIUS * 3.2; // 44.8
  const xL = 130 - r; // 85.2
  const xR = 130 + r; // 174.8
  const yTop = 110 - STRAIGHT_HALF * 3.2; // 78
  const yBot = 110 + STRAIGHT_HALF * 3.2; // 142
  const k = r * 0.552285;
  const f = (n: number) => n.toFixed(1);
  return [
    `M${f(xL)} ${f(110)}`,
    `L${f(xL)} ${f(yTop)}`,
    `C${f(xL)} ${f(yTop - k)} ${f(130 - k)} ${f(yTop - r)} ${f(130)} ${f(yTop - r)}`,
    `C${f(130 + k)} ${f(yTop - r)} ${f(xR)} ${f(yTop - k)} ${f(xR)} ${f(yTop)}`,
    `L${f(xR)} ${f(yBot)}`,
    `C${f(xR)} ${f(yBot + k)} ${f(130 + k)} ${f(yBot + r)} ${f(130)} ${f(yBot + r)}`,
    `C${f(130 - k)} ${f(yBot + r)} ${f(xL)} ${f(yBot + k)} ${f(xL)} ${f(yBot)}`,
    "Z",
  ].join(" ");
})();

export const TRACK_MAP_START = toMapPoint(-CENTER_RADIUS, 0);

/** Deterministic mm:ss.cc lap time formatter. */
export function formatRaceTime(seconds: number): string {
  if (!(seconds > 0)) return "";
  const totalCs = Math.floor(seconds * 100 + 0.0001);
  const mins = Math.floor(totalCs / 6000);
  const secs = Math.floor((totalCs % 6000) / 100);
  const cs = totalCs % 100;
  const sStr = secs < 10 ? `0${secs}` : `${secs}`;
  const cStr = cs < 10 ? `0${cs}` : `${cs}`;
  return `${mins}:${sStr}.${cStr}`;
}

/** Deterministic gap formatter (+1.24s). */
export function formatGap(seconds: number): string {
  if (seconds <= 0.02) return "";
  return `+${seconds.toFixed(2)}s`;
}
