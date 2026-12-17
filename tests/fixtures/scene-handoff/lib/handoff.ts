// What the street's scene and the game share: where things are, and a
// light's turn from the direction it shines.

/** The rotation taking -z (a light's forward) to the unit direction `d`, as [x, y, z, w]. */
export function facing(d: [number, number, number]): [number, number, number, number] {
  const len = Math.hypot(...d);
  const [x, y, z] = d.map((c) => c / len) as [number, number, number];
  // -z × d and 1 + (-z · d), normalised: the shortest arc.
  const q: [number, number, number, number] = [y, -x, 0, 1 - z];
  const n = Math.hypot(...q);
  return q.map((c) => +(c / n).toFixed(6)) as [number, number, number, number];
}

/** The sun's direction: from the west and above, low enough that trees throw long shadows across the road. */
export const SUN: [number, number, number] = [0.62, -0.55, -0.56];
/** The rider's cruising speed, metres a second down -z. */
export const RIDE_SPEED = 11;
/** The rider's capsule: radius and length between the caps' centres. */
export const RIDER = { radius: 0.35, height: 1.1 };
