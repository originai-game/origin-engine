// The boats' lines, in metres: bow +z, y 0 at the designed waterline. The hull
// that floats and collides is the convex hull of these stations, and the drawn
// model is scaled to the same length, so what floats is what is seen.

/** The rescue boat's overall length. */
export const LENGTH = 14;
/** How far the drawn keel lies under the waterline. */
export const DRAFT = 1;
/** Loaded, in kg. */
export const MASS = 18500;

/** z, half beam at the gunwale, half beam at the chine, and the heights of keel, chine and gunwale. */
export type Station = readonly [z: number, gunwale: number, chine: number, keel: number, chineY: number, top: number];

/** The rescue boat. */
export const LIFEBOAT: readonly Station[] = [
  [-6.6, 1.85, 1.55, -0.55, 0.1, 1.1],
  [-3, 2.05, 1.5, -0.95, -0.2, 1.1],
  [0, 2.15, 1.75, -0.95, -0.2, 1.1],
  [3, 2.05, 1.35, -0.87, -0.2, 1.2],
  [5, 1.75, 0.8, -0.45, 0.2, 1.35],
  [6.2, 1.25, 0.3, 0.15, 0.6, 1.5],
  [7, 0.5, 0.1, 0.9, 1.1, 1.6],
];

/** The trawler, 16 m, wide and deep. */
export const TRAWLER: readonly Station[] = [
  [-7.9, 2.4, 1.3, -1, -0.1, 1.5],
  [-5, 3.3, 2.4, -1.85, -0.9, 1.4],
  [0, 3.5, 2.7, -1.9, -1, 1.4],
  [4, 3.1, 1.9, -1.85, -0.8, 1.7],
  [6.6, 1.9, 0.6, -1.5, 0.2, 2.3],
  [8, 0.3, 0.1, 0.6, 1.4, 2.8],
];
export const TRAWLER_DRAFT = 1.9;

/** The stations' points, x y z each. */
export function hullPoints(stations: readonly Station[]): number[] {
  return stations.flatMap(([z, gunwale, chine, keel, chineY, top]) => [
    0, keel, z, chine, chineY, z, -chine, chineY, z, gunwale, top, z, -gunwale, top, z,
  ]);
}

/** The hull's skin, for the physics mesh: quads between stations, closed at the transom. */
export function hullIndices(stations: readonly Station[]): number[] {
  // Round a station from the keel up its left side, across the deck and down its right.
  const ring = [0, 1, 3, 4, 2];
  const out: number[] = [];
  for (let s = 0; s + 1 < stations.length; s++) {
    for (let i = 0; i < ring.length; i++) {
      const a = s * 5 + ring[i]!, b = s * 5 + ring[(i + 1) % 5]!;
      out.push(a, b, b + 5, a, b + 5, a + 5);
    }
  }
  const last = (stations.length - 1) * 5;
  for (let i = 1; i < 4; i++) {
    out.push(ring[0]!, ring[i + 1]!, ring[i]!, last + ring[0]!, last + ring[i]!, last + ring[i + 1]!);
  }
  return out;
}

/** Where the propellers push (body frame). */
export const PROPELLER = { x: 0, y: -0.65, z: -6 };
