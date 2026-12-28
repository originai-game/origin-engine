// The lie of the valley, shared by the cook (content/terrain) and the game: the
// stream, the village's shelf east of it, the terraced fields west of it and the
// wooded slopes round them. Metres about the terrain's centre, z falling downstream.

export const SIZE = 640;
export const COLUMNS = 641;

const clamp = (v: number, a = 0, b = 1) => Math.min(b, Math.max(a, v));
const smooth = (a: number, b: number, v: number) => { const t = clamp((v - a) / (b - a)); return t * t * (3 - 2 * t); };
const mix = (a: number, b: number, t: number) => a + (b - a) * t;

const hash = (x: number, y: number) => { const s = Math.sin(x * 127.1 + y * 311.7) * 43758.5453; return s - Math.floor(s); };
export const noise = (x: number, y: number) => {
  const i = Math.floor(x), j = Math.floor(y), u = x - i, v = y - j;
  const a = u * u * u * (u * (u * 6 - 15) + 10), b = v * v * v * (v * (v * 6 - 15) + 10);
  return mix(mix(hash(i, j), hash(i + 1, j), a), mix(hash(i, j + 1), hash(i + 1, j + 1), a), b) * 2 - 1;
};
const fbm = (x: number, y: number, octaves: number) => {
  let sum = 0, amp = 1, total = 0;
  for (let o = 0; o < octaves; o++) { sum += amp * noise(x + o * 17.3, y - o * 9.1); total += amp; amp *= 0.5; const nx = x * 1.6 - y * 1.2; y = x * 1.2 + y * 1.6; x = nx; }
  return sum / total;
};
const ridged = (x: number, y: number, octaves: number) => {
  let sum = 0, amp = 1, total = 0;
  for (let o = 0; o < octaves; o++) { const n = 1 - Math.abs(noise(x + o * 13.7, y + o * 5.3)); sum += amp * n * n; total += amp; amp *= 0.48; const nx = x * 1.6 - y * 1.2; y = x * 1.2 + y * 1.6; x = nx; }
  return sum / total;
};

export const streamX = (z: number) => -8 + 10 * Math.sin(z / 55) + 26 * smooth(-110, -300, z) + 14 * smooth(140, 300, z);
export const streamY = (z: number) => 0.05 * (320 - z) + 10 * smooth(-150, -320, z);
/** The lane along the east bank. */
export const laneX = (z: number) => streamX(z) + 15;

/** A house: where the middle of its front wall's ground stands, which way it looks (degrees from +Z towards +X), and its size. */
export interface Lot { id: string; x: number; z: number; yaw: number; w: number; d: number; model: string; yard: number }
export const LOTS: Lot[] = [
  { id: "h1", x: 21, z: 42, yaw: -72, w: 12.6, d: 7.2, model: "house-a", yard: 4.4 },
  { id: "h2", x: 18.5, z: 15, yaw: -92, w: 11, d: 7, model: "house-b", yard: 4.4 },
  { id: "h3", x: 14, z: -11, yaw: -84, w: 12.6, d: 7.2, model: "house-c", yard: 4.4 },
  { id: "h4", x: 9.5, z: -38, yaw: -74, w: 10, d: 6.6, model: "house-d", yard: 4.4 },
  { id: "h5", x: 43, z: 34, yaw: -80, w: 11, d: 7, model: "house-b", yard: 4.4 },
  { id: "h6", x: 41, z: 4, yaw: -94, w: 12.6, d: 7.2, model: "house-a", yard: 4.4 },
  { id: "h7", x: 37, z: -24, yaw: -78, w: 10, d: 6.6, model: "house-d", yard: 4.4 },
  { id: "h8", x: 62, z: 18, yaw: -86, w: 10, d: 6.6, model: "house-d", yard: 4.4 },
  { id: "h9", x: 60, z: -12, yaw: -82, w: 12.6, d: 7.2, model: "house-c", yard: 4.4 },
  { id: "h10", x: 31, z: -53, yaw: -66, w: 11, d: 7, model: "house-b", yard: 4.4 },
  { id: "h11", x: -30, z: 26, yaw: 98, w: 10, d: 6.6, model: "house-d", yard: 4.4 },
];

