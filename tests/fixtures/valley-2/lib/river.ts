/** The valley's own terrain, metres along a side; the far mountains take over past it. */
export const VALLEY = 768;
/** The river's line: x at z. */
export const riverX = (z: number) => 40 * Math.sin(z / 92 + 0.6) + 17 * Math.sin(z / 37 + 2.1) + 5 * Math.sin(z / 15.5);
