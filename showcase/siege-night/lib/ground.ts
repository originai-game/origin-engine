// The lie of the land, one function for the cooked terrain and the game: a
// level killing field and bailey, a slope the horde comes down, and the pass's
// walls closing in on either side. North is -z.

/** Where fighting happens the ground is level at y 0: half the width, and from the horde's slope to the keep. */
export const FIELD = { half: 40, north: -62, south: 40 } as const;
export const TERRAIN = { size: 640, columns: 401 } as const;

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const smooth = (t: number) => { const c = clamp(t, 0, 1); return c * c * (3 - 2 * c); };

/** A cheap repeatable value noise in 0..1. */
function hash(x: number, z: number): number {
  let h = (Math.imul(x, 374761393) + Math.imul(z, 668265263)) | 0;
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}
function noise(x: number, z: number): number {
  const ix = Math.floor(x), iz = Math.floor(z), u = smooth(x - ix), v = smooth(z - iz);
  const a = hash(ix, iz), b = hash(ix + 1, iz), c = hash(ix, iz + 1), d = hash(ix + 1, iz + 1);
  return a + (b - a) * u + (c - a) * v + (a - b - c + d) * u * v;
}
function ridges(x: number, z: number): number {
  let sum = 0, amp = 0.5, f = 1;
  for (let i = 0; i < 5; i++) {
    sum += amp * (1 - Math.abs(2 * noise(x * f + i * 17.3, z * f - i * 9.1) - 1));
    amp *= 0.5;
    f *= 2.03;
  }
  return sum;
}

/** The ground's height at (x, z), in metres. */
export function groundHeight(x: number, z: number): number {
  // The slope the horde comes down, level again where its camp stands.
  const slope = 5.5 * smooth((FIELD.north - z) / 46);
  // The pass: rock walls past the field's sides, falling back to a valley far north.
  const side = Math.abs(x) - FIELD.half - 2 - 10 * smooth((FIELD.north - z) / 60) - 8 * noise(z / 23, x > 0 ? 3 : 11);
  const wall = side <= 0 ? 0 : 34 * smooth(side / 26) + 0.42 * Math.max(0, side - 14);
  const behind = 60 * smooth((z - 78) / 70) + 0.3 * Math.max(0, z - 120);
  const far = 95 * smooth((-z - 170) / 130);
  const height = Math.max(wall, behind, far);
  const rough = height <= 0 ? 0 : height * (0.45 + 1.1 * ridges(x / 74, z / 74));
  const crumble = z < FIELD.north ? 0.35 * (noise(x / 5, z / 5) - 0.5) * smooth((FIELD.north - z) / 8) : 0;
  return slope + rough + crumble;
}
