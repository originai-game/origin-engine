// The hill and its volumes, shared by the cooked terrain, the cooked cave
// model the navmesh walks, and the game, which carves the same mesh again
// at run time to draw and collide with it. og.procgen is the same pure
// function in the cook and on every host.
import type { TerrainVolume, TerrainVolumeResult } from "@origingame/engine";
import { procgen } from "@origingame/engine/generate";

export const SIZE = 96;
export const SAMPLES = 97;

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

/** A hill 14 m high and 40 m across on gently noisy ground, row-major from -z. */
export function heights(): Float32Array {
  const noise = must(procgen.noiseGrid({
    noise: { seed: 21, kind: "perlin", octaves: 4, frequency: 0.045 },
    width: SAMPLES, height: SAMPLES, x: 0, y: 0, step: 1,
  }));
  const out = new Float32Array(SAMPLES * SAMPLES);
  const half = SIZE / 2;
  for (let r = 0; r < SAMPLES; r++) {
    for (let c = 0; c < SAMPLES; c++) {
      const x = c - half, z = r - half;
      const dome = Math.max(0, 1 - (x * x + z * z) / 1600);
      out[r * SAMPLES + c] = 14 * dome * dome * (3 - 2 * dome) + 1.2 * noise[r * SAMPLES + c]!;
    }
  }
  return out;
}

/** Where the tunnel opens, the chamber, the sinkhole over it and the arch. */
export const MOUTH = { x: 0, z: -44 };
export const CHAMBER = { x: 6, y: 0.5, z: 4 };
export const SHAFT = { x: 9, z: 6 };

export const volumes: TerrainVolume[] = [
  // A tunnel from the south foot of the hill up into its heart.
  { kind: "tunnel", spline: true, blend: 1.5,
    points: [{ x: 0, y: 1.8, z: -48 }, { x: 0, y: 2.2, z: -30 }, { x: 3, y: 2.4, z: -12 }, { x: 6, y: 3, z: 4 }],
    radius: [3, 3.2, 3.6, 6] },
  // Pockets in the chamber's walls and roof, where world-space noise is high.
  { kind: "cave", blend: 1, threshold: 0.15,
    noise: { seed: 5, kind: "perlin", octaves: 3, frequency: 0.12 },
    min: { x: -4, y: 1, z: -6 }, max: { x: 16, y: 8, z: 14 } },
  // A sinkhole from the hilltop down into the chamber.
  { kind: "tunnel", blend: 1,
    points: [{ x: SHAFT.x, y: 18, z: SHAFT.z }, { x: SHAFT.x, y: 6, z: SHAFT.z }],
    radius: [2.4, 2.2] },
  // An arch of rock standing on the flat ground to the west.
  { kind: "arch", blend: 1.2, height: 7, radius: [1.6],
    points: [{ x: -38, y: 0, z: -9 }, { x: -38, y: 0, z: 9 }] },
];

/** The volumes carved into the hill: the mesh and the terrain's hole mask. */
export function carve(h: Float32Array = heights()): TerrainVolumeResult {
  return must(procgen.terrainVolume({
    size: { x: SIZE, y: SIZE }, columns: SAMPLES, rows: SAMPLES, heights: h, volumes, subdivide: 2, step: 0.5,
  }));
}
