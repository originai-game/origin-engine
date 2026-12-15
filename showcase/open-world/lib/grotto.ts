import type { TerrainDesc, TerrainEditOp, TerrainVolume, TerrainVolumeDesc } from "@origingame/engine";
import * as ustica from "./ustica.ts";

export const ISLAND_SIZE = 320;
// One metre per sample resolves the filter's smallest 5 m branches.
export const ISLAND_SAMPLES = (ustica.columns - 1) * 2 + 1;
export const SEA_LEVEL = 2;

/** The deepest the seabed lies under the sea, and how fast it falls away from the shore (metres a sample). */
const SEABED_DEPTH = 14;
const SEABED_FALL = 1.4;

/**
 * The island's heights before its stages: Ustica, the real island north of Sicily (lib/ustica.ts: real elevation at
 * 1:14.4, its heights at 1:5.9), standing on this sea. The data has no seabed (its sea is 0 m to the box's edges),
 * so the seabed here is made: it falls away from the nearest shore to SEABED_DEPTH.
 */
export function islandHeights(): Float32Array {
  const n = ustica.columns;
  const out = new Float32Array(n * n);
  // Samples from the nearest land, breadth first from every shore at once.
  const far = new Int32Array(n * n).fill(-1);
  const queue = new Int32Array(n * n);
  let tail = 0;
  for (let i = 0; i < out.length; i++) {
    if (ustica.heights[i]! <= 0.05) continue;
    out[i] = ustica.heights[i]! + SEA_LEVEL;
    far[i] = 0;
    queue[tail++] = i;
  }
  for (let head = 0; head < tail; head++) {
    const i = queue[head]!;
    const [c, r] = [i % n, Math.floor(i / n)];
    for (const [dc, dr] of [[1, 0], [-1, 0], [0, 1], [0, -1]] as const) {
      const [x, z] = [c + dc, r + dr];
      if (x < 0 || z < 0 || x >= n || z >= n || far[z * n + x] !== -1) continue;
      far[z * n + x] = far[i]! + 1;
      out[z * n + x] = SEA_LEVEL - Math.min(SEABED_DEPTH, 0.4 + SEABED_FALL * far[i]!);
      queue[tail++] = z * n + x;
    }
  }
  // Subdivide the DEM with a quadratic B-spline so the slope driving the
  // filter turns continuously. Lift only the spine above the settled bench.
  const fine = new Float32Array(ISLAND_SAMPLES * ISLAND_SAMPLES);
  const subdivide = (i: number, at: (j: number) => number) => {
    const j = i >> 1;
    return i % 2 ? (at(j) + at(j + 1)) / 2 : (at(Math.max(0, j - 1)) + 6 * at(j) + at(Math.min(n - 1, j + 1))) / 8;
  };
  for (let r = 0; r < ISLAND_SAMPLES; r++) {
    for (let c = 0; c < ISLAND_SAMPLES; c++) {
      const h = subdivide(r, (z) => subdivide(c, (x) => out[z * n + x]!));
      const lift = Math.max(0, h - 23);
      fine[r * ISLAND_SAMPLES + c] = h + lift * lift * 0.05;
    }
  }
  return fine;
}

/** The stages laid over islandHeights(): the cook and the game run the same description (og.procgen.heightmap with those heights). */
export const ISLAND_DESC: TerrainDesc = {
  size: { x: ISLAND_SIZE, y: ISLAND_SIZE },
  columns: ISLAND_SAMPLES,
  rows: ISLAND_SAMPLES,
  seed: 42,
  sea: SEA_LEVEL,
  stages: [
    // Broad ravines turn the gradient before the finer tributaries follow it.
    { kind: "gullies", wavelength: 32, strength: 0.09, octaves: 2, fadeBottom: 25, fadeTop: 41 },
    { kind: "gullies", wavelength: 20, strength: 0.13, octaves: 3, fadeBottom: 20, fadeTop: 33 },
    { kind: "shore", width: 4 },
    { kind: "water", source: 12000, width: 2.5, maxWidth: 10, depth: 0.5, maxDepth: 2, bank: 3 },
    {
      kind: "roads",
      // The island compresses the horizontal distances 2.44 times as much as
      // the elevations. An 8% climb here becomes a 20% hillside lane.
      cost: { grade: 0.2, turnCost: 18 },
      points: [
        { x: -55, y: -40 },
        { x: 48, y: -35 },
        { x: 10, y: 55 },
      ],
      sites: {
        count: 3,
        spacing: 55,
        least: 0.08,
        slope: { min: 0, max: 18, fade: 8 },
        height: { min: 7, max: 21, fade: 2 },
        water: { min: 0, max: 300, fade: 120 },
      },
      // A crowned carriageway, gravel verges falling to the ground the section grades under it, then a shoulder of that ground.
      section: {
        clearance: 0,
        cutSlope: 1,
        fillSlope: 1.5,
        parts: [
          { name: "carriageway", width: 2.5, top: { x: 0.07, y: 0.05 }, layer: 2 },
          { name: "verge", width: 1.1, top: { x: 0.05, y: -0.05 }, layer: 2 },
          { name: "shoulder", width: 0.9, top: { x: -0.05, y: -0.05 } },
        ],
      },
    },
    // The plots keep their slope: the ground above each one's mean is cut down to it, and a house stands on a stone plinth over its cut.
    // Leave room for the 4.5 m road half-section and the 6 m bank blending the pad back into the hillside.
    { kind: "plots", seed: 7, radius: 36, minWidth: 11, maxWidth: 16, minDepth: 15, maxDepth: 22, setback: 12, gap: 3, slope: 12, level: false, layer: 2, foundation: 1 },
    { kind: "cliffs", slope: 70, height: 16, step: 0.85, relief: 0.86, bed: 2.3, hard: 0.55, joint: 4, batter: 6, talus: 0.28, layer: 1, apron: 1 },
    {
      kind: "materials",
      breakup: { wavelength: 24 },
      rules: [
        { layer: 0, bands: [{ input: "height", min: 3.5, max: 120, fade: 2 }, { input: "slope", max: 32, fade: 6, breakup: 4 }] },
        { layer: 1, bands: [{ input: "slope", min: 32, max: 90, fade: 6, breakup: 4 }] },
        { layer: 1, weight: 3, bands: [{ input: "ridge", min: 0.42, fade: 0.36 }] },
        { layer: 1, bands: [{ input: "height", min: 46, fade: 15, breakup: 5 }] },
        { layer: 2, weight: 1.6, bands: [{ input: "drainage", min: 0.65, fade: 0.43 }, { input: "slope", max: 45, fade: 19 }] },
        { layer: 2, bands: [{ input: "height", min: -40, max: 4.2, fade: 1.5, breakup: 1 }] },
      ],
    },
  ],
};

