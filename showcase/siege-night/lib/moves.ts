// Frame data in 60 Hz ticks. Each active window covers the ticks the blade
// sweeps the strike's arc; the clip speeds in content/anim/captain.ts put it there.
export const ROLL_TICKS = 34;
export const MOVES = {
  slash: { startup: 17, active: 11, recovery: 16, damage: 34, cancelOpen: 30, cancelClose: 44 },
  backslash: { startup: 21, active: 12, recovery: 18, damage: 40, cancelOpen: 35, cancelClose: 51 },
  heavy: { startup: 42, active: 11, recovery: 24, damage: 85, cancelOpen: 58, cancelClose: 77 },
} as const;
/** What each move's sweep covers: metres, the cosine of its half angle, and how it throws. */
export const SWEEPS = {
  slash: { radius: 2.7, cone: 0.1, push: 5, lift: 0 },
  backslash: { radius: 2.8, cone: 0, push: 6, lift: 0 },
  heavy: { radius: 3.4, cone: -0.2, push: 10, lift: 4.2 },
} as const;
/**
 * Cinderfall's cast in seconds of the effect's own clock (og.Vfx.elapsed), and
 * the charged slash's pace through it: the coil, the hold over the blade, the
 * cut (its blade crosses the front at 1.1, content/fx/cinderfall.ts's
 * "strike") and the follow-through, the 0.15 s the world holds included.
 */
export const ULTIMATE = {
  recharge: 1500,
  damage: 260,
  /** The crack's reach ahead of him and to either side. */
  range: 13,
  width: 4.6,
  pace: [{ until: 0.4, scale: 1.5 }, { until: 0.96, scale: 0.12 }, { until: 1.1, scale: 1 }, { until: 2.2, scale: 0.62 }],
} as const;
