// Shared closed-loop circuit geometry and telemetry helpers for 3D, 2.5D and 2D racing views.
// Coordinate mapping: 3D (x, z) <-> 2D (x, -z) so the West Start/Finish straight runs "up"
// (-Z in 3D, +Y in 2D) and right-hand turns sweep clockwise in all views.
// Layout: West Start/Finish straight -> North Sweeper -> East S-Chicane -> South Hairpin.

export const TOTAL_LAPS = 2;
export const RACER_COUNT = 3;

export const TRACK_HALF_WIDTH = 4.6;
export const CURB_HALF_WIDTH = 4.75;
export const WALL_HALF_WIDTH = 5.5;
export const CIRCUIT_LENGTH_M = 212;

export interface TrackPoint {
  readonly x: number;
  readonly z: number;
}

export interface CircuitSample {
  readonly x: number;
  readonly z: number;
  readonly tx: number;
  readonly tz: number;
  /** Outward unit normal in 3D XZ (left of clockwise tangent). */
  readonly nx: number;
  readonly nz: number;
}

/** 15-point closed Catmull-Rom control loop in 3D XZ (clockwise: West straight goes -Z). */
export const CIRCUIT_CTRL: readonly (readonly [number, number])[] = [
  [-24.0, 0.0], // 0: Start/Finish (heading -Z)
  [-24.0, -14.0], // 1: West straight end
  [-18.0, -27.0], // 2: North sweeper entry
  [-4.0, -33.0], // 3: North sweeper apex (cp-1)
  [12.0, -32.0], // 4: North sweeper exit
  [24.0, -23.0], // 5: East S-chicane entry
  [24.0, -10.0], // 6: S-chicane turning left
  [14.0, 1.0], // 7: S-chicane left apex (cp-2)
  [14.0, 14.0], // 8: S-chicane turning right
  [23.0, 26.0], // 9: S-chicane outer swing
  [20.0, 37.0], // 10: South Hairpin entry
  [8.0, 40.0], // 11: South Hairpin apex (cp-3)
  [-4.0, 35.0], // 12: Hairpin exit
  [-14.0, 26.0], // 13: Final bend
  [-24.0, 14.0], // 14: Launch grid straight
];

function catmullRom(p0: number, p1: number, p2: number, p3: number, t: number): number {
  const t2 = t * t;
  const t3 = t2 * t;
  return (
    0.5 *
    (2 * p1 +
      (-p0 + p2) * t +
      (2 * p0 - 5 * p1 + 4 * p2 - p3) * t2 +
      (-p0 + 3 * p1 - 3 * p2 + p3) * t3)
  );
}

/** Sample `count` evenly parameterized points with unit tangent and outward normal along the circuit. */
export function sampleCircuit(count: number): CircuitSample[] {
  const n = CIRCUIT_CTRL.length;
  const raw: { x: number; z: number }[] = [];
  for (let i = 0; i < count; i++) {
    const u = (i / count) * n;
    const seg = Math.floor(u) % n;
    const t = u - Math.floor(u);
    const p0 = CIRCUIT_CTRL[(seg - 1 + n) % n]!;
    const p1 = CIRCUIT_CTRL[seg]!;
    const p2 = CIRCUIT_CTRL[(seg + 1) % n]!;
    const p3 = CIRCUIT_CTRL[(seg + 2) % n]!;
    raw.push({
      x: catmullRom(p0[0], p1[0], p2[0], p3[0], t),
      z: catmullRom(p0[1], p1[1], p2[1], p3[1], t),
    });
  }
  const out: CircuitSample[] = [];
  for (let i = 0; i < count; i++) {
    const prev = raw[(i - 1 + count) % count]!;
    const cur = raw[i]!;
    const next = raw[(i + 1) % count]!;
    const dx = next.x - prev.x;
    const dz = next.z - prev.z;
    const len = Math.hypot(dx, dz) || 1;
    const tx = dx / len;
    const tz = dz / len;
    // Outward normal (left of clockwise tangent in XZ).
    out.push({ x: cur.x, z: cur.z, tx, tz, nx: tz, nz: -tx });
  }
  return out;
}

/** Ordered checkpoint centers in 3D XZ (in 2D: y = -z). */
export const CHECKPOINTS: readonly TrackPoint[] = [
  { x: -24, z: 0 }, // cp-0: Start / Finish line
  { x: -4, z: -33 }, // cp-1: Sector 1 (North Sweeper)
  { x: 14, z: 1 }, // cp-2: Sector 2 (East S-Chicane)
  { x: 8, z: 40 }, // cp-3: Sector 3 (South Hairpin)
];

/** Track turbo boost pad centers in 3D XZ (in 2D: y = -z). */
export const BOOST_PADS: readonly TrackPoint[] = [
  { x: -24.4, z: -7.0 }, // boost-0: West straight launch pad
  { x: 14.0, z: 14.0 }, // boost-1: East S-chicane exit pad
];

/** Minimap projection from 3D (x, z) into RacingTrackMap's 260 x 220 SVG box. */
export function toMapPoint(x: number, z: number): { x: number; y: number } {
  // Circuit spans x in [-25, 26], z in [-34, 41]; center ~(0.5, 3.0), scale 2.25 px/m.
  return {
    x: 130 + (x - 0.5) * 2.25,
    y: 110 + (z - 3.0) * 2.25,
  };
}

const MAP_SAMPLES = sampleCircuit(36).map((s) => toMapPoint(s.x, s.z));

/** Precomputed closed circuit centerline SVG path in RacingTrackMap's 260 x 220 box. */
export const TRACK_MAP_PATH = (() => {
  const f = (n: number) => n.toFixed(1);
  const parts: string[] = [];
  for (let i = 0; i < MAP_SAMPLES.length; i++) {
    const p = MAP_SAMPLES[i]!;
    parts.push(`${i === 0 ? "M" : "L"}${f(p.x)} ${f(p.y)}`);
  }
  parts.push("Z");
  return parts.join(" ");
})();

/** Build an SVG path for the driven portion of the current lap (`lapFraction` in [0, 1]). */
export function buildDrivenMapPath(lapFraction: number): string {
  const count = Math.floor(Math.max(0, Math.min(1, lapFraction)) * MAP_SAMPLES.length);
  if (count < 2) return "";
  const f = (n: number) => n.toFixed(1);
  const parts: string[] = [];
  for (let i = 0; i <= count && i < MAP_SAMPLES.length; i++) {
    const p = MAP_SAMPLES[i]!;
    parts.push(`${i === 0 ? "M" : "L"}${f(p.x)} ${f(p.y)}`);
  }
  return parts.join(" ");
}

export const TRACK_MAP_START = toMapPoint(-24, 0);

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

/** Deterministic gap formatter (+1.24s / -0.85s). */
export function formatGap(seconds: number, ahead = false): string {
  if (Math.abs(seconds) <= 0.02) return "";
  const sign = ahead ? "-" : "+";
  return `${sign}${Math.abs(seconds).toFixed(2)}s`;
}
