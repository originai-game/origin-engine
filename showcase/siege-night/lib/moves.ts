// The captain's moves in 60 Hz ticks: each lands as its clip does
// (content/anim/captain.ts), and what the horde weighs decides how hard.
/** The shield put out at whoever is before it: small harm, and a push that runs on through the ranks. */
export const SHOVE = { land: 9, end: 32, reach: 3.1, cone: 0.15, damage: 17, push: 8.5, lift: 1.4, crush: 90 } as const;
/** The same with all that leaned on it given back, by the share of `full` that had gathered. */
export const HEAVE = { land: 6, end: 42, reach: [3.4, 7], cone: -0.1, damage: [34, 95], push: [9, 18], lift: [2, 5.5], crush: 260 } as const;
/** How many bodies' lean, over how long, fill it; under `least` a release is only a shove. */
export const WEIGHT = { full: 22, least: 4, slack: 3 } as const;
/** Behind the shield through a crowd: what he runs into goes aside. */
export const DASH = { ticks: 26, end: 40, speed: 11.5, reach: 1.7, damage: 10, push: 7.5, lift: 1.8 } as const;
export const THROW = { release: 16, end: 44, range: 17, flight: 38 } as const;
/** The shield stands so much: what presses it, a second, and what an axe or a hammer takes. */
export const SHIELD = { full: 100, regen: 16, rest: 50, press: 0.9, broken: 64, back: 35 } as const;
export const SIGNAL_TICKS = 34;