/** The sea-grotto: a tunnel from the southern headland's shore into a chamber under the downs, a blowhole down into it and a sea arch in the surf west of it. */
export const GROTTO_MOUTH = { x: -32, z: 128 };
/** The chamber, at its floor. */
export const GROTTO_CHAMBER = { x: -36, y: 2, z: 104 };
export const GROTTO_BLOWHOLE = { x: -38, z: 106 };

export const GROTTO_VOLUMES: TerrainVolume[] = [
  {
    kind: "tunnel",
    spline: true,
    blend: 1.5,
    points: [
      { x: -32, y: 5, z: 134 },
      { x: -32, y: 5.2, z: 120 },
      { x: -34, y: 5.6, z: 110 },
      { x: -36, y: 6.2, z: 104 },
    ],
    radius: [3, 3.2, 3.6, 5.2],
  },
  // Pockets in the chamber's walls and roof, where world-space noise is high.
  {
    kind: "cave",
    blend: 1,
    threshold: 0.15,
    noise: { seed: 5, kind: "perlin", octaves: 3, frequency: 0.12 },
    min: { x: -44, y: 4, z: 96 },
    max: { x: -28, y: 11, z: 112 },
  },
  // The blowhole: a shaft from the downs into the chamber.
  {
    kind: "tunnel",
    blend: 1,
    points: [
      { x: GROTTO_BLOWHOLE.x, y: 24, z: GROTTO_BLOWHOLE.z },
      { x: GROTTO_BLOWHOLE.x, y: 8, z: GROTTO_BLOWHOLE.z },
    ],
    radius: [2.2, 2],
  },
  // A sea arch standing in the surf west of the mouth, clear of the cliff.
  {
    kind: "arch",
    blend: 1.2,
    height: 7,
    radius: [1.6],
    points: [
      { x: -44, y: 2, z: 126 },
      { x: -56, y: 1, z: 126 },
    ],
  },
];

/** The box the hermit's navmesh is baked in: the shingle outside the mouth, the tunnel and the chamber, with room each side. */
export const GROTTO_NAV_BOUNDS = {
  min: [Math.min(GROTTO_MOUTH.x, GROTTO_CHAMBER.x) - 14, -2, GROTTO_CHAMBER.z - 12] as [number, number, number],
  max: [Math.max(GROTTO_MOUTH.x, GROTTO_CHAMBER.x) + 14, 30, GROTTO_MOUTH.z + 16] as [number, number, number],
};

/** The arch's middle, for the views. */
export const GROTTO_ARCH = { x: -50, z: 126 };

/** What og.procgen.terrainVolume carves into the island's heights: the cook and the game carve the same. */
export function grottoCarving(heights: Float32Array): TerrainVolumeDesc {
  return { size: { x: ISLAND_SIZE, y: ISLAND_SIZE }, columns: ISLAND_SAMPLES, rows: ISLAND_SAMPLES, heights, volumes: GROTTO_VOLUMES, subdivide: 2, step: 0.75 };
}

/** The island's cells the carving cuts out, each as a hole edit (a square a hair inside its cell), for the cooked terrain. */
export function holeEdits(holes: Uint8Array): TerrainEditOp[] {
  const cell = ISLAND_SIZE / (ISLAND_SAMPLES - 1);
  const half = ISLAND_SIZE / 2;
  const edits: TerrainEditOp[] = [];
  for (let r = 0; r < ISLAND_SAMPLES - 1; r++) {
    for (let c = 0; c < ISLAND_SAMPLES - 1; c++) {
      if (holes[r * (ISLAND_SAMPLES - 1) + c] === 0) continue;
      const x0 = c * cell - half + 0.05;
      const z0 = r * cell - half + 0.05;
      const x1 = x0 + cell - 0.1;
      const z1 = z0 + cell - 0.1;
      edits.push({ kind: "hole", area: { kind: "polygon", points: [{ x: x0, y: z0 }, { x: x1, y: z0 }, { x: x1, y: z1 }, { x: x0, y: z1 }] } });
    }
  }
  return edits;
}
