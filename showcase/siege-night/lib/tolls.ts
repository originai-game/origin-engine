// The Three Tolls in ticks from the call: the bell is struck as many times as
// it still can be, and each stroke looses one thing the city has left.
export const TOLLS = {
  recharge: 3000, first: 1900,
  /** From the call to the first stroke, from stroke to stroke, and after the last. */
  call: 62, apart: 118, after: 150,
  /** How fast a stroke crosses the field, in metres a second, and how far. */
  speed: 48, reach: 92,
  /** What each stroke puts back into the captain. */
  heart: 45,
  /** Bolts of the first, and the ticks they are loosed over. */
  bolts: 300, loosing: 30,
  /** Stones of the third, from the ditch up the pass. */
  stones: 9, stoneApart: 8, stoneRadius: 6.4, stoneDamage: 420,
} as const;
/** The ditch of pitch across the pass: how far up it lies, its half length, and a stretch's length. */
export const DITCH = { along: 27, half: 21, stretch: 3, ticks: 450, radius: 2, damage: 26 } as const;
/** How many strokes a bell with this share of itself left still has in it. */
export const strokes = (share: number): number => (share > 0.66 ? 3 : share > 0.33 ? 2 : 1);
