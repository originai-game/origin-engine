import type { TerrainDesc, TerrainVolume, TerrainVolumeResult } from "@origingame/engine";
import { procgen } from "@origingame/engine/generate";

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
      section: { parts: [{ width: 2.8, layer: 2 }] },
    },
    { kind: "plots", seed: 7, radius: 42, minWidth: 8, maxWidth: 12, minDepth: 10, maxDepth: 15, setback: 4, gap: 3, slope: 16, level: true, layer: 2 },
  ],
};

/** Coastal sea-grotto carved into the southern ridge via Step::Volumes. */
export const GROTTO_MOUTH = { x: -24, z: 36 };
export const GROTTO_CHAMBER = { x: -16, y: 6, z: 22 };

export const GROTTO_VOLUMES: TerrainVolume[] = [
  {
    kind: "tunnel",
    spline: true,
    blend: 1.5,
    points: [
      { x: -26, y: 5.5, z: 42 },
      { x: -22, y: 6.0, z: 32 },
      { x: -16, y: 6.5, z: 22 },
    ],
    radius: [3.2, 3.6, 5.2],
  },
  {
    kind: "arch",
    blend: 1.2,
    height: 6.5,
    radius: [1.5],
    points: [
      { x: 32, y: 6, z: 18 },
      { x: 32, y: 6, z: 30 },
    ],
  },
];

export function generateIslandHeights(): Float32Array {
  const res = procgen.heightmap(ISLAND_DESC);
  if (!res.ok) throw new Error(res.reason);
  return res.value.heights;
}

export function carveGrotto(heights: Float32Array = generateIslandHeights()): TerrainVolumeResult {
  const res = procgen.terrainVolume({
    size: { x: ISLAND_SIZE, y: ISLAND_SIZE },
    columns: ISLAND_SAMPLES,
    rows: ISLAND_SAMPLES,
    heights,
    volumes: GROTTO_VOLUMES,
    subdivide: 2,
    step: 0.75,
  });
  if (!res.ok) throw new Error(res.reason);
  return res.value;
}
