// Frame data in 60 Hz ticks. Each active window covers the ticks its weapon
// sweeps the strike's arc; the clip speeds in content/anim put the swing there.
export const ROLL_TICKS = 34;
/** A sign is drawn for this long before it is loosed; the hand then thrusts and comes down for SIGN_LOOSE_TICKS. */
export const SIGN_CAST_TICKS = 14;
export const SIGN_LOOSE_TICKS = 50;
export const MOVES = {
  slash: { startup: 17, active: 11, recovery: 16, damage: 24, volumes: 1, cancelOpen: 30, cancelClose: 44 },
  backslash: { startup: 21, active: 12, recovery: 18, damage: 30, volumes: 1, cancelOpen: 35, cancelClose: 51 },
  heavy: { startup: 42, active: 11, recovery: 24, damage: 48, volumes: 1, cancelOpen: 58, cancelClose: 77 },
} as const;
export const CLEAVE = { startup: 40, active: 7, recovery: 37, damage: 18, volumes: 1 };
export const OVERHEAD = { startup: 60, active: 10, recovery: 28, damage: 26, volumes: 1 };
