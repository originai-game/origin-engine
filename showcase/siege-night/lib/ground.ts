// The lie of the land, one function for the cooked terrain and the game: a
// level killing field and bailey, and the pass the horde comes down. The pass
// opens on the field aslant, from the north-west: whoever holds the gate and
// looks at the horde looks along the wall, and has his towers beside him.
// North is -z.

/** The way the pass runs, from before the gate outwards, as a unit vector; and across it, to the right of one going out. */
const OUT = { x: -0.8480481, z: -0.5299192 } as const;
const MOUTH = { x: 0, z: -6 } as const;
/** Half the width of the pass's floor, and where along it the climb begins and ends. */
export const PASS = { half: 24, foot: 58, brow: 104, end: 128 } as const;
/** Where fighting happens the ground is level at y 0. */
export const FIELD = { half: 40, north: -44, south: 72 } as const;
export const TERRAIN = { size: 640, columns: 401 } as const;

/** The point `along` metres up the pass and `across` to the right of its middle. */
export const pass = (along: number, across: number) => ({ x: MOUTH.x + OUT.x * along - OUT.z * across, z: MOUTH.z + OUT.z * along + OUT.x * across });
/** How far up the pass a point lies. */
export const along = (x: number, z: number): number => (x - MOUTH.x) * OUT.x + (z - MOUTH.z) * OUT.z;
const across = (x: number, z: number): number => -(x - MOUTH.x) * OUT.z + (z - MOUTH.z) * OUT.x;
/** How far a point lies outside the field and the pass: 0 and less is open ground. */
export function outside(x: number, z: number): number {
  const box = Math.max(Math.abs(x) - FIELD.half, FIELD.north - z, z - FIELD.south);
  const s = along(x, z);
  return Math.min(box, s < 0 ? 1e3 : Math.abs(across(x, z)) - PASS.half);
}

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
  const s = along(x, z);
  const slope = 5.5 * smooth((s - PASS.foot) / (PASS.brow - PASS.foot));
  // Rock past the open ground's sides, and across the pass far beyond the camp.
  const side = outside(x, z) - 2 - 7 * noise(x / 23 + 5, z / 23);
  const wall = side <= 0 ? 0 : 34 * smooth(side / 26) + 0.42 * Math.max(0, side - 14);
  const far = 95 * smooth((s - 200) / 130);
  const height = Math.max(wall, far);
  const rough = height <= 0 ? 0 : height * (0.45 + 1.1 * ridges(x / 74, z / 74));
  const crumble = s > PASS.foot ? 0.35 * (noise(x / 5, z / 5) - 0.5) * smooth((s - PASS.foot) / 8) : 0;
  return slope + rough + crumble;
}
