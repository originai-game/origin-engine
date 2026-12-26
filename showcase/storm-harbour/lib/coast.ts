// The coast the harbour lies in, as heights over the sea: world metres, the
// open sea to +z. The cook samples it for the terrain; the game reads the same
// places for the lighthouse, the quays and the channel.

export const COAST = {
  /** The terrain's extent and where its middle stands (world z). */
  size: 1024,
  middle: -430,
  samples: 513,
} as const;

/** The lighthouse's rock, east of the mouth. */
export const LIGHTHOUSE = { x: 150, z: -52, height: 15 } as const;
/** The middle of the harbour mouth, between the breakwaters' heads. */
export const MOUTH = { x: 0, z: -48, half: 34 } as const;
/** Where the boat lies at her berth, and the quay beside it. */
export const BERTH = { x: 10, z: -262 } as const;

const clamp01 = (v: number) => Math.max(0, Math.min(1, v));
const smooth = (a: number, b: number, v: number) => { const t = clamp01((v - a) / (b - a)); return t * t * (3 - 2 * t); };

function hash(x: number, z: number): number {
  let h = Math.imul(x | 0, 374761393) + Math.imul(z | 0, 668265263);
  h = Math.imul(h ^ (h >>> 13), 1274126177);
  return ((h ^ (h >>> 16)) >>> 0) / 4294967296;
}
function noise(x: number, z: number): number {
  const ix = Math.floor(x), iz = Math.floor(z), fx = x - ix, fz = z - iz;
  const u = fx * fx * (3 - 2 * fx), w = fz * fz * (3 - 2 * fz);
  const a = hash(ix, iz), b = hash(ix + 1, iz), c = hash(ix, iz + 1), d = hash(ix + 1, iz + 1);
  return (a + (b - a) * u) * (1 - w) + (c + (d - c) * u) * w;
}
function fbm(x: number, z: number, octaves: number): number {
  let sum = 0, gain = 0.5;
  for (let o = 0; o < octaves; o++) { sum += (noise(x, z) - 0.5) * gain; x = x * 2.03 + 17; z = z * 2.03 + 5; gain *= 0.5; }
  return sum * 2;
}

/** The distance from a point to a segment. */
function reach(x: number, z: number, ax: number, az: number, bx: number, bz: number): number {
  const dx = bx - ax, dz = bz - az, t = clamp01(((x - ax) * dx + (z - az) * dz) / (dx * dx + dz * dz));
  return Math.hypot(x - ax - dx * t, z - az - dz * t);
}

/** The ground's height over the sea at a world point. */
export function coastHeight(x: number, z: number): number {
  const rough = fbm(x * 0.021, z * 0.021, 5);
  const shoreline = -150 + 42 * Math.sin(x * 0.011 + 0.6) + 24 * fbm(x * 0.013, 3.1, 3);
  // How far inland, in metres: below 0 out at sea.
  let inland = shoreline - z + rough * 26;
  // The bay runs back between the headlands.
  const bay = Math.max(Math.abs(x) - 78 - rough * 10, -(z + 318) - rough * 8);
  if (z < shoreline + 60) inland = Math.min(inland, bay);
  // Headlands to either side of the mouth.
  const east = 62 - Math.hypot((x - LIGHTHOUSE.x) * 0.8, z - LIGHTHOUSE.z + 22) + rough * 22;
  const west = 54 - Math.hypot((x + 172) * 0.7, z + 78) + rough * 24;
  inland = Math.max(inland, east, west);
  let h = inland < 0
    ? Math.max(-34, inland * 0.16 - 1.2 * smooth(0, 12, -inland))
    : 13 * smooth(0, 14, inland) + 34 * smooth(60, 420, inland) + rough * 9 * smooth(6, 50, inland);
  // The light stands on ground made level for it.
  const pad = smooth(17, 9, Math.hypot(x - LIGHTHOUSE.x, z - LIGHTHOUSE.z));
  h += (LIGHTHOUSE.height - h) * pad;
  // The village's shelf round the head of the bay.
  const shelf = smooth(0, 6, bay) * smooth(46, 26, bay) * smooth(-150, -190, z);
  h += (3.4 - h) * shelf;
  // The breakwaters: rubble mounds with a level crest.
  const arm = Math.min(reach(x, z, 104, -84, 36, -50), reach(x, z, -126, -96, -36, -52));
  const mound = 3.6 - Math.max(0, arm - 3.2) * 0.72 + rough * 0.8;
  return Math.max(h, mound);
}
