// The grotto as the cook carves it: the island's heights from its real elevation and its description,
// then the same carving the game runs at start (og.procgen is the same pure
// function in the cook and on every host).
import type { TerrainVolumeResult } from "@origingame/engine";
import { procgen } from "@origingame/engine/generate";
import { ISLAND_DESC, ISLAND_SAMPLES, ISLAND_SIZE, grottoCarving, islandHeights } from "./grotto.ts";

function must<T>(r: { ok: true; value: T } | { ok: false; reason: string }): T {
  if (!r.ok) throw new Error(r.reason);
  return r.value;
}

export function carveGrotto(): TerrainVolumeResult {
  return must(procgen.terrainVolume(grottoCarving(must(procgen.heightmap(ISLAND_DESC, islandHeights())).heights)));
}

/** The box the village stands in, wherever the island's stages lay its plots: their footprints with `margin` about them, from under their lowest ground to over their roofs. */
export function villageBounds(margin = 8): { min: [number, number, number]; max: [number, number, number] } {
  const map = must(procgen.heightmap(ISLAND_DESC, islandHeights()));
  const corners = map.settlement.plots.flatMap((plot) => plot.footprint);
  if (corners.length === 0) throw new Error("the island's stages laid no plot: there is no village to bound");
  const xs = corners.map((p) => p.x);
  const zs = corners.map((p) => p.y);
  const [x0, x1, z0, z1] = [Math.min(...xs) - margin, Math.max(...xs) + margin, Math.min(...zs) - margin, Math.max(...zs) + margin];
  const cell = ISLAND_SIZE / (ISLAND_SAMPLES - 1);
  const sample = (v: number) => Math.max(0, Math.min(ISLAND_SAMPLES - 1, Math.round((v + ISLAND_SIZE / 2) / cell)));
  let [low, high] = [Infinity, -Infinity];
  for (let r = sample(z0); r <= sample(z1); r++) {
    for (let c = sample(x0); c <= sample(x1); c++) {
      const h = map.heights[r * ISLAND_SAMPLES + c]!;
      low = Math.min(low, h);
      high = Math.max(high, h);
    }
  }
  return { min: [x0, low - 2, z0], max: [x1, high + 12, z1] };
}
