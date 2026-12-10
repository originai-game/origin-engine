import type { TerrainDesc, TerrainEditOp, TerrainVolume, TerrainVolumeDesc } from "@origingame/engine";

export const ISLAND_SIZE = 320;
export const ISLAND_SAMPLES = 161;
export const SEA_LEVEL = 2;

export const ISLAND_DESC: TerrainDesc = {
  size: { x: ISLAND_SIZE, y: ISLAND_SIZE },
  columns: ISLAND_SAMPLES,
  rows: ISLAND_SAMPLES,
  seed: 42,
  sea: SEA_LEVEL,
  noise: {
    minHeight: -10,
    maxHeight: 42,
    octaves: 5,
    frequency: 1.8,
    gain: 0.48,
    warp: 0.35,
    mask: { kind: "island", falloff: 0.65 },
  },
  stages: [
    { kind: "erosion", steps: 45, erosion: 0.003, uplift: 0.1 },
    { kind: "thermal", talus: 34, iterations: 8 },
    { kind: "shore", width: 4 },
    { kind: "water", source: 12000, width: 2.5, maxWidth: 10, depth: 0.5, maxDepth: 2, bank: 3 },
    {
      kind: "roads",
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
        height: { min: 4, max: 38, fade: 6 },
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
    { kind: "plots", seed: 7, radius: 46, minWidth: 11, maxWidth: 16, minDepth: 15, maxDepth: 22, setback: 6, gap: 3, slope: 16, level: false, layer: 2, foundation: 1 },
    {
      kind: "materials",
      breakup: { wavelength: 24 },
      rules: [
        { layer: 0, bands: [{ input: "height", min: 3.5, max: 120, fade: 2 }, { input: "slope", max: 32, fade: 6, breakup: 4 }] },
        { layer: 1, bands: [{ input: "slope", min: 32, max: 90, fade: 6, breakup: 4 }] },
        { layer: 2, bands: [{ input: "height", min: -40, max: 4.2, fade: 1.5, breakup: 1 }] },
      ],
    },
  ],
};

/** The sea-grotto: a tunnel from the south shore into a chamber under the downs, a blowhole down into it and a sea arch on the beach. */
export const GROTTO_MOUTH = { x: -6, z: 116 };
/** The chamber, at its floor. */
export const GROTTO_CHAMBER = { x: -10, y: 2, z: 92 };
export const GROTTO_BLOWHOLE = { x: -12, z: 94 };

export const GROTTO_VOLUMES: TerrainVolume[] = [
  {
    kind: "tunnel",
    spline: true,
    blend: 1.5,
    points: [
      { x: -6, y: 5, z: 122 },
      { x: -6, y: 5.2, z: 108 },
      { x: -8, y: 5.6, z: 98 },
      { x: -10, y: 6.2, z: 92 },
    ],
    radius: [3, 3.2, 3.6, 5.2],
  },
  // Pockets in the chamber's walls and roof, where world-space noise is high.
  {
    kind: "cave",
    blend: 1,
    threshold: 0.15,
    noise: { seed: 5, kind: "perlin", octaves: 3, frequency: 0.12 },
    min: { x: -18, y: 4, z: 84 },
    max: { x: -2, y: 11, z: 100 },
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
  // A sea arch standing on the beach east of the mouth.
  {
    kind: "arch",
    blend: 1.2,
    height: 7,
    radius: [1.6],
    points: [
      { x: 9, y: 3, z: 120 },
      { x: 21, y: 1, z: 120 },
    ],
  },
];

/** The arch's middle, for the views. */
export const GROTTO_ARCH = { x: 15, z: 120 };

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