/** Kitchen gardens: beds of cabbages in rows inside a bamboo fence, as lots are written, x and z their middle. */
export const GARDENS = [
  { x: 8.8, z: 52, yaw: -8, w: 5.6, d: 10 }, { x: 30, z: 57.5, yaw: 16, w: 11, d: 8 }, { x: 24.5, z: -66, yaw: 22, w: 10, d: 8 }, { x: -19.5, z: 44, yaw: 6, w: 8, d: 10 },
];
export const gardenPoint = (g: { x: number; z: number; yaw: number }, u: number, v: number) => { const a = g.yaw * Math.PI / 180; return { x: g.x + u * Math.cos(a) + v * Math.sin(a), z: g.z - u * Math.sin(a) + v * Math.cos(a) }; };
export const inGarden = (x: number, z: number, grow = 0) => GARDENS.some((g) => { const a = g.yaw * Math.PI / 180, dx = x - g.x, dz = z - g.z; return Math.abs(dx * Math.cos(a) - dz * Math.sin(a)) < g.w / 2 + grow && Math.abs(dx * Math.sin(a) + dz * Math.cos(a)) < g.d / 2 + grow; });

/** The ground before houses, roads and terraces were cut into it. */
const slopes = (x: number, z: number) => {
  const north = smooth(-110, -290, z), d = (x - streamX(z)) * (1 + 0.45 * north);
  const wander = 9 * noise(x / 60, z / 60) + 4 * noise(x / 23 + 7, z / 23);
  const base = streamY(z);
  const bank = 1.6 * smooth(2.5, 11, Math.abs(d)) + 0.1 * Math.min(6, Math.abs(d));
  if (d >= 0) {
    const e = Math.max(0, d - 12), far = Math.max(0, d + wander - 82);
    return base + bank + e * 0.12 + 0.46 * far * far / (far + 34);
  }
  const w = -d, e = Math.max(0, w - 16), far = Math.max(0, w + wander - 118);
  return base + bank + 0.27 * e * e / (e + 9) + 0.24 * far * far / (far + 40);
};

/** How much a place belongs to the wild slopes: 0 in the village and the fields, 1 on the mountain. */
export const wild = (x: number, z: number) => {
  const north = smooth(-110, -290, z), d = (x - streamX(z)) * (1 + 0.45 * north);
  return Math.max(d >= 0 ? smooth(78, 140, d) : smooth(118, 175, -d), 0.7 * north * smooth(8, 40, Math.abs(d)));
};

const STEP = 1.5;
/** The terraced fields: 0 outside, 1 well inside. */
export const fields = (x: number, z: number) => {
  const w = streamX(z) - x + 5 * noise(x / 34, z / 34);
  return smooth(19, 23, w) * smooth(124, 112, w) * smooth(-132, -118, z + 9 * noise(x / 27, 3)) * smooth(112, 98, z + 9 * noise(x / 27, 9));
};
const soft = (x: number, z: number) => slopes(x, z) + 1.6 * noise(x / 38 + 3, z / 38);
export interface Tread { id: number; along: number }
/** Which terrace a place is on, and how far across its tread (0 at its lip's foot, 1 at the next wall); null off the fields or in a wall. */
export const tread = (x: number, z: number): Tread | null => {
  if (fields(x, z) < 0.9) return null;
  const t = soft(x, z) / STEP, id = Math.floor(t), along = (t - id) / 0.68;
  return along > 1 ? null : { id, along };
};

/** What a terrace bears this autumn, by family plot: strips up the hillside, each in a lower and an upper half. */
export type Crop = "rice" | "stubble" | "greens";
const STRIPS = [-117, -96, -66, -40, -14, 12, 36, 62, 99];
const SOWN: [Crop, Crop][] = [["rice", "rice"], ["stubble", "rice"], ["rice", "rice"], ["rice", "stubble"], ["greens", "rice"], ["rice", "rice"], ["stubble", "rice"], ["rice", "greens"]];
export const crop = (x: number, z: number): Crop | null => {
  const t = tread(x, z);
  if (!t || t.along < 0.06) return null;
  const strip = STRIPS.findIndex((edge) => z < edge) - 1;
  return SOWN[Math.max(0, strip)]![streamX(z) - x < 64 ? 0 : 1];
};
/** The family plots' outlines and what they bear. */
export const HOLDINGS = SOWN.flatMap((pair, i) => pair.map((bears, half) => {
  const a = STRIPS[i]!, b = STRIPS[i + 1]!, [near, far] = half ? [64, 114] : [21, 64], zs = [0, 0.25, 0.5, 0.75, 1].map((t) => a + (b - a) * t);
  return { bears, points: [...zs.map((z) => ({ x: streamX(z) - near!, y: z })), ...zs.reverse().map((z) => ({ x: streamX(z) - far!, y: z }))] };
}));

