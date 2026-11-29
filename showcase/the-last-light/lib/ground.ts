// The coast's macro shape, drawn from layout.ts's numbers over og.procgen's
// noise: the shelf the cliff path runs along, the saddle, the headland the
// lighthouse stands on and the seabed off the cliffs' feet; the sea is
// y = 0. The terrain's recipe (content/terrain/coast.ts) starts from it.
import { procgen } from '@origingame/engine/generate';
import type { NoiseKind } from '@origingame/engine';
import { HEADLAND, SAMPLES, SIZE, coastX } from './layout.ts';

const cell = SIZE / (SAMPLES - 1);
const n = SAMPLES * SAMPLES;

/** Noise at every sample, its features `1 / frequency` metres apart. */
function grid(kind: NoiseKind, frequency: number, octaves: number, seed: number, lacunarity = 2.03): Float32Array {
  const r = procgen.noiseGrid({
    noise: { seed, kind, octaves, frequency, lacunarity },
    width: SAMPLES, height: SAMPLES, x: -SIZE / 2, y: -SIZE / 2, step: cell,
  });
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** The noise the shape reads, at every sample. */
function noises() {
  return {
    wobble: grid('perlin', 0.035, 3, 11),
    edgeNoise: grid('perlin', 0.06, 3, 13),
    blocks: grid('worley', 0.085, 1, 14),
    blocksFine: grid('worley', 0.23, 1, 15),
    hills: grid('perlin', 0.012, 3, 21),
    rolling: grid('perlin', 0.02, 6, 22, 2.1),
    reef: grid('ridged', 0.09, 3, 31, 2.1),
    skirtRock: grid('ridged', 0.2, 3, 32, 2.1),
    face: grid('perlin', 0.05, 2, 33),
    ledgeRock: grid('ridged', 0.13, 4, 34, 2.1),
    strata: grid('perlin', 0.03, 2, 35),
    grain: grid('perlin', 0.7, 3, 36),
  };
}
type Noises = ReturnType<typeof noises>;

const clamp = (v: number, lo: number, hi: number) => Math.min(hi, Math.max(lo, v));
const smooth = (a: number, b: number, v: number) => { const t = clamp((v - a) / (b - a), 0, 1); return t * t * (3 - 2 * t); };
const mix = (a: number, b: number, t: number) => a + (b - a) * t;
const turnC = Math.cos(HEADLAND.turn), turnS = Math.sin(HEADLAND.turn);

/** Metres inland of the waterline (negative: out at sea) at sample i. */
function inland(g: Noises, x: number, z: number, i: number): number {
  // The mainland lies left of its coast line, broken into coves and points.
  const main = coastX(z) + g.wobble[i]! * 8 - x;
  // The headland: an ellipse turned a little, its edge broken the same way.
  const dx = x - HEADLAND.x, dz = z - HEADLAND.z;
  const lx = (dx * turnC + dz * turnS) / HEADLAND.rx, lz = (-dx * turnS + dz * turnC) / HEADLAND.rz;
  const head = (1 + g.edgeNoise[i]! * 0.22 - Math.hypot(lx, lz)) * Math.min(HEADLAND.rx, HEADLAND.rz);
  // A smooth union keeps the neck between them whole.
  const k = 10;
  const h = clamp(0.5 + (main - head) / (2 * k), 0, 1);
  // Buttresses and gullies: the rock stands in blocks a dozen metres
  // across (the distance to the nearest cell's point: worley is 1 - 2·F1).
  const f1 = (v: number) => (1 - v) / 2;
  const cut = (f1(g.blocks[i]!) - 0.45) * 7 + (f1(g.blocksFine[i]!) - 0.45) * 2.2;
  return mix(head, main, h) + k * h * (1 - h) - cut;
}

/** The plateau's height where the land is whole, before the cliffs cut it. */
function plateau(g: Noises, x: number, z: number, i: number): number {
  // The cliff path's shelf, falling gently to the sea on the right and
  // rising to the hill on the left, and the saddle before the headland.
  let h = 19.5 - 0.2 * clamp(x, -30, 14) + 0.05 * Math.max(0, -x - 30);
  h -= 5.5 * Math.exp(-(((z + 42) / 16) ** 2)) * smooth(-45, -5, x);
  // The headland's crown: three level beds stepping down to the point.
  const along = ((x - HEADLAND.x) * turnC + (z - HEADLAND.z) * turnS) / HEADLAND.rx;
  const across = (-(x - HEADLAND.x) * turnS + (z - HEADLAND.z) * turnC) / HEADLAND.rz;
  const crown = 25.5 - 4.5 * smooth(0.4, 0.52, along) - 6 * smooth(0.62, 0.72, along) - 6 * smooth(0.82, 0.92, along) - 1.2 * across * across;
  h = mix(h, crown, smooth(1.35, 0.75, Math.hypot(along, across)));
  // The hills inland, far to the left and behind, and rolling ground.
  h += 26 * smooth(-60, -190, x) * (0.6 + 0.4 * g.hills[i]!);
  return h + g.rolling[i]! * 2.8;
}

function height(g: Noises, x: number, z: number, i: number): number {
  const d = inland(g, x, z, i);
  if (d < 0) {
    // The seabed: a shelf of broken rock off the cliffs' feet, then deep
    // water, so the swell comes in whole and breaks only before the rocks.
    return Math.max(-70, -1.2 + d * 0.22 - 0.011 * d * d) + (g.reef[i]! * 0.5 + 0.5) * 2.2 * smooth(-22, -2, d) - 0.6;
  }
  const top = plateau(g, x, z, i);
  // The cliff: a skirt of wave-cut rock, then a face broken into ledges;
  // towards the path the headland falls in broad ledges where turf holds.
  const skirt = 0.4 + d * 0.5 + (g.skirtRock[i]! * 0.5 + 0.5) * 1.8;
  const broad = smooth(-58, -66, z) * smooth(-14, 0, x) * smooth(70, 40, x);
  const width = 3.2 + g.face[i]! * 1.6 + top * 0.1 + broad * (7 + top * 0.22);
  const t = smooth(2.5, 2.5 + width, d);
  const ledges = ((g.ledgeRock[i]! * 0.5 + 0.5) - 0.45) * 4.5 * Math.sin(Math.PI * t);
  const lip = smooth(2.5 + width, 2.5 + width + 6, d);
  let h = mix(skirt, top - 1.2 * (1 - lip), t ** 0.8) + ledges;
  // Strata: beds a few metres thick, their tops ledges, their fronts sheer.
  const bed = 3.4, lift = g.strata[i]! * 3 + 0.03 * (x + z * 0.4);
  const q = (h + lift) / bed, f = q - Math.floor(q);
  const stepped = (Math.floor(q) + smooth(0.62, 0.98, f)) * bed - lift;
  const s = Math.sin(Math.PI * t);
  return mix(h, stepped, 0.85 * Math.sqrt(s)) + g.grain[i]! * 0.35 * s;
}

/** The heights, row-major from -z, each row from -x. */
export function coastHeights(): Float32Array {
  const g = noises();
  const heights = new Float32Array(n);
  for (let row = 0; row < SAMPLES; row++) {
    const z = row * cell - SIZE / 2;
    for (let col = 0; col < SAMPLES; col++) {
      const i = row * SAMPLES + col;
      heights[i] = height(g, col * cell - SIZE / 2, z, i);
    }
  }
  return heights;
}
