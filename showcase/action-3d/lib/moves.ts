// The combat simulation and the clip clock use the same 60 Hz windows.
export const ROLL_TICKS = 34;
export const MOVES = {
  slash: { startup: 17, active: 11, recovery: 16, damage: 24, volumes: 1, cancelOpen: 30, cancelClose: 44 },
  backslash: { startup: 21, active: 12, recovery: 18, damage: 30, volumes: 1, cancelOpen: 35, cancelClose: 51 },
  heavy: { startup: 42, active: 11, recovery: 24, damage: 48, volumes: 1, cancelOpen: 58, cancelClose: 77 },
} as const;
export const CLEAVE = { startup: 40, active: 14, recovery: 30, damage: 18, volumes: 1 };
export const OVERHEAD = { startup: 60, active: 16, recovery: 22, damage: 26, volumes: 1 };

export function seconds(move: typeof CLEAVE): number {
  return (move.startup + move.active + move.recovery) / 60;
}