const lotFrame = (lot: Lot, x: number, z: number) => {
  const a = lot.yaw * Math.PI / 180, dx = x - lot.x, dz = z - lot.z;
  return { side: dx * Math.cos(a) - dz * Math.sin(a), out: dx * Math.sin(a) + dz * Math.cos(a) };
};
/** Metres outside a lot's levelled ground: house, eaves and yard. */
export const offLot = (lot: Lot, x: number, z: number, grow = 0) => {
  const { side, out } = lotFrame(lot, x, z);
  const s = Math.abs(side) - lot.w / 2 - 1.4 - grow, o = Math.max(out - lot.yard, -out - lot.d - 1.3) - grow;
  return s <= 0 && o <= 0 ? Math.max(s, o) : Math.hypot(Math.max(0, s), Math.max(0, o));
};
export const lotY = (lot: Lot) => {
  const a = lot.yaw * Math.PI / 180;
  return slopes(lot.x - 1 * Math.sin(a), lot.z - 1 * Math.cos(a)) + 0.15;
};
/** A point of a lot, from the middle of its front: metres to its right (seen from inside looking out: +x of the model) and out. */
export const lotPoint = (lot: Lot, side: number, out: number) => {
  const a = lot.yaw * Math.PI / 180;
  return { x: lot.x + side * Math.cos(a) + out * Math.sin(a), z: lot.z - side * Math.sin(a) + out * Math.cos(a) };
};

export const height = (x: number, z: number) => {
  let h = slopes(x, z);
  const m = wild(x, z);
  if (m > 0) h += m * (30 * (ridged(x / 150 + 5, z / 150 + 2, 5) - 0.42) + 5 * fbm(x / 34, z / 34, 4));
  h += (1 - m) * 0.35 * fbm(x / 13, z / 13, 3) * smooth(4, 14, Math.abs(x - streamX(z)));
  const f = fields(x, z);
  if (f > 0) {
    const t = soft(x, z) / STEP, k = Math.floor(t), a = t - k;
    // A tread nearly level, a low bund at its lip, then the wall.
    const bund = 0.16 * smooth(0.1, 0, a);
    h = mix(h, STEP * (k + 0.05 * Math.min(a / 0.68, 1) + bund / STEP + 0.95 * smooth(0.68, 1, a)), f);
  }
  for (const lot of LOTS) {
    const off = offLot(lot, x, z);
    if (off < 3) { const run = offLot({ ...lot, yard: 40 }, x, z) < 0 ? 1.1 : 3; h = mix(lotY(lot), h, smooth(0, run, off)); }
  }
  return h;
};

/** The woods' edge on either side, down the valley: what lies beyond is forest floor. */
export const edges = () => {
  const east: P[] = [], west: P[] = [];
  for (let z = -SIZE / 2; z <= SIZE / 2; z += 16) {
    let e = 0, w = 0; const x = streamX(z);
    for (let d = 0; d < 170; d += 2) { if (wild(x + d, z) < 0.28) e = d; if (wild(x - d, z) < 0.35 || fields(x - d, z) > 0.1) w = d; }
    const wander = 7 * Math.sin(z / 19) + 5 * Math.sin(z / 7.3 + 1);
    east.push({ x: x + Math.max(9, Math.min(e, z > 90 ? 58 : 200) + wander), y: z }); west.push({ x: x - Math.max(9, w + wander), y: z });
  }
  return { east, west };
};

export type P = { x: number; y: number };
const lane = Array.from({ length: 33 }, (_, i) => { const z = 312 - i * 14; return { x: laneX(z) + (z > 90 ? 6 * smooth(90, 200, z) : 0), y: z }; });
export const PATHS: P[][] = [
  lane,
  // Up between the first houses and along the second row.
  [{ x: laneX(28), y: 28 }, { x: 20, y: 28.5 }, { x: 30, y: 24 }, { x: 33.2, y: 12 }, { x: 32, y: -6 }, { x: 28, y: -24 }, { x: 22, y: -42 }, { x: 14, y: -60 }, { x: laneX(-76), y: -76 }],
  // Up to the third row.
  [{ x: 33.2, y: 17 }, { x: 42, y: 19.5 }, { x: 52.5, y: 16 }, { x: 53, y: 2 }, { x: 52, y: -16 }, { x: 47, y: -34 }, { x: 36, y: -42 }, { x: 24, y: -40 }],
  // Over the bridge and up through the fields.
  [{ x: laneX(4), y: 4 }, { x: streamX(4) + 6, y: 4 }, { x: streamX(4) - 10, y: 4 }, { x: -24, y: 7 }, { x: -36, y: 8 }, { x: -52, y: -6 }, { x: -66, y: -26 }, { x: -86, y: -40 }, { x: -108, y: -66 }, { x: -134, y: -84 }],
];
export function must<T>(result: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!result.ok) throw new Error(result.reason);
  return result.value;
}
